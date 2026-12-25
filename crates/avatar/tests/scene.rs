//! The garment export's pieces: the UV mapping from the pattern and the grainline, the sRGB to
//! linear conversion, and the multi-mesh `.glb` writer (read back with the `gltf` crate).

use toile_avatar::glb::AssetInfo;
use toile_avatar::scene::{
    Material, SceneImage, SceneMesh, TextureRef, grain_axes, grain_uv, smooth_normals,
    srgb_to_linear, write_scene,
};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_grainline_at_zero_gives_the_pattern_in_metres() {
    let (warp, weft) = grain_axes(0.0);
    let uv = grain_uv([300.0, 450.0], warp, weft);
    assert!(close(uv[0], 0.3) && close(uv[1], 0.45), "{uv:?}");
}

#[test]
fn a_rotated_grainline_puts_u_along_the_weft_and_v_along_the_warp() {
    // A grainline turned 90 degrees: warp = (-1, 0), weft = (0, 1).
    let (warp, weft) = grain_axes(std::f64::consts::FRAC_PI_2);
    assert!(close(warp[0] as f32, -1.0) && close(weft[1] as f32, 1.0));
    // One metre along the weft (pattern +y): u = 1, v = 0.
    let along_weft = grain_uv([0.0, 1000.0], warp, weft);
    assert!(
        close(along_weft[0], 1.0) && close(along_weft[1], 0.0),
        "{along_weft:?}"
    );
    // 200 mm against the warp (pattern +x): v = -0.2, u = 0.
    let along_x = grain_uv([200.0, 0.0], warp, weft);
    assert!(
        close(along_x[0], 0.0) && close(along_x[1], -0.2),
        "{along_x:?}"
    );
}

#[test]
fn a_30_degree_grainline_keeps_distances_along_its_own_axes() {
    let a = 30f64.to_radians();
    let (warp, weft) = grain_axes(a);
    // A point 500 mm along the warp from the origin has v = 0.5 and u = 0.
    let p = [(500.0 * warp[0]) as f32, (500.0 * warp[1]) as f32];
    let uv = grain_uv(p, warp, weft);
    assert!(close(uv[0], 0.0) && close(uv[1], 0.5), "{uv:?}");
    // The mapping keeps lengths (it is a rotation), 1 UV unit = 1 m.
    let q = [120.0f32, -70.0];
    let (u0, u1) = (grain_uv([0.0, 0.0], warp, weft), grain_uv(q, warp, weft));
    let length = ((u1[0] - u0[0]).powi(2) + (u1[1] - u0[1]).powi(2)).sqrt();
    assert!((f64::from(length) - (120f64.hypot(70.0)) / 1000.0).abs() < 1e-6);
}

#[test]
fn srgb_goes_to_linear_with_the_standard_curve() {
    assert_eq!(srgb_to_linear(0.0), 0.0);
    assert!(close(srgb_to_linear(1.0), 1.0));
    assert!((srgb_to_linear(0.5) - 0.214_041).abs() < 1e-5);
    assert!(close(srgb_to_linear(0.04), 0.04 / 12.92));
}

fn quad(name: &str, material: usize, uvs: bool) -> SceneMesh {
    let positions = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    SceneMesh {
        name: name.into(),
        normals: smooth_normals(&positions, &indices),
        uvs: uvs.then(|| vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]),
        uvs1: None,
        positions,
        indices,
        material,
    }
}

#[test]
fn a_scene_reads_back_with_its_meshes_materials_uvs_and_normals() {
    let materials = [
        Material {
            name: "Denim \"2\"".into(),
            base_color: [0.1, 0.2, 0.3, 1.0],
            double_sided: true,
            roughness: 0.9,
            texture: None,
            blend: false,
            cutoff: None,
        },
        Material {
            name: "Avatar".into(),
            base_color: [0.5, 0.5, 0.5, 1.0],
            double_sided: false,
            roughness: 1.0,
            texture: None,
            blend: false,
            cutoff: None,
        },
    ];
    let bytes = write_scene(
        &[quad("Front", 0, true), quad("Avatar", 1, false)],
        &materials,
        &[],
        AssetInfo {
            generator: "test",
            copyright: "",
            name: "",
        },
    );
    let file = gltf::Gltf::from_slice(&bytes).unwrap();
    let document = &file.document;
    assert_eq!(document.meshes().count(), 2);
    let mesh = document.meshes().next().unwrap();
    let primitive = mesh.primitives().next().unwrap();
    let reader = primitive.reader(|_| file.blob.as_deref());
    assert_eq!(reader.read_positions().unwrap().count(), 4);
    assert_eq!(
        reader.read_normals().unwrap().next().unwrap(),
        [0.0, 0.0, 1.0]
    );
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).unwrap().into_f32().collect();
    assert_eq!(uvs[2], [1.0, 1.0]);
    let material = primitive.material();
    assert!(material.double_sided());
    assert_eq!(
        material.pbr_metallic_roughness().base_color_factor(),
        [0.1, 0.2, 0.3, 1.0]
    );
    let avatar = document
        .meshes()
        .nth(1)
        .unwrap()
        .primitives()
        .next()
        .unwrap();
    assert!(avatar.get(&gltf::Semantic::TexCoords(0)).is_none());
    assert!(!avatar.material().double_sided());
}

