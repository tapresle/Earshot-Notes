use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib = manifest_dir.join("../../vendor/whisper/macos-arm64/libearshot_whisper.dylib");
    let lib = lib.canonicalize().unwrap_or(lib);
    println!(
        "cargo:rustc-env=EARSHOT_WHISPER_VENDOR_LIBRARY={}",
        lib.display()
    );
    println!("cargo:rerun-if-changed=build.rs");
}
