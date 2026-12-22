//! The WGSL goes into the app's wasm as text: without its comments and indentation it is smaller
//! to download (v2 ticket 20). The line numbers stay, so an error of the shader compiler names the
//! line of the source file. WGSL has no strings, so `//` starts a comment.

fn main() {
    println!("cargo::rerun-if-changed=src/solver.wgsl");
    let source = std::fs::read_to_string("src/solver.wgsl").expect("src/solver.wgsl");
    let bare: String = source
        .lines()
        .map(|line| format!("{}\n", line.split("//").next().unwrap_or_default().trim()))
        .collect();
    let out = std::env::var("OUT_DIR").expect("cargo gives OUT_DIR");
    std::fs::write(format!("{out}/solver.wgsl"), bare).expect("OUT_DIR/solver.wgsl");
}
