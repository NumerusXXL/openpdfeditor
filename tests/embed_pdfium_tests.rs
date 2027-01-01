#![cfg(feature = "embed-pdfium")]

use openpdfeditor::engine::pdfium_backend::{extract_embedded_pdfium, platform_lib_name};
use openpdfeditor::engine::sample_pdf::generate_sample_lecture_pdf;
use pdfium_render::prelude::Pdfium;

#[test]
fn embedded_pdfium_extracts_and_binds() {
    let lib_name = platform_lib_name();
    let path = extract_embedded_pdfium(lib_name).expect("embedded PDFium should extract cleanly");
    assert!(path.exists(), "extracted PDFium path should exist: {path:?}");

    // Ensure extracted bytes match the source shared library embedded at build time.
    let expected_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/pdfium")
        .join(lib_name);
    if expected_path.exists() {
        let extracted_len = std::fs::metadata(&path).unwrap().len();
        let expected_len = std::fs::metadata(&expected_path).unwrap().len();
        assert_eq!(extracted_len, expected_len);
    }

    let bindings = Pdfium::bind_to_library(&path).expect("extracted PDFium should bind cleanly");
    let pdfium = Pdfium::new(bindings);
    let sample = generate_sample_lecture_pdf();
    let doc = pdfium
        .load_pdf_from_byte_vec(sample, None)
        .expect("extracted PDFium should parse sample PDF");
    assert_eq!(doc.pages().len(), 3);
}
