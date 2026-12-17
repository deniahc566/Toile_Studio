//! Writes the default mannequin to `crates/avatar/assets/`: its mesh `mannequin.glb` and its shape
//! and arrangement points `mannequin.avatar` (`toile_avatar::Avatar::to_bytes`).
//!
//! `cargo run -p toile-avatar --release --bin make-mannequin`
//!
//! Run it after a change in `src/mannequin.rs` or `src/arrange.rs`, then commit the files. The
//! app loads the mesh as a static asset; the avatar bytes are in the code (`SAMPLE_AVATAR`).
//! `cargo test -p toile-avatar` checks that the files and the code agree.

use std::path::Path;

use toile_avatar::{Avatar, glb, mannequin};

fn main() {
    let avatar = Avatar::make_sample();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    std::fs::write(assets.join("mannequin.avatar"), avatar.to_bytes())
        .expect("can write the avatar");
    let mesh = avatar.shape().generate();
    mesh.validate().expect("the mannequin mesh is valid");
    let bytes = glb::write(&mesh, mannequin::ASSET_INFO);
    let path = assets.join("mannequin.glb");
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
