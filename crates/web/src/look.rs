//! The look of the pieces in the 3D view (v2 ticket 11): each piece's [`Surface`] (its fabric's
//! color and procedural look, its print, its logos) and the UV of each vertex, for the placed
//! pieces (`viewport_pieces.rs`), the cloth (`fabric.rs`, `simulation.rs`) and the glTF export.
//!
//! - UV: `x, y` the grain coordinates in metres (`toile_avatar::scene::grain_uv`; on the mirrored
//!   half of a folded piece, those of its mirror image, as the export's TEXCOORD_0), `z, w` the
//!   pattern position in mm (for the logos, which are on one place of the full piece).
//! - The textures of the images: the app decodes each image of the project and gives its pixels
//!   to the canvas (`ViewportCanvas.setImage`); until then its print or logo is not drawn.

use toile_avatar::scene::grain_uv;
use toile_engine::geometry::Point;
use toile_engine::{DEFAULT_PRESET, Engine, Mirror, Piece, PieceId, STITCH_ROW_GAP, TrimSpec};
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

/// The UV of each pattern point (mm) of a piece's mesh.
pub(crate) fn piece_uvs(piece: &Piece, pattern: impl Iterator<Item = [f32; 2]>) -> Vec<[f32; 4]> {
    let grain = piece.grainline();
    let warp = [grain.warp().x, grain.warp().y];
    let weft = [grain.weft().x, grain.weft().y];
    let mirror = piece.image_mirror();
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
    let fabric = piece
        .fabric()
        .and_then(|id| engine.fabrics().iter().find(|f| f.id == id));
    let look = match fabric {
        Some(fabric) => fabric.preset.as_deref().and_then(preset_look).or_else(|| {
            let measurements = fabric.measurements.as_ref()?;
            fabric_type_look(&measurements.fabric_type)
        }),
        None => preset_look(DEFAULT_PRESET),
    };
    look.unwrap_or(FabricLook::DEFAULT)
}

/// The print of a piece, as a texture map.
pub(crate) fn piece_print(engine: &Engine, piece: &Piece) -> Option<TextureMap> {
    let print = engine
        .prints()
        .iter()
        .find(|p| Some(p.id) == piece.print())?;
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

/// The topstitch of a piece (v2 ticket 17): the thread lines of its trims, one [`Stitching`] per
/// trim, in the trim's color.
pub(crate) fn piece_stitches(engine: &Engine, piece: PieceId) -> Vec<Stitching> {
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
        .collect()
}

/// What a piece shows in the 3D view.
pub(crate) fn piece_surface(engine: &Engine, id: PieceId) -> Surface {
    let Some(piece) = engine.piece(id) else {
        return Surface::default();
    };
    Surface {
        color: crate::fabric::piece_color(engine, id),
        look: piece_look(engine, piece),
        print: piece_print(engine, piece),
        logos: piece_logos(engine, piece),
        stitches: piece_stitches(engine, id),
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
}
