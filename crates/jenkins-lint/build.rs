//! Compress the bundled catalogs: the steps that `--plugins` reads and the
//! plugin health scores.

use std::path::Path;

fn main() {
    for name in ["steps.json", "plugin-health.json"] {
        let src = format!("catalog/{name}");
        println!("cargo:rerun-if-changed={src}");
        let json = std::fs::read(&src).expect(&src);
        let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join(format!("{name}.deflate"));
        std::fs::write(out, miniz_oxide::deflate::compress_to_vec(&json, 9)).unwrap();
    }
}
