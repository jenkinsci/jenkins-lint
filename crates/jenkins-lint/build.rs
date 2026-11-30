//! Compress the bundled step catalog, which `--plugins` reads.

use std::path::Path;

fn main() {
    let src = "catalog/steps.json";
    println!("cargo:rerun-if-changed={src}");
    let json = std::fs::read(src).expect("catalog/steps.json");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("steps.json.deflate");
    std::fs::write(out, miniz_oxide::deflate::compress_to_vec(&json, 9)).unwrap();
}
