//! Writes the sample mannequin to `crates/avatar/assets/mannequin.glb`.
//!
//! `cargo run -p toile-avatar --release --bin make-mannequin`
//!
//! Run it after a change in `src/mannequin.rs`, then commit the file. The app loads it as a static
//! asset; `cargo test -p toile-avatar` checks that the file and the code agree.

use std::path::Path;

use toile_avatar::{glb, mannequin};

fn main() {
    let mesh = mannequin::generate();
    mesh.validate().expect("the mannequin mesh is valid");
    let bytes = glb::write(&mesh, mannequin::ASSET_INFO);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/mannequin.glb");
    std::fs::write(&path, &bytes).expect("can write the asset");
    let bounds = mesh.bounds().expect("the mesh has vertices");
    println!(
        "{}: {} vertices, {} triangles, {:.1} KB, {:.3} x {:.3} x {:.3} m",
        path.display(),
        mesh.vertex_count(),
        mesh.triangle_count(),
        bytes.len() as f64 / 1024.0,
        bounds.size().x,
        bounds.size().y,
        bounds.size().z,
    );
}
