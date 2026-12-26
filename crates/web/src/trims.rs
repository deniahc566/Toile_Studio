//! The buttons and zippers of the 3D view and of the glTF export (v2 ticket 17): where each one
//! goes on the meshes of its pieces (`toile_render::trim`: anchors), and the canvas's list of them,
//! made again when the project, the cloth or the placed pieces change. The GPU moves them with the
//! cloth from frame to frame.

use std::collections::BTreeMap;

use toile_engine::geometry::Point;
use toile_engine::{Engine, INVISIBLE_ZIP_HALF_WIDTH, PieceId, TrimLine, TrimSpec, ZIP_HALF_WIDTH};
use toile_render::trim::{Anchor, Shape, TrimRun, kind};
use toile_render::{TrimBatch, TrimSource, fabric_color};
use wasm_bindgen::prelude::*;

use crate::viewport_canvas::ViewportCanvas;

/// The step between two anchors of a zipper's tape, mm.
const TAPE_STEP: f64 = 10.0;
/// A button row's buttons and the slider of a zipper keep their color; the slider of a visible
/// zipper is plain metal (linear).
const METAL: [f32; 3] = [0.3, 0.3, 0.3];

/// The mesh of a piece as the trims see it: the pattern position (mm) of each vertex, its
/// triangles, whether the piece's placement turns its other side out, and what it is drawn from.
pub(crate) struct PieceGeometry {
    pub source: TrimSource,
    pub pattern: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub flip: bool,
    /// The vertices that another garment covers (v2 ticket 35, [`uncovered`]); empty: none.
    pub covered: Vec<bool>,
}

impl PieceGeometry {
    fn anchor(&self, at: Point, along: Point, across: Point) -> Option<Anchor> {
        Anchor::find(
            &self.pattern,
            self.triangles.iter().copied(),
            [at.x, at.y],
            [along.x, along.y],
            [across.x, across.y],
            self.flip,
        )
    }

    /// The anchor `offset` mm into the piece from the point of `line` at `s`.
    fn on_line(&self, line: &TrimLine, s: f64, offset: f64) -> Option<Anchor> {
        let (p, along, inward) = line.sample(s);
        let at = Point::new(p.x + inward.x * offset, p.y + inward.y * offset);
        self.anchor(at, along, inward)
    }
}

/// `run` without what lies under another garment: its anchors where the cover (`covered`, per
/// vertex) is less than half. A zipper's tape that it cuts in two stays two tapes.
pub(crate) fn uncovered(run: TrimRun, covered: &[bool]) -> Vec<TrimRun> {
    if covered.is_empty() {
        return vec![run];
    }
    let seen = |a: &Anchor| {
        let under: f32 = (a.vertices.iter().zip(a.weights))
            .filter(|&(&v, _)| covered.get(v as usize) == Some(&true))
            .map(|(_, w)| w)
            .sum();
        under < 0.5
    };
    let mut runs: Vec<TrimRun> = Vec::new();
    let mut open = false;
    for (i, anchor) in run.anchors.iter().enumerate() {
        if !seen(anchor) {
            open = false;
            continue;
        }
        if !open {
            runs.push(TrimRun {
                anchors: Vec::new(),
                arcs: Vec::new(),
                ..run.clone()
            });
            open = true;
        }
        if let Some(part) = runs.last_mut() {
            part.anchors.push(*anchor);
            part.arcs.extend(run.arcs.get(i).copied());
        }
    }
    runs
}