/// Toile v2 ticket 11: a print (repeating, on TEXCOORD_1) and a logo (clamped, blended) carry
/// their image in the binary chunk.
#[test]
fn a_scene_carries_its_images_and_textures() {
    let png = b"\x89PNG\r\n\x1a\n fake".to_vec();
    let images = [SceneImage {
        name: "Dots".into(),
        mime: "image/png",
        bytes: png.clone(),
    }];
    let material = |name: &str, tex_coord, repeat, blend| Material {
        name: name.into(),
        base_color: [1.0; 4],
        double_sided: true,
        roughness: 0.8,
        texture: Some(TextureRef {
            image: 0,
            tex_coord,
            repeat,
        }),
        blend,
        cutoff: None,
    };
    let materials = [
        material("Print", 1, true, false),
        material("Logo", 0, false, true),
    ];
    let mut front = quad("Front", 0, true);
    front.uvs1 = Some(vec![[0.0, 0.0], [3.0, 0.0], [3.0, 3.0], [0.0, 3.0]]);
    let bytes = write_scene(
        &[front, quad("Logo", 1, true)],
        &materials,
        &images,
        AssetInfo {
            generator: "test",
            copyright: "",
            name: "",
        },
    );
    let file = gltf::Gltf::from_slice(&bytes).unwrap();
    let document = &file.document;
    assert_eq!(document.images().count(), 1);
    assert_eq!(document.textures().count(), 2, "one image, two samplers");
    let image = document.images().next().unwrap();
    let gltf::image::Source::View { view, mime_type } = image.source() else {
        panic!("the image is in a buffer view");
    };
    assert_eq!(mime_type, "image/png");
    let blob = file.blob.as_deref().unwrap();
    assert_eq!(
        &blob[view.offset()..view.offset() + view.length()],
        &png[..]
    );
    let mut materials = document.materials();
    let print = materials.next().unwrap();
    let info = print.pbr_metallic_roughness().base_color_texture().unwrap();
    assert_eq!(info.tex_coord(), 1);
    assert_eq!(
        info.texture().sampler().wrap_s(),
        gltf::texture::WrappingMode::Repeat
    );
    assert_eq!(print.alpha_mode(), gltf::material::AlphaMode::Opaque);
    let logo = materials.next().unwrap();
    let info = logo.pbr_metallic_roughness().base_color_texture().unwrap();
    assert_eq!(info.tex_coord(), 0);
    assert_eq!(
        info.texture().sampler().wrap_t(),
        gltf::texture::WrappingMode::ClampToEdge
    );
    assert_eq!(logo.alpha_mode(), gltf::material::AlphaMode::Blend);
    let mesh = document.meshes().next().unwrap();
    let primitive = mesh.primitives().next().unwrap();
    let reader = primitive.reader(|_| Some(blob));
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(1).unwrap().into_f32().collect();
    assert_eq!(uvs[2], [3.0, 3.0]);
}

/// v2 ticket 22: hair is cut out of its texture, not blended (no sorting in a viewer).
#[test]
fn a_cut_out_material_is_a_mask() {
    let material = Material {
        name: "Hair".into(),
        base_color: [1.0; 4],
        double_sided: true,
        roughness: 0.6,
        texture: None,
        blend: false,
        cutoff: Some(0.5),
    };
    let info = AssetInfo {
        generator: "test",
        copyright: "",
        name: "",
    };
    let bytes = write_scene(&[quad("Hair", 0, false)], &[material], &[], info);
    let file = gltf::Gltf::from_slice(&bytes).unwrap();
    let material = file.document.materials().next().unwrap();
    assert_eq!(material.alpha_mode(), gltf::material::AlphaMode::Mask);
    assert_eq!(material.alpha_cutoff(), Some(0.5));
}
