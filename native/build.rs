//! Packs Stockfish into the program, so that a release build is a single file.
use std::{env, path::Path};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(bundled)");
    let windows = env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    let name = if windows { "stockfish.exe" } else { "stockfish" };
    let engine = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../src-tauri/engine").join(name);
    println!("cargo:rerun-if-changed={}", engine.display());
    if engine.exists() {
        println!("cargo:rustc-cfg=bundled");
        println!("cargo:rustc-env=ENGINE={}", engine.display());
    } else if env::var("PROFILE").unwrap() == "release" {
        panic!("put Stockfish at {} first (docs/BUILDING.md, step 2)", engine.display());
    }
}
