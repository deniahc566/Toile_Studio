//! The pictures of the designs from their kept drapes (v2 ticket 12: the collection's grid and the
//! line sheet): a still of the pieces of a design where its drape has them, without the avatar (a
//! ghost mannequin, so designs on different mannequins look alike). No solver runs; the cloth of
//! the view and its canvas do not change.

use std::collections::{BTreeMap, HashMap, HashSet};

use glam::{DVec3, Vec3};
use toile_avatar::scene::split_normals;
use toile_engine::{DesignId, PieceId};
use toile_render::{MeshData, PieceMesh, Still, Surface, TrimSource, framing};
use toile_sim::{ClothSetup, ClothState};
use wasm_bindgen::prelude::*;

use crate::drapes::Drape;
use crate::look::Worn;
use crate::mockup::{MARGIN, MockupRead, worn_of};
use crate::outfit::is_fresh;
use crate::trims::PieceGeometry;
use crate::{Engine, ViewportCanvas};

/// One piece of a drape, as a mesh of its own.
#[derive(Debug, Clone)]
pub(crate) struct Draped {
    pub(crate) piece: PieceId,
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) indices: Vec<u32>,
    pub(crate) pattern: Vec<[f32; 2]>,
    /// The mesh's edges on fold lines (v2 ticket 23).
    creases: Vec<[u32; 2]>,
    /// The mesh's vertices on a sewn edge.
    pub(crate) sewn: Vec<bool>,
    /// It has pressed pleats: layers that lie on each other (v2 ticket 24).
    pressed: bool,
}

#[cfg(test)]
impl Draped {
    /// A piece with no mesh yet.
    pub(crate) fn empty(piece: PieceId) -> Draped {
        Draped {
            piece,
            positions: Vec::new(),
            indices: Vec::new(),
            pattern: Vec::new(),
            creases: Vec::new(),
            sewn: Vec::new(),
            pressed: false,
        }
    }
}

/// The mean of the pieces' vertices: the middle of the garment.
pub(crate) fn middle_of(pieces: &[Draped]) -> Vec3 {
    let all = pieces.iter().flat_map(|p| &p.positions);
    let sum: Vec3 = all.clone().map(|&p| Vec3::from(p)).sum();
    sum / all.count().max(1) as f32
}

pub(crate) fn draped_pieces(
    engine: &toile_engine::Engine,
    setup: &ClothSetup,
    state: &ClothState,
) -> Vec<Draped> {
    let sewn: HashSet<u32> = setup
        .springs
        .iter()
        .flat_map(|s| s.slots().iter().copied())
        .collect();
    // As the view draws it (v2 ticket 24).
    let drawn = setup.drawn(&state.positions);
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
                    .map(|&s| drawn[s as usize].to_array())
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
                creases: crate::export::local_creases(setup, &local),
                sewn: slots.slots.iter().map(|s| sewn.contains(s)).collect(),
                pressed: slots.slots.iter().any(|&s| {
                    setup
                        .lifts
                        .get(s as usize)
                        .is_some_and(|&l| l != Vec3::ZERO)
                }),
            }
        })
        .collect()
}

/// What the renderer draws of a [`Draped`] piece besides its shape.
#[derive(Debug)]
pub(crate) struct Drawn {
    /// The piece's positions and triangles, with the fold's vertices once for each side.
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) indices: Vec<u32>,
    pub(crate) normals: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 4]>,
    pub(crate) surface: Surface,
}

/// The pieces as the renderer draws them, in the look of `worn` (else each piece's own).
pub(crate) fn drawn_pieces(
    core: &toile_engine::Engine,
    pieces: &[Draped],
    worn: &[Worn],
) -> Vec<Drawn> {
    pieces
        .iter()
        .map(|draped| {
            let split = split_normals(&draped.positions, &draped.indices, &draped.creases);
            let mut positions = draped.positions.clone();
            let mut uvs = core.piece(draped.piece).map_or_else(Vec::new, |piece| {
                crate::look::piece_uvs(piece, draped.pattern.iter().copied())
            });
            split.extend(&mut positions);
            split.extend(&mut uvs);
            let entry = worn.iter().find(|w| w.piece == draped.piece);
            let mut surface = crate::look::worn_surface(core, draped.piece, entry);
            surface.pressed = draped.pressed;
            Drawn {
                positions,
                indices: split.indices,
                normals: split.normals,
                uvs,
                surface,
            }
        })
        .collect()
}