/// The batches of the buttons and zippers of the project on the meshes that `geometry` gives,
/// one batch for each source. A trim on a piece without a mesh is left out.
pub(crate) fn batches(
    engine: &Engine,
    geometry: &BTreeMap<PieceId, PieceGeometry>,
) -> Vec<TrimBatch> {
    let mut batches: Vec<TrimBatch> = Vec::new();
    let mut add = |piece: PieceId, run: TrimRun| {
        let Some(mesh) = geometry.get(&piece) else {
            return;
        };
        let runs = uncovered(run, &mesh.covered);
        match batches.iter_mut().find(|b| b.source == mesh.source) {
            Some(batch) => batch.runs.extend(runs),
            None if runs.is_empty() => {}
            None => batches.push(TrimBatch {
                source: mesh.source,
                runs,
            }),
        }
    };
    for trim in engine.trims() {
        let [r, g, b, _] = fabric_color(engine.trim_color(trim));
        let color = [r, g, b];
        match trim.spec {
            TrimSpec::Buttons {
                size,
                row,
                first,
                last,
                offset,
            } => {
                for line in engine.trim_lines(trim) {
                    let Some(mesh) = geometry.get(&line.piece) else {
                        continue;
                    };
                    let anchors: Vec<Anchor> = line
                        .buttons(row, first, last)
                        .into_iter()
                        .filter_map(|s| mesh.on_line(&line, s, offset))
                        .collect();
                    add(
                        line.piece,
                        TrimRun {
                            shape: Shape::Button,
                            kind: kind::BUTTON,
                            anchors,
                            size: (size / 1000.0) as f32,
                            color,
                            arcs: Vec::new(),
                        },
                    );
                }
            }
            TrimSpec::Zip { length, invisible } => {
                let (half, tape) = if invisible {
                    (INVISIBLE_ZIP_HALF_WIDTH, kind::INVISIBLE)
                } else {
                    (ZIP_HALF_WIDTH, kind::TAPE)
                };
                for (line, partner) in engine.zip_sides(trim) {
                    let length = length.min(line.length());
                    for side in std::iter::once(&line).chain(&partner) {
                        let Some(mesh) = geometry.get(&side.piece) else {
                            continue;
                        };
                        let length = length.min(side.length());
                        let steps = (length / TAPE_STEP).ceil().max(1.0) as usize;
                        let (anchors, arcs): (Vec<Anchor>, Vec<f32>) = (0..=steps)
                            .filter_map(|i| {
                                let s = length * i as f64 / steps as f64;
                                Some((mesh.on_line(side, s, 0.0)?, s as f32))
                            })
                            .unzip();
                        add(
                            side.piece,
                            TrimRun {
                                shape: Shape::Tape,
                                kind: tape,
                                anchors,
                                size: (half / 1000.0) as f32,
                                color,
                                arcs,
                            },
                        );
                    }
                    // The slider and its pull, at the top of the zipper.
                    let Some(mesh) = geometry.get(&line.piece) else {
                        continue;
                    };
                    let (shape, at, look, color) = if invisible {
                        (Shape::Tab, 2.0, kind::METAL, color)
                    } else {
                        (Shape::Slider, 4.0, kind::METAL, METAL)
                    };
                    add(
                        line.piece,
                        TrimRun {
                            shape,
                            kind: look,
                            anchors: mesh.on_line(&line, at, 0.0).into_iter().collect(),
                            size: 0.001,
                            color,
                            arcs: Vec::new(),
                        },
                    );
                }
            }
            // Topstitch is a look on the cloth (look.rs).
            TrimSpec::Topstitch { .. } => {}
        }
    }
    batches
}

/// The places of a piece that stay flat under its buttons and zippers in a quilt's final picture
/// (v2 ticket 36): each a middle and a radius on the pattern, mm.
pub(crate) fn flat_spots(engine: &Engine, piece: PieceId) -> Vec<[f32; 3]> {
    let mut spots = Vec::new();
    let mut add = |line: &TrimLine, s: f64, offset: f64, radius: f64| {
        let (p, _, inward) = line.sample(s);
        let at = [p.x + inward.x * offset, p.y + inward.y * offset];
        spots.push([at[0] as f32, at[1] as f32, radius as f32]);
    };
    for trim in engine.trims() {
        match trim.spec {
            TrimSpec::Buttons {
                size,
                row,
                first,
                last,
                offset,
            } => {
                for line in engine.trim_lines(trim) {
                    if line.piece != piece {
                        continue;
                    }
                    for s in line.buttons(row, first, last) {
                        add(&line, s, offset, size / 2.0);
                    }
                }
            }
            TrimSpec::Zip { length, invisible } => {
                let half = if invisible {
                    INVISIBLE_ZIP_HALF_WIDTH
                } else {
                    ZIP_HALF_WIDTH
                };
                for (line, partner) in engine.zip_sides(trim) {
                    let length = length.min(line.length());
                    for side in std::iter::once(&line).chain(&partner) {
                        if side.piece != piece {
                            continue;
                        }
                        let length = length.min(side.length());
                        let steps = (length / half).ceil().max(1.0) as usize;
                        for i in 0..=steps {
                            add(side, length * i as f64 / steps as f64, 0.0, half);
                        }
                    }
                }
            }
            TrimSpec::Topstitch { .. } => {}
        }
    }
    spots
}

