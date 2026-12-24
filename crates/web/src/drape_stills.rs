//! The pictures of the designs from their kept drapes (v2 ticket 12: the collection's grid and the
//! line sheet): a still of the pieces of a design where its drape has them, without the avatar (a
//! ghost mannequin, so designs on different mannequins look alike). No solver runs; the cloth of
//! the view and its canvas do not change.

use std::collections::{BTreeMap, HashMap};

use glam::DVec3;
use toile_avatar::scene::split_normals;
use toile_engine::{DesignId, PieceId};
use toile_render::{MeshData, PieceMesh, Still, Surface, TrimSource, framing};
use wasm_bindgen::prelude::*;

use crate::drapes::Drape;
use crate::mockup::{MARGIN, MockupRead, worn_of};
use crate::trims::PieceGeometry;
use crate::{Engine, ViewportCanvas};

/// One piece of a drape, as a mesh of its own.
struct Draped {
    piece: PieceId,
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
    pattern: Vec<[f32; 2]>,
    /// The mesh's edges on fold lines (v2 ticket 23).
    creases: Vec<[u32; 2]>,
}

fn draped_pieces(engine: &toile_engine::Engine, drape: &Drape) -> Vec<Draped> {
    let setup = &drape.setup;
    setup
        .pieces
        .iter()
        .filter(|slots| engine.piece(slots.piece).is_some())
        .map(|slots| {
            let local: HashMap<u32, u32> = slots.slots.iter().copied().zip(0..).collect();
            let range = slots.triangles.start as usize..slots.triangles.end as usize;
            Draped {
                piece: slots.piece,
                positions: slots
                    .slots
                    .iter()
                    .map(|&s| drape.state.positions[s as usize].to_array())
                    .collect(),
                indices: setup.triangles[range]
                    .iter()
                    .flat_map(|t| [t.v[0], t.v[1], t.v[2]].map(|v| local[&v]))
                    .collect(),
                pattern: slots
                    .slots
                    .iter()
                    .map(|&s| setup.pattern[s as usize])
                    .collect(),
                creases: setup
                    .crease_edges()
                    .filter_map(|[a, b]| Some([*local.get(&a)?, *local.get(&b)?]))
                    .collect(),
            }
        })
        .collect()
}

/// What the renderer draws of a [`Draped`] piece besides its shape.
struct Drawn {
    /// The piece's positions and triangles, with the fold's vertices once for each side.
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 4]>,
    surface: Surface,
}

/// True if the drape still shows the design: its pieces are pieces of the design, and every piece
/// of the design on the avatar is in it. (A design changes only while it is on screen; this is
/// for a change that reaches a hidden one, e.g. a remake by Undo.)
fn is_current(engine: &toile_engine::Engine, design: DesignId, drape: &Drape) -> bool {
    let has = |piece: PieceId| drape.setup.pieces.iter().any(|p| p.piece == piece);
    drape
        .setup
        .pieces
        .iter()
        .all(|p| engine.is_of_design(p.piece, design))
        && engine.placed_pieces_of(design).into_iter().all(has)
}

#[wasm_bindgen]
impl Engine {
    /// The designs that have a drape that shows them (v2 ticket 12): their pictures can be made.
    #[wasm_bindgen(js_name = drapedDesigns, unchecked_return_type = "DesignId[]")]
    pub fn draped_designs(&self) -> Vec<f64> {
        let core = self.core.borrow();
        self.drapes
            .borrow()
            .iter()
            .filter(|(id, drape)| is_current(&core, **id, drape))
            .map(|(id, _)| id.0 as f64)
            .collect()
    }