impl ViewportCanvas {
    /// Puts a drape's pieces and the trims on them in place of the view's placed pieces, until the
    /// view draws again ([`Self::drop_drape`]).
    pub(crate) fn show_drape(
        &mut self,
        core: &toile_engine::Engine,
        pieces: &[Draped],
        drawn: &[Drawn],
        under: Option<(&crate::outfit::Under, &toile_sim::under::Covered)>,
    ) {
        let meshes: Vec<PieceMesh<'_>> = drawn
            .iter()
            .map(|drawn| PieceMesh {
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
                // A piece of the garment under: its hidden triangles hold the trims' places too.
                let (triangles, covered) = under
                    .and_then(|(u, covered)| u.trim_mesh(draped.piece, Some(covered)))
                    .unwrap_or_else(|| {
                        let all = draped.indices.chunks_exact(3);
                        (all.map(|t| [t[0], t[1], t[2]]).collect(), Vec::new())
                    });
                let geometry = PieceGeometry {
                    source: TrimSource::Piece(index),
                    pattern: draped.pattern.clone(),
                    triangles,
                    flip,
                    covered,
                };
                (draped.piece, geometry)
            })
            .collect();
        self.renderer
            .set_trims(&self.gpu.device, &crate::trims::batches(core, &geometry));
    }

    /// The view's pieces and trims are made again before it draws.
    pub(crate) fn drop_drape(&mut self) {
        self.placed.invalidate();
        // The trims too: the pieces' key alone may come out as before (a paused cloth), and the
        // trims of the pictures would stay.
        self.trim_key = None;
        self.trim_key = None;
        self.studio_shown = None;
    }
}

/// True if the drape still shows the design: its pieces are pieces of the design, and every piece
/// of the design on the avatar is in it. (A design changes only while it is on screen; this is
/// for a change that reaches a hidden one, e.g. a remake by Undo.)
pub(crate) fn is_current(engine: &toile_engine::Engine, design: DesignId, drape: &Drape) -> bool {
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
        let drapes = self.drapes.borrow();
        drapes
            .iter()
            .filter(|(id, drape)| is_fresh(&core, &drapes, **id, drape))
            .map(|(id, _)| id.0 as f64)
            .collect()
    }

    /// Those of `drapedDesigns()` whose cloth was at rest when it was kept.
    #[wasm_bindgen(js_name = settledDesigns, unchecked_return_type = "DesignId[]")]
    pub fn settled_designs(&self) -> Vec<f64> {
        let core = self.core.borrow();
        let drapes = self.drapes.borrow();
        drapes
            .iter()
            .filter(|(id, drape)| drape.settled && is_fresh(&core, &drapes, **id, drape))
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
            let inner = drape.over.iter().flat_map(|u| &u.positions);
            let points: Vec<DVec3> = (drape.state.positions.iter().chain(inner))
                .map(|p| p.as_dvec3())
                .collect();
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
        {
            let core = engine.core.borrow();
            let drapes = engine.drapes.borrow();
            let drape = drapes
                .get(&DesignId(design as u64))
                .ok_or_else(|| JsError::new("The design has no drape."))?;
            let core = core.sized();
            let mut pieces = draped_pieces(core, &drape.setup, &drape.state);
            let mut drawn = drawn_pieces(core, &pieces, &worn);
            // With the garment under it (v2 ticket 34).
            if let Some((under, covered)) = drape.covered() {
                for (piece, mesh) in under.drawn(core, Some(covered), &worn) {
                    pieces.push(piece);
                    drawn.push(mesh);
                }
            }
            self.show_drape(core, &pieces, &drawn, drape.covered());
        }
        let read = self.record_still(
            &camera,
            &Still {
                size,
                avatar: false,
                cloth: false,
                background: background.and_then(|c| c.try_into().ok()),
            },
        );
        self.drop_drape();
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use toile_engine::{Command, DesignNames, DesignSize};
    use toile_sim::{PieceSlots, Triangle};

    use super::*;
    use crate::drapes::trimmed;

    /// v2 ticket 24: a kept drape of pressed pleats (a mockup, a final picture) is drawn with its
    /// layers apart, as the view draws the cloth; without that the layers flicker through.
    #[test]
    fn a_kept_drape_is_drawn_with_the_layers_of_its_pleats_apart() {
        let mut core = toile_engine::Engine::new();
        core.apply(Command::NewProject { name: "P".into() })
            .unwrap();
        core.apply(Command::AddDesign {
            template: "a-line-skirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: Default::default(),
            names: DesignNames {
                design: "Skirt".into(),
                fabric: "Fabric".into(),
                pieces: Default::default(),
            },
        })
        .unwrap();
        let piece = core.pieces().next().unwrap().id();
        let lift = Vec3::new(0.0, 0.0, 0.003);
        let setup = ClothSetup {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            pattern: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            triangles: vec![Triangle {
                v: [0, 1, 2, 0],
                dm_inv: [0.0; 4],
                stiffness: [0.0; 4],
            }],
            pieces: vec![PieceSlots {
                piece,
                slots: vec![0, 1, 2],
                triangles: 0..1,
                generation: 0,
                layer: 0,
            }],
            lifts: vec![lift, Vec3::ZERO, Vec3::ZERO],
            ..ClothSetup::default()
        };
        let kept = trimmed(&setup);
        let state = ClothState::first(&kept);
        let drawn = draped_pieces(&core, &kept, &state);
        assert_eq!(drawn[0].positions[0], lift.to_array());
        assert_eq!(drawn[0].positions[1], Vec3::X.to_array());
    }
}