/// What the canvas's trims were made from: the project's revision, the cloth's epoch (and whether
/// there is a cloth) and the placed pieces.
pub(crate) type TrimKey = (u64, u64, bool, Option<(u64, u64, u64, u64)>, Option<u64>);

impl ViewportCanvas {
    /// Before each draw, after the placed pieces and the cloth: the trims on them.
    pub(crate) fn update_trims(&mut self) {
        let engine = self.engine.borrow();
        let engine = engine.sized();
        let setup = self.sim.cloth_setup();
        // The drape of the cloth at rest over another garment (v2 ticket 35): it says which of
        // that garment's trims are covered. A mockup finds that itself (`under_covered`).
        let drapes = self.drapes.borrow();
        let resting = (self.sim.under.as_deref())
            .filter(|_| self.under_covered.is_none() && self.sim.settled())
            .zip(self.sim.design.and_then(|d| drapes.get(&d)))
            .filter(|(under, drape)| {
                drape.settled && drape.over.as_ref().map(|u| u.stamp) == Some(under.stamp)
            });
        let key = (
            engine.revision(),
            self.sim.epoch(),
            setup.is_some(),
            self.placed.key(),
            resting.map(|(_, drape)| drape.stamp),
        );
        if self.trim_key == Some(key) {
            return;
        }
        self.trim_key = Some(key);
        let mut geometry = BTreeMap::new();
        let on_trim = |piece: PieceId| {
            engine
                .trims()
                .iter()
                .any(|t| t.places.iter().any(|p| p.piece == piece))
                // A zipper's other side is on the piece that its seam sews.
                || engine.trims().iter().any(|t| {
                    matches!(t.spec, TrimSpec::Zip { .. })
                        && engine
                            .zip_sides(t)
                            .iter()
                            .any(|(_, p)| p.as_ref().is_some_and(|p| p.piece == piece))
                })
        };
        let flip = |piece: PieceId| {
            engine
                .piece(piece)
                .and_then(|p| p.placement())
                .is_some_and(|p| p.flip)
        };
        if let Some(setup) = setup {
            for slots in setup.pieces.iter().filter(|s| on_trim(s.piece)) {
                let range = slots.triangles.start as usize..slots.triangles.end as usize;
                geometry.insert(
                    slots.piece,
                    PieceGeometry {
                        source: TrimSource::Cloth,
                        pattern: setup.pattern.clone(),
                        triangles: setup.triangles[range]
                            .iter()
                            .map(|t| [t.v[0], t.v[1], t.v[2]])
                            .collect(),
                        flip: flip(slots.piece),
                        covered: Vec::new(),
                    },
                );
            }
        }
        let meshes = self.meshes.borrow();
        for (index, piece) in self.placed.pieces().enumerate() {
            if !on_trim(piece) || geometry.contains_key(&piece) {
                continue;
            }
            let Some(mesh) = meshes.cache.mesh(piece) else {
                continue;
            };
            geometry.insert(
                piece,
                PieceGeometry {
                    source: TrimSource::Piece(index),
                    pattern: mesh
                        .positions
                        .iter()
                        .map(|p| [p.x as f32, p.y as f32])
                        .collect(),
                    triangles: mesh.triangles.clone(),
                    flip: flip(piece),
                    covered: Vec::new(),
                },
            );
        }
        // Those of the garment under the cloth (v2 ticket 34).
        let placed = self.placed.pieces().count();
        let cover = (self.under_covered.as_ref())
            .or_else(|| resting.and_then(|(_, drape)| drape.covered().map(|c| c.1)));
        for (index, piece) in self.placed.under().enumerate() {
            if !on_trim(piece.piece) {
                continue;
            }
            let mesh = (self.sim.under.as_deref()).and_then(|u| u.trim_mesh(piece.piece, cover));
            if let Some((triangles, covered)) = mesh {
                geometry.insert(
                    piece.piece,
                    PieceGeometry {
                        source: TrimSource::Piece(placed + index),
                        pattern: piece.pattern.clone(),
                        triangles,
                        flip: flip(piece.piece),
                        covered,
                    },
                );
            }
        }
        let batches = batches(engine, &geometry);
        drop((engine, meshes, drapes));
        self.renderer.set_trims(&self.gpu.device, &batches);
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// How many buttons, sliders, pulls and segments of zipper tape the view draws (the browser
    /// test).
    #[wasm_bindgen(js_name = trimCount)]
    pub fn trim_count(&self) -> u32 {
        self.renderer.trim_count()
    }
}

#[cfg(test)]
mod tests;
