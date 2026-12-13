//! Carries the built web app (`assets/web`) in the binary: writes a list of its files, each read
//! with `include_bytes!`, for `webhost` to serve.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, base, out);
        } else if let Ok(relative) = path.strip_prefix(base) {
            let name = relative.to_string_lossy().replace('\\', "/");
            out.push((name, path));
        }
    }
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("a manifest dir"));
    let assets = manifest.join("assets/web");
    println!("cargo:rerun-if-changed=assets/web");
    println!("cargo:rerun-if-changed=build.rs");
    let mut files = Vec::new();
    walk(&assets, &assets, &mut files);
    files.sort();
    let mut code = String::from(
        "/// The files of the built web app, by path.\npub static FILES: &[(&str, &[u8])] = &[\n",
    );
    for (name, path) in &files {
        code.push_str(&format!(
            "    ({name:?}, include_bytes!({:?})),\n",
            path.to_string_lossy()
        ));
    }
    code.push_str("];\n");
    let out = PathBuf::from(env::var("OUT_DIR").expect("an out dir")).join("web_assets.rs");
    fs::write(out, code).expect("the list of files is written");
}
