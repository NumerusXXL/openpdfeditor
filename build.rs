use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use flate2::write::GzEncoder;
use flate2::Compression;

fn main() {
    println!("cargo:rerun-if-env-changed=PDFIUM_EMBED_PATH");

    if env::var_os("CARGO_FEATURE_EMBED_PDFIUM").is_none() {
        return;
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let lib_name = match target_os.as_str() {
        "windows" => "pdfium.dll",
        "macos" => "libpdfium.dylib",
        _ => "libpdfium.so",
    };

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let src_path = match env::var("PDFIUM_EMBED_PATH") {
        Ok(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => manifest_dir.join("target").join("pdfium").join(lib_name),
    };

    println!("cargo:rerun-if-changed={}", src_path.display());

    let raw = fs::read(&src_path).unwrap_or_else(|e| {
        panic!(
            "embed-pdfium requires {src} ({e}). Run scripts/fetch-pdfium.sh (Linux/macOS) or scripts/fetch-pdfium.ps1 (Windows), or set PDFIUM_EMBED_PATH.",
            src = src_path.display()
        )
    });

    println!("cargo:rustc-env=OPE_PDFIUM_RAW_LEN={}", raw.len());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dst_path = out_dir.join("pdfium.bin.gz");
    let file = File::create(&dst_path).expect("failed to create OUT_DIR/pdfium.bin.gz");
    let mut encoder = GzEncoder::new(file, Compression::fast());
    encoder
        .write_all(&raw)
        .expect("failed to compress PDFium library");
    encoder.finish().expect("failed to finish gzip stream");
}
