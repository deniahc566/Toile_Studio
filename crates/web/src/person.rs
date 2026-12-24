//! The person (v2 ticket 22): a human body that the 3D view draws in place of the mannequin. The
//! cloth does not see it: it collides with the mannequin's shape as before.
//!
//! - `fitPerson(person, hair, shape)` of the person module (`crates/person-web`, a wasm module of
//!   its own that the app loads with the person's files) fits them to a shape and gives its meshes
//!   as bytes (about 0.1–0.2 s: the avatar worker does it).
//! - `ViewportCanvas.setPersonTextures` gives the canvas the textures of one kind of person, and
//!   `setPerson` the fitted meshes. It is drawn only with both: the base layer is in the skin
//!   texture, and the person is never shown without it. `setAvatar` drops the meshes.

use toile_avatar::person::Material;
use toile_avatar::person_mesh::PersonMesh;
use toile_render::{PersonMaterial, PersonSurface, Pixels};
use wasm_bindgen::prelude::*;

use crate::ViewportCanvas;

/// The renderer's material of each of the person's.
pub(crate) fn material(material: Material) -> PersonMaterial {
    match material {
        Material::Skin => PersonMaterial::Skin,
        Material::Eyes => PersonMaterial::Eyes,
        Material::Brows => PersonMaterial::Brows,
        Material::Lashes => PersonMaterial::Lashes,
        Material::Hair => PersonMaterial::Hair,
        Material::Shoes => PersonMaterial::Shoes,
    }
}

fn pixels(width: u32, height: u32, rgba: &[u8]) -> Result<Pixels<'_>, JsError> {
    let size = u64::from(width) * u64::from(height) * 4;
    if size == 0 || rgba.len() as u64 != size {
        return Err(JsError::new(
            "A texture of the person has the wrong number of pixels.",
        ));
    }
    Ok(Pixels {
        width,
        height,
        rgba,
    })
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The textures of the person of one kind (0 female, 1 male): the skin with the base layer,
    /// the eyes, brows and lashes, and the hair, each as RGBA pixels with its size.
    #[wasm_bindgen(js_name = setPersonTextures)]
    #[allow(clippy::too_many_arguments)]
    pub fn set_person_textures(
        &mut self,
        kind: u32,
        skin: &[u8],
        skin_width: u32,
        skin_height: u32,
        detail: &[u8],
        detail_width: u32,
        detail_height: u32,
        hair: &[u8],
        hair_width: u32,
        hair_height: u32,
    ) -> Result<(), JsError> {
        let textures = [
            pixels(skin_width, skin_height, skin)?,
            pixels(detail_width, detail_height, detail)?,
            pixels(hair_width, hair_height, hair)?,
        ];
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        if textures.iter().any(|t| t.width > max || t.height > max) {
            return Err(JsError::new(
                "A texture of the person is too large for this device.",
            ));
        }
        self.renderer
            .set_person_textures(&self.gpu.device, &self.gpu.queue, kind, textures);
        Ok(())
    }

    /// Draws the person of `fitted` (the bytes of `fitPerson`) in place of the mannequin, or the
    /// mannequin again (`undefined`). Throws an `Error` if the bytes are not a fitted person;
    /// then the scene does not change.
    #[wasm_bindgen(js_name = setPerson)]
    pub fn set_person(&mut self, fitted: Option<Vec<u8>>) -> Result<(), JsError> {
        let Some(bytes) = fitted else {
            self.renderer.clear_person();
            self.person = None;
            return Ok(());
        };
        let fitted = PersonMesh::from_bytes(&bytes)
            .ok_or_else(|| JsError::new("The person's meshes cannot be read."))?;
        let surfaces: Vec<PersonSurface<'_>> = fitted
            .surfaces
            .iter()
            .map(|s| PersonSurface {
                material: material(s.material),
                color: s.color,
                vertices: bytemuck::cast_slice(&s.vertices),
                indices: &s.indices,
                live: &s.live,
            })
            .collect();
        self.renderer
            .set_person(&self.gpu.device, fitted.kind.code(), &surfaces);
        self.person = Some(fitted);
        Ok(())
    }

    /// The skin tone: the skin's color is multiplied by these (linear; 1: as painted).
    #[wasm_bindgen(js_name = setPersonTone)]
    pub fn set_person_tone(&mut self, red: f32, green: f32, blue: f32) {
        self.renderer
            .set_person_tone(&self.gpu.device, [red, green, blue]);
    }

    /// Whether the person is drawn (its meshes and the textures of its kind are there).
    #[wasm_bindgen(js_name = hasPerson)]
    pub fn has_person(&self) -> bool {
        self.renderer.has_person()
    }
}
