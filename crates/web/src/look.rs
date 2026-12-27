//! The look of the pieces in the 3D view (v2 ticket 11): each piece's [`Surface`] (its fabric's
//! color and procedural look, its print, its logos) and the UV of each vertex, for the placed
//! pieces (`viewport_pieces.rs`), the cloth (`fabric.rs`, `simulation.rs`) and the glTF export.
//!
//! - UV: `x, y` the grain coordinates in metres (`toile_avatar::scene::grain_uv`; as the export's
//!   TEXCOORD_0), `z, w` the pattern position in mm (for the logos, which are on one place of the
//!   full piece). A piece cut on the fold is one piece of fabric: its weave and its print go on
//!   across the fold line. Only a bias grain is mirrored there ([`uv_mirror`]).
//! - The textures of the images: the app decodes each image of the project and gives its pixels
//!   to the canvas (`ViewportCanvas.setImage`); until then its print or logo is not drawn.

use toile_avatar::scene::grain_uv;
use toile_engine::geometry::Point;
use toile_engine::{
    DEFAULT_PRESET, Engine, FabricId, Mirror, Piece, PieceId, PleatLineKind, PrintId, QuiltPattern,
    STITCH_ROW_GAP, TrimSpec,
};
use toile_render::look::{
    FabricLook, Stitching, Surface, TextureMap, fabric_type_look, logo_map, preset_look, print_map,
};
use toile_sim::ClothSetup;
use wasm_bindgen::prelude::*;

use crate::viewport_canvas::ViewportCanvas;

/// The grain UV of a pattern point (mm) of a piece: on the mirrored half of a folded piece
/// (`mirror`), the UV of its mirror image.
pub(crate) fn grain_uv_of(
    p: [f32; 2],
    warp: [f64; 2],
    weft: [f64; 2],
    mirror: Option<&Mirror>,
) -> [f32; 2] {
    let at = Point::new(f64::from(p[0]), f64::from(p[1]));
    let p = match mirror {
        Some(mirror) if mirror.side(at) > 0.0 => {
            let image = mirror.point(at);
            [image.x as f32, image.y as f32]
        }
        _ => p,
    };
    grain_uv(p, warp, weft)
}

/// The fold line that mirrors the UV of a piece, or `None`: only a folded piece with a grain that
/// is not along or across its fold line, as the cloth's warp there (ticket 36: two halves with
/// mirrored grains). With the usual grain the warp is the same on both halves and the fabric goes
/// on across the fold, as cloth cut on the fold does. (Mirrored, the triangles across the fold
/// line, which no mesh edge follows, squeezed the weave and the print into a stripe.)
pub(crate) fn uv_mirror(piece: &Piece) -> Option<Mirror> {
    let warp = piece.grainline().warp();
    piece.image_mirror().filter(|mirror| {
        let image = mirror.vector(warp);
        (image.x * warp.y - image.y * warp.x).abs() > 1.0e-6
    })
}

/// The UV of each pattern point (mm) of a piece's mesh.
pub(crate) fn piece_uvs(piece: &Piece, pattern: impl Iterator<Item = [f32; 2]>) -> Vec<[f32; 4]> {
    let grain = piece.grainline();
    let warp = [grain.warp().x, grain.warp().y];
    let weft = [grain.weft().x, grain.weft().y];
    let mirror = uv_mirror(piece);
    pattern
        .map(|p| {
            let [u, v] = grain_uv_of(p, warp, weft, mirror.as_ref());
            [u, v, p[0], p[1]]
        })
        .collect()
}

/// The UV of each slot of a cloth.
pub(crate) fn cloth_uvs(engine: &Engine, setup: &ClothSetup) -> Vec<[f32; 4]> {
    let mut uvs = vec![[0.0; 4]; setup.pattern.len()];
    for slots in &setup.pieces {
        let Some(piece) = engine.piece(slots.piece) else {
            continue;
        };
        let pattern = slots.slots.iter().map(|&s| setup.pattern[s as usize]);
        for (&slot, uv) in slots.slots.iter().zip(piece_uvs(piece, pattern)) {
            uvs[slot as usize] = uv;
        }
    }
    uvs
}

/// The look of a piece's fabric: its preset's, its fabric type's (a measured fabric), or the
/// default preset's.
pub(crate) fn piece_look(engine: &Engine, piece: &Piece) -> FabricLook {
    fabric_look(engine, piece.fabric())
}

