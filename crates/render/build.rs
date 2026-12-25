//! The WGSL goes into the app's wasm as text: without its comments and indentation it is about
//! 4 KB smaller to download (v2 ticket 20). The line numbers stay, so an error of the shader
//! compiler names the line of the source file. WGSL has no strings, so `//` starts a comment.

fn main() {
    let out = std::env::var("OUT_DIR").expect("cargo gives OUT_DIR");
    for name in [
        "pattern.wgsl",
        "fit_map.wgsl",
        "viewport.wgsl",
        "person.wgsl",
        "viewport_live.wgsl",
        "person_live.wgsl",
        "studio.wgsl",
        "viewport_studio.wgsl",
        "person_studio.wgsl",
        "person_depth.wgsl",
        "studio_resolve.wgsl",
        "material.wgsl",
    ] {
        println!("cargo::rerun-if-changed=src/{name}");
        let source = std::fs::read_to_string(format!("src/{name}")).expect(name);
        let bare: String = source
            .lines()
            .map(|line| format!("{}\n", line.split("//").next().unwrap_or_default().trim()))
            .collect();
        std::fs::write(format!("{out}/{name}"), bare).expect(name);
    }
}