    /// Those of `drapedDesigns()` whose cloth was at rest when it was kept.
    #[wasm_bindgen(js_name = settledDesigns, unchecked_return_type = "DesignId[]")]
    pub fn settled_designs(&self) -> Vec<f64> {
        let core = self.core.borrow();
        self.drapes
            .borrow()
            .iter()
            .filter(|(id, drape)| drape.settled && is_current(&core, **id, drape))
            .map(|(id, _)| id.0 as f64)
            .collect()
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The camera of the pictures of the drapes of `designs` (all with a drape), seen at the
    /// angles `yaws` (degrees): `[x, y, z, distance]` for each design. All have one distance, so
    /// the designs keep their sizes next to each other.
    #[wasm_bindgen(js_name = drapeFraming)]
    pub fn drape_framing(
        &self,
        engine: &Engine,
        designs: &[f64],
        yaws: &[f64],
    ) -> Result<Vec<f64>, JsError> {
        let yaws: Vec<f64> = yaws.iter().map(|yaw| yaw.to_radians()).collect();
        let drapes = engine.drapes.borrow();
        let mut views = Vec::new();
        let mut far: f64 = 0.0;
        for &design in designs {
            let drape = drapes
                .get(&DesignId(design as u64))
                .ok_or_else(|| JsError::new("The design has no drape."))?;
            let points: Vec<DVec3> = drape.state.positions.iter().map(|p| p.as_dvec3()).collect();
            let (target, distance) = framing(&points, &yaws, 1.0, MARGIN)
                .ok_or_else(|| JsError::new("Nothing to show."))?;
            views.push(target);
            far = far.max(distance);
        }
        Ok(views.iter().flat_map(|v| [v.x, v.y, v.z, far]).collect())
    }

    /// Draws the picture of a design from its drape, `size` × `size` pixels, and reads it back;
    /// `view`, `background` and `colorway` as `renderMockup` takes them. The view does not
    /// change: its pieces are made again before it draws the next frame.
    #[wasm_bindgen(js_name = renderDrape)]
    pub fn render_drape(
        &mut self,
        engine: &Engine,
        design: f64,
        size: u32,
        view: &[f64],
        background: Option<Vec<u8>>,
        colorway: Option<Vec<f64>>,
    ) -> Result<MockupRead, JsError> {
        let (size, camera) = self.still_camera(size, view)?;
        let worn = colorway.map(worn_of).unwrap_or_default();
        // The frame's state first (the avatar, the images): the pieces below replace its pieces.
        self.update_scene();
        let core = engine.core.borrow();
        let drapes = engine.drapes.borrow();
        let drape = drapes
            .get(&DesignId(design as u64))
            .ok_or_else(|| JsError::new("The design has no drape."))?;
        let pieces = draped_pieces(&core, drape);
        let drawn: Vec<Drawn> = pieces
            .iter()
            .map(|draped| {
                let split = split_normals(&draped.positions, &draped.indices, &draped.creases);
                let mut positions = draped.positions.clone();
                let mut uvs = core.piece(draped.piece).map_or_else(Vec::new, |piece| {
                    crate::look::piece_uvs(piece, draped.pattern.iter().copied())
                });
                for &v in &split.copies {
                    positions.push(positions[v as usize]);
                    if let Some(&uv) = uvs.get(v as usize) {
                        uvs.push(uv);
                    }
                }
                let entry = worn.iter().find(|w| w.piece == draped.piece);
                let surface = crate::look::worn_surface(&core, draped.piece, entry);
                Drawn {
                    positions,
                    indices: split.indices,
                    normals: split.normals,
                    uvs,
                    surface,
                }
            })
            .collect();
        let meshes: Vec<PieceMesh<'_>> = pieces
            .iter()
            .zip(&drawn)
            .map(|(_, drawn)| PieceMesh {
                mesh: MeshData {
                    positions: &drawn.positions,
                    normals: &drawn.normals,
                    indices: &drawn.indices,
                },
                uvs: &drawn.uvs,
                selected: false,
                surface: &drawn.surface,
            })
            .collect();
        self.renderer
            .set_pieces(&self.gpu.device, &self.gpu.queue, &meshes, &self.palette);
        let geometry: BTreeMap<PieceId, PieceGeometry> = pieces
            .iter()
            .enumerate()
            .map(|(index, draped)| {
                let flip = core
                    .piece(draped.piece)
                    .and_then(|p| p.placement())
                    .is_some_and(|p| p.flip);
                let geometry = PieceGeometry {
                    source: TrimSource::Piece(index),
                    pattern: draped.pattern.clone(),
                    triangles: draped
                        .indices
                        .chunks_exact(3)
                        .map(|t| [t[0], t[1], t[2]])
                        .collect(),
                    flip,
                };
                (draped.piece, geometry)
            })
            .collect();
        self.renderer
            .set_trims(&self.gpu.device, &crate::trims::batches(&core, &geometry));
        drop((core, drapes));
        let read = self.record_still(
            &camera,
            &Still {
                size,
                avatar: false,
                cloth: false,
                background: background.and_then(|c| c.try_into().ok()),
            },
        );
        // The view's pieces and trims are made again before it draws.
        self.placed.invalidate();
        self.trim_key = None;
        Ok(read)
    }
}