/// The look of a fabric of the project (`None`: the default preset's).
fn fabric_look(engine: &Engine, id: Option<FabricId>) -> FabricLook {
    let fabric = id.and_then(|id| engine.fabrics().iter().find(|f| f.id == id));
    let quilt = fabric.and_then(|f| f.quilting());
    let look = match fabric {
        Some(fabric) => fabric.preset.as_deref().and_then(preset_look).or_else(|| {
            let measurements = fabric.measurements.as_ref()?;
            fabric_type_look(&measurements.fabric_type)
        }),
        None => preset_look(DEFAULT_PRESET),
    };
    let look = look.unwrap_or(FabricLook::DEFAULT);
    match quilt {
        Some(quilt) => {
            let pattern = match quilt.pattern {
                QuiltPattern::Diamonds => 1,
                QuiltPattern::Squares => 2,
                QuiltPattern::Channels => 3,
            };
            look.quilted(pattern, (quilt.size / 1000.0) as f32)
        }
        None => look,
    }
}

/// How thick the cut edge of a thick material is, m (v2 ticket 36; 0 for another fabric: the
/// turned edge of a final picture stays as it was, `hem.rs`).
fn edge_thickness(engine: &Engine, id: Option<FabricId>, look: &FabricLook) -> f32 {
    let fabric = id.and_then(|id| engine.fabrics().iter().find(|f| f.id == id));
    match fabric {
        Some(fabric) if look.is_material() => (fabric.properties.thickness / 1000.0) as f32,
        _ => 0.0,
    }
}

/// The print of a piece, as a texture map.
pub(crate) fn piece_print(engine: &Engine, piece: &Piece) -> Option<TextureMap> {
    print_of(engine, piece.print())
}

/// A print of the project, as a texture map.
fn print_of(engine: &Engine, id: Option<PrintId>) -> Option<TextureMap> {
    let print = engine.prints().iter().find(|p| Some(p.id) == id)?;
    let image = engine.image(print.image)?;
    Some(print_map(
        print.image.0,
        print.repeat,
        image.height_for(print.repeat),
        print.angle,
        [print.offset.x, print.offset.y],
    ))
}

/// The logos of a piece, as texture maps, in the order they were added.
pub(crate) fn piece_logos(engine: &Engine, piece: &Piece) -> Vec<TextureMap> {
    engine
        .logos()
        .iter()
        .filter(|logo| logo.piece == piece.id())
        .filter_map(|logo| {
            let image = engine.image(logo.image)?;
            let center = logo.center(piece);
            Some(logo_map(
                logo.image.0,
                [center.x, center.y],
                logo.width,
                image.height_for(logo.width),
                logo.angle,
            ))
        })
        .collect()
}

/// The fabric and the print that a piece wears in a colorway (v2 ticket 10: a mockup of each),
/// as `ColorwayPiece` of the snapshot gives them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Worn {
    pub(crate) piece: PieceId,
    pub(crate) fabric: Option<FabricId>,
    pub(crate) print: Option<PrintId>,
}

/// The topstitch of a piece (v2 ticket 17): the thread lines of its trims, one [`Stitching`] per
/// trim, in the trim's color.
pub(crate) fn piece_stitches(engine: &Engine, piece: PieceId) -> Vec<Stitching> {
    // The pocket marks (v2 ticket 18): a patch pocket and a pocket opening.
    let marks = engine.mark_stitches(piece).map(|(lines, color)| Stitching {
        color: toile_render::fabric_color(color),
        lines: lines
            .iter()
            .map(|line| line.iter().map(|p| [p.x as f32, p.y as f32]).collect())
            .collect(),
    });
    engine
        .trims()
        .iter()
        .filter_map(|trim| {
            let TrimSpec::Topstitch { offset, rows } = trim.spec else {
                return None;
            };
            if !trim.places.iter().any(|p| p.piece == piece) {
                return None;
            }
            let lines: Vec<Vec<[f32; 2]>> = engine
                .trim_lines(trim)
                .iter()
                .filter(|line| line.piece == piece)
                .flat_map(|line| {
                    (0..rows).map(move |row| {
                        line.offset(offset + f64::from(row) * STITCH_ROW_GAP)
                            .points
                            .iter()
                            .map(|p| [p.x as f32, p.y as f32])
                            .collect()
                    })
                })
                .collect();
            Some(Stitching {
                color: toile_render::fabric_color(engine.trim_color(trim)),
                lines,
            })
        })
        .chain(marks)
        .collect()
}

