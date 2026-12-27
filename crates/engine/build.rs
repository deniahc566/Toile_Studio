//! Copies the built-in templates, details, flats and size charts to `OUT_DIR` without their
//! layout, so that the app's first load does not carry indentation (v2 ticket 35). Only white
//! space between the values goes; the order of the keys and the strings stay as written.

use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    for folder in ["templates", "details", "flats"] {
        println!("cargo:rerun-if-changed={folder}");
        fs::create_dir_all(out.join(folder)).expect("a folder in OUT_DIR");
        for entry in fs::read_dir(folder).expect("the folder of built-in files") {
            let path = entry.expect("a file").path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let json = fs::read_to_string(&path).expect("a UTF-8 file");
            let name = path.file_name().expect("a file name");
            fs::write(out.join(folder).join(name), compact(&json)).expect("write to OUT_DIR");
        }
    }
}

/// `json` without the white space outside its strings.
fn compact(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in json.chars() {
        if in_string {
            in_string = escaped || c != '"';
            escaped = !escaped && c == '\\';
        } else if c.is_ascii_whitespace() {
            continue;
        } else {
            in_string = c == '"';
        }
        out.push(c);
    }
    out
}
