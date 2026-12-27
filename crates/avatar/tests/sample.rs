//! The bundled sample avatar (`assets/mannequin.glb`): it loads through the glTF path, it has the
//! expected size and shape, and it is what the generator makes today.

use glam::Vec3;
use toile_avatar::{Mesh, SAMPLE_GLB, glb, mannequin};

fn sample() -> Mesh {
    glb::read(SAMPLE_GLB).expect("the bundled avatar loads")
}

#[test]
fn the_sample_loads_with_a_small_mesh() {
    let mesh = sample();
    mesh.validate().unwrap();
    assert!(
        (5_000..12_000).contains(&mesh.vertex_count()),
        "{} vertices",
        mesh.vertex_count()
    );
    assert_eq!(mesh.triangle_count(), mesh.indices.len() / 3);
    assert!(SAMPLE_GLB.len() < 300 * 1024, "{} bytes", SAMPLE_GLB.len());
}

#[test]
fn the_sample_is_a_1_75_m_person_standing_on_the_floor_facing_plus_z() {
    let bounds = sample().bounds().unwrap();
    let size = bounds.size();
    assert!((size.y - 1.75).abs() < 0.01, "height {}", size.y);
    assert!(bounds.min.y.abs() < 0.002, "feet at y = {}", bounds.min.y);
    // The arms hang at 30° (v2 ticket 43): the hands are about 1.05 m apart. Symmetric about x = 0.
    assert!(size.x > 0.95 && size.x < 1.15, "width {}", size.x);
    assert!((bounds.min.x + bounds.max.x).abs() < 0.005);
    assert!(size.z > 0.25 && size.z < 0.4, "depth {}", size.z);
}

#[test]
fn the_toes_point_to_plus_z() {
    let mesh = sample();
    let soles: Vec<f32> = mesh
        .positions
        .iter()
        .filter(|p| p[1] < 0.02)
        .map(|p| p[2])
        .collect();
    let (min, max) = soles
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &z| (a.min(z), b.max(z)));
    // The heel is a little behind the ankle, the toes well in front.
    assert!(max > 0.14 && min > -0.08, "soles from z = {min} to {max}");
}

#[test]
fn the_normals_point_out_and_the_triangles_face_them() {
    let mesh = sample();
    let mut agree = 0;
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[triangle[i] as usize]));
        let face = (b - a).cross(c - a);
        let normal = Vec3::from_array(mesh.normals[triangle[0] as usize]);
        if face.dot(normal) > 0.0 {
            agree += 1;
        }
    }
    // Counter-clockwise from outside, everywhere (a few slivers may be degenerate).
    assert!(
        agree as f64 >= 0.999 * mesh.triangle_count() as f64,
        "{agree}"
    );
    // The head's top normal points up, the torso's front normal points forward.
    let top = mesh
        .positions
        .iter()
        .zip(&mesh.normals)
        .max_by(|a, b| a.0[1].total_cmp(&b.0[1]))
        .unwrap();
    assert!(top.1[1] > 0.9, "{top:?}");
    let waist_front = mesh
        .positions
        .iter()
        .zip(&mesh.normals)
        .filter(|(p, _)| p[0].abs() < 0.03 && (p[1] - 1.1).abs() < 0.03)
        .max_by(|a, b| a.0[2].total_cmp(&b.0[2]))
        .unwrap();
    assert!(waist_front.1[2] > 0.9, "{waist_front:?}");
}

#[test]
fn the_mesh_is_closed() {
    // Every edge has a twin in the opposite direction: no holes.
    let mesh = sample();
    let mut edges = std::collections::HashMap::new();
    for triangle in mesh.indices.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
            *edges.entry((a, b)).or_insert(0i32) += 1;
        }
    }
    let open = edges
        .iter()
        .filter(|((a, b), count)| edges.get(&(*b, *a)).copied().unwrap_or(0) != **count)
        .count();
    assert_eq!(open, 0);
}

#[test]
fn the_asset_is_what_the_generator_makes() {
    // If this fails after a change in src/mannequin.rs, run:
    //   cargo run -p toile-avatar --release --bin make-mannequin
    let generated = toile_avatar::Avatar::make_sample().shape().generate();
    let bundled = sample();
    assert_eq!(generated.vertex_count(), bundled.vertex_count());
    assert_eq!(generated.indices, bundled.indices);
    let largest = generated
        .positions
        .iter()
        .zip(&bundled.positions)
        .chain(generated.normals.iter().zip(&bundled.normals))
        .map(|(a, b)| {
            (Vec3::from_array(*a) - Vec3::from_array(*b))
                .abs()
                .max_element()
        })
        .fold(0.0, f32::max);
    assert!(largest < 1e-4, "{largest}");
}

#[test]
fn the_asset_is_valid_gltf() {
    // The gltf crate validates the JSON (accessor min and max, indices, buffer views).
    let gltf = gltf::Gltf::from_slice(SAMPLE_GLB).expect("valid glTF 2.0");
    let asset = &gltf.document.as_json().asset;
    assert_eq!(
        asset.copyright.as_deref(),
        Some(mannequin::ASSET_INFO.copyright)
    );
}