/// Where the visible folds of a piece's pressed pleats lie on the cloth beneath (v2 ticket 24),
/// mm on the pattern: from each placement point, as far as the fold nearest to it (the lines of
/// a pleat run side by side; the placement line itself is only a mark at the edge).
pub(crate) fn pleat_shades(engine: &Engine, id: PieceId) -> Vec<Vec<[f32; 2]>> {
    let Some(piece) = engine.piece(id) else {
        return Vec::new();
    };
    let point = |x: f64, y: f64| [x as f32, y as f32];
    let pleats = piece.geometry().pleats;
    pleats
        .iter()
        .filter(|full| piece.pleat(full.pleat).is_some_and(|p| p.pressed()))
        .flat_map(|full| {
            let of = |kind: PleatLineKind| full.lines.iter().filter(move |l| l.kind == kind);
            of(PleatLineKind::Placement).filter_map(move |mark| {
                let from = mark.from;
                let away =
                    |l: &&toile_engine::PleatLine| (l.from.x - from.x).hypot(l.from.y - from.y);
                let fold = of(PleatLineKind::Fold).min_by(|a, b| away(a).total_cmp(&away(b)))?;
                let (dx, dy) = (fold.to.x - fold.from.x, fold.to.y - fold.from.y);
                Some(vec![point(from.x, from.y), point(from.x + dx, from.y + dy)])
            })
        })
        .collect()
}

/// What a piece shows in the 3D view.
pub(crate) fn piece_surface(engine: &Engine, id: PieceId) -> Surface {
    worn_surface(engine, id, None)
}

/// What a piece shows in the fabric and the print of `worn`, or in its own.
pub(crate) fn worn_surface(engine: &Engine, id: PieceId, worn: Option<&Worn>) -> Surface {
    let Some(piece) = engine.piece(id) else {
        return Surface::default();
    };
    let (fabric, print) = worn.map_or((piece.fabric(), piece.print()), |w| (w.fabric, w.print));
    let look = fabric_look(engine, fabric);
    Surface {
        color: crate::fabric::color_of(engine, fabric),
        look,
        thickness: edge_thickness(engine, fabric, &look),
        print: print_of(engine, print),
        logos: piece_logos(engine, piece),
        stitches: piece_stitches(engine, id),
        pressed: false,
        shades: Vec::new(),
        faced: engine.faced(id).map(|line| line.map(|v| v as f32)),
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Gives the canvas the pixels of an image of the project (v2 ticket 11): `rgba` has
    /// `width × height × 4` bytes (sRGB, not premultiplied). Its prints and logos show from the
    /// next frame. The same ID again replaces it.
    #[wasm_bindgen(js_name = setImage)]
    pub fn set_image(
        &mut self,
        id: f64,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), JsError> {
        if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
            return Err(JsError::new(
                "The image is not RGBA of its width and height.",
            ));
        }
        let limit = self.gpu.device.limits().max_texture_dimension_2d;
        if width > limit || height > limit {
            return Err(JsError::new(&format!(
                "The image is larger than {limit} px."
            )));
        }
        self.renderer.set_texture(
            &self.gpu.device,
            &self.gpu.queue,
            id as u64,
            width,
            height,
            rgba,
        );
        Ok(())
    }

    /// Drops the pixels of an image (it is not in the project any more).
    #[wasm_bindgen(js_name = dropImage)]
    pub fn drop_image(&mut self, id: f64) {
        self.renderer.drop_texture(id as u64);
    }

    /// True if the canvas has the pixels of the image.
    #[wasm_bindgen(js_name = hasImage)]
    pub fn has_image(&self, id: f64) -> bool {
        self.renderer.has_texture(id as u64)
    }

    /// The IDs of the images whose pixels the canvas has, in increasing order.
    #[wasm_bindgen(js_name = imageIds)]
    pub fn image_ids(&self) -> Vec<f64> {
        self.renderer
            .texture_ids()
            .into_iter()
            .map(|id| id as f64)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_engine::Command;

    fn engine() -> Engine {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        Point::new(x, 0.0),
                        Point::new(x + 200.0, 0.0),
                        Point::new(x + 200.0, 300.0),
                        Point::new(x, 300.0),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        engine
    }

    /// v2 ticket 24: the 3D view shades the cloth where a pressed fold lies on it, along the
    /// placement lines; a skirt without pleats has no shade.
    #[test]
    fn a_pressed_pleat_has_a_shade_where_its_fold_lies() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "P".into() })
            .unwrap();
        engine
            .apply(Command::AddDesign {
                template: "a-line-skirt".into(),
                size: toile_engine::DesignSize::Chart {
                    chart: "vn-women".into(),
                    size: "M".into(),
                },
                options: Default::default(),
                names: toile_engine::DesignNames {
                    design: "Skirt".into(),
                    fabric: "Fabric".into(),
                    pieces: Default::default(),
                },
            })
            .unwrap();
        let shades = |engine: &Engine| -> usize {
            engine
                .pieces()
                .map(|p| pleat_shades(engine, p.id()).len())
                .sum()
        };
        assert_eq!(shades(&engine), 0);
        let design = engine.snapshot().project.unwrap().designs[0].id;
        engine
            .apply(Command::SetDesignDetail {
                design,
                attach: "waist".into(),
                detail: Some("pleats-box-skirt".into()),
                names: Default::default(),
            })
            .unwrap();
        // One placement line for each knife of each pleat.
        let placements: usize = engine
            .pieces()
            .flat_map(|p| p.geometry().pleats)
            .flat_map(|full| full.lines)
            .filter(|l| l.kind == toile_engine::PleatLineKind::Placement)
            .count();
        assert!(placements > 0);
        assert_eq!(shades(&engine), placements);
        // Down to the hem, as the fold that lies there.
        for piece in engine.pieces() {
            for line in pleat_shades(&engine, piece.id()) {
                let [a, b] = [line[0], line[1]];
                assert!((b[0] - a[0]).hypot(b[1] - a[1]) > 400.0, "{a:?} {b:?}");
            }
        }
    }

    /// A print matches across the seam of two pieces that touch in the pattern with the same
    /// grain: the shared edge has the same texture coordinates in both.
    #[test]
    fn a_print_matches_across_pieces_that_line_up_in_the_pattern() {
        let mut engine = engine();
        let ids: Vec<PieceId> = engine.pieces().map(|p| p.id()).collect();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&64u32.to_be_bytes());
        png.extend_from_slice(&32u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        engine
            .apply(Command::AddImage {
                name: "Dots".into(),
                bytes: toile_engine::ImageBytes::new(png),
                usage: toile_engine::ImageUsage::Print,
                pieces: ids.clone(),
            })
            .unwrap();
        let left = engine.piece(ids[0]).unwrap();
        let right = engine.piece(ids[1]).unwrap();
        let (a, b) = (
            piece_print(&engine, left).unwrap(),
            piece_print(&engine, right).unwrap(),
        );
        for y in [0.0f32, 120.0, 300.0] {
            let uv_left = piece_uvs(left, [[200.0, y]].into_iter())[0];
            let uv_right = piece_uvs(right, [[200.0, y]].into_iter())[0];
            assert_eq!(a.apply(uv_left), b.apply(uv_right));
        }
        assert!(piece_logos(&engine, left).is_empty());
        let surface = piece_surface(&engine, ids[0]);
        assert_eq!(surface.look, preset_look(DEFAULT_PRESET).unwrap());
        assert!(surface.print.is_some());
    }

    /// Cloth cut on the fold is one piece: with the grain along or across the fold line the UV goes
    /// on across it with one step (a triangle across it is not squeezed). A bias grain is mirrored.
    #[test]
    fn the_fabric_goes_on_across_the_fold() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let corners = [(0.0, 0.0), (200.0, 0.0), (200.0, 300.0), (0.0, 300.0)];
        engine
            .apply(Command::AddPiece {
                points: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap();
        let (id, fold) = (piece.id(), piece.outline()[3].start);
        engine.apply(Command::SetFold { segment: fold }).unwrap();
        for (angle, mirrored) in [(0.0, false), (90.0, false), (180.0, false), (30.0, true)] {
            engine
                .apply(Command::SetGrainAngle { piece: id, angle })
                .unwrap();
            let piece = engine.piece(id).unwrap();
            assert_eq!(uv_mirror(piece).is_some(), mirrored, "{angle}");
            let uv = piece_uvs(
                piece,
                [[-10.0, 80.0], [0.0, 80.0], [10.0, 80.0]].into_iter(),
            );
            let step = |i: usize| [uv[i + 1][0] - uv[i][0], uv[i + 1][1] - uv[i][1]];
            let same = (0..2).all(|k| (step(0)[k] - step(1)[k]).abs() < 1.0e-6);
            assert_eq!(same, !mirrored, "{angle}: {uv:?}");
        }
    }
}
