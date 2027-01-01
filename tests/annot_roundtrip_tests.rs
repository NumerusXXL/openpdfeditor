use openpdfeditor::engine::annot_reader::{read_annotations, strip_editable_annotations};
use openpdfeditor::engine::coords::{pdf_rect_to_screen, PageMetrics, PdfPoint, PdfRect};
use openpdfeditor::engine::exporter::{build_export_bytes, write_atomic};
use openpdfeditor::engine::pdfium_backend::{init_pdfium, render_pdf_page};
use openpdfeditor::engine::sample_pdf::generate_sample_lecture_pdf;
use openpdfeditor::model::{Annotation, AnnotationKind, InkColor, ShapeKind, StudyColor};

#[test]
fn annotation_roundtrip_and_pdfium_pixel_render() {
    let base_pdf = generate_sample_lecture_pdf();
    let pdfium = init_pdfium().expect("PDFium must be available in target/pdfium");

    // Pick a clean blank white area on page 1 (bottom right above footer) for unmistakable pixel checks
    let hl_quad = PdfRect::new(120.0, 620.0, 320.0, 640.0);
    let mut highlight = Annotation::new(
        0,
        AnnotationKind::Highlight {
            quads: vec![hl_quad],
            freehand_paths: Vec::new(),
        },
        StudyColor::Yellow.rgb(),
    );
    highlight.quoted_text = "Optimal substructure".into();
    highlight.comment = "Klausurrelevant: Lösung mit ä, ö, ü, ß und €!".into();

    let mut underline = Annotation::new(
        0,
        AnnotationKind::Underline {
            quads: vec![PdfRect::new(120.0, 580.0, 300.0, 596.0)],
        },
        StudyColor::Sky.stroke_rgb(),
    );
    underline.comment = "Important definition".into();

    let squiggly = Annotation::new(
        0,
        AnnotationKind::Squiggly {
            quads: vec![PdfRect::new(120.0, 550.0, 260.0, 565.0)],
        },
        StudyColor::Rose.stroke_rgb(),
    );

    let strike = Annotation::new(
        0,
        AnnotationKind::StrikeOut {
            quads: vec![PdfRect::new(120.0, 520.0, 250.0, 535.0)],
        },
        StudyColor::Lavender.stroke_rgb(),
    );

    let mut note = Annotation::new(
        0,
        AnnotationKind::StickyNote {
            pos: PdfPoint::new(490.0, 740.0),
        },
        StudyColor::Mint.rgb(),
    );
    note.comment = "Übung 3 prüfen — Größe ≤ 100€".into();

    let ink = Annotation::new(
        0,
        AnnotationKind::Ink {
            paths: vec![vec![
                PdfPoint::new(360.0, 180.0),
                PdfPoint::new(460.0, 180.0),
                PdfPoint::new(460.0, 240.0),
            ]],
        },
        InkColor::Crimson.rgb(),
    );

    let mut freetext = Annotation::new(
        0,
        AnnotationKind::FreeText {
            rect: PdfRect::new(350.0, 90.0, 520.0, 130.0),
            text: "Merke: O((V+E) log V) für Dijkstra".into(),
            font_size: 11.0,
        },
        InkColor::RoyalBlue.rgb(),
    );
    freetext.comment = "Merke: O((V+E) log V) für Dijkstra".into();

    let arrow = Annotation::new(
        1,
        AnnotationKind::Shape {
            kind: ShapeKind::Arrow,
            start: PdfPoint::new(120.0, 400.0),
            end: PdfPoint::new(260.0, 460.0),
        },
        InkColor::Forest.rgb(),
    );

    let rect_shape = Annotation::new(
        1,
        AnnotationKind::Shape {
            kind: ShapeKind::Rect,
            start: PdfPoint::new(80.0, 300.0),
            end: PdfPoint::new(200.0, 360.0),
        },
        InkColor::Amber.rgb(),
    );

    let annotations = vec![
        highlight,
        underline,
        squiggly,
        strike,
        note,
        ink,
        freetext,
        arrow,
        rect_shape,
    ];

    let exported = build_export_bytes(Some(&pdfium), &base_pdf, &[], &[], &annotations, false)
        .expect("Export should succeed");

    // Atomic save to disk and reload
    let tmp = tempfile::tempdir().unwrap();
    let saved_path = tmp.path().join("annotated_lecture.pdf");
    write_atomic(&saved_path, &exported).unwrap();
    let reloaded_bytes = std::fs::read(&saved_path).unwrap();

    // 1. Structural round-trip via lopdf reader (including UTF-16BE umlauts!)
    let parsed = read_annotations(&reloaded_bytes);
    assert_eq!(parsed.len(), annotations.len(), "All 9 annotations must round-trip");

    let hl_back = parsed
        .iter()
        .find(|a| matches!(a.kind, AnnotationKind::Highlight { .. }))
        .expect("Highlight missing");
    assert!(
        hl_back.comment.contains("ä, ö, ü, ß und €"),
        "German UTF-16BE characters corrupted: {:?}",
        hl_back.comment
    );
    assert_eq!(hl_back.quoted_text, "Optimal substructure");

    let note_back = parsed
        .iter()
        .find(|a| matches!(a.kind, AnnotationKind::StickyNote { .. }))
        .expect("Sticky note missing");
    assert!(note_back.comment.contains("Übung 3"));

    let ft_back = parsed
        .iter()
        .find(|a| matches!(a.kind, AnnotationKind::FreeText { .. }))
        .expect("FreeText missing");
    assert!(ft_back.comment.contains("für Dijkstra"));

    // 2. Display-copy stripper removes editable annotations cleanly (no double drawing)
    let stripped = strip_editable_annotations(&reloaded_bytes);
    assert!(
        read_annotations(&stripped).is_empty(),
        "Display copy must have all editable annotations stripped"
    );

    // 3. Render saved PDF with PDFium and verify colored pixels actually appear (proves /AP streams work!)
    let before_doc = pdfium.load_pdf_from_byte_vec(base_pdf, None).unwrap();
    let before_img = render_pdf_page(&before_doc, 0, 1.5, 0, false).unwrap();

    let after_doc = pdfium.load_pdf_from_byte_vec(reloaded_bytes, None).unwrap();
    let after_img = render_pdf_page(&after_doc, 0, 1.5, 0, false).unwrap();
    assert_eq!(before_img.width, after_img.width);
    assert_eq!(before_img.height, after_img.height);

    // Verify yellow highlight pixels differ inside hl_quad
    let metrics = PageMetrics::new(595.28, 841.89, 0);
    let sr = pdf_rect_to_screen(hl_quad, metrics, 1.5);
    let mut yellow_tinted = 0usize;
    for y in (sr.y as usize + 2)..((sr.y + sr.height) as usize).saturating_sub(2) {
        for x in (sr.x as usize + 4)..((sr.x + sr.width) as usize).saturating_sub(4) {
            let i = (y * after_img.width as usize + x) * 4;
            let (r, g, b) = (after_img.rgba[i], after_img.rgba[i + 1], after_img.rgba[i + 2]);
            // Yellow highlight lowers blue channel relative to red/green
            if r > 180 && g > 170 && b + 25 < r {
                yellow_tinted += 1;
            }
        }
    }
    assert!(
        yellow_tinted > 500,
        "Expected PDFium to render yellow highlight /AP stream pixels, got only {yellow_tinted}"
    );

    // Verify crimson ink stroke rendered visibly on page 1
    let mut red_px = 0usize;
    for px in after_img.rgba.as_chunks::<4>().0 {
        if px[0] > 180 && px[1] < 80 && px[2] < 80 {
            red_px += 1;
        }
    }
    assert!(
        red_px > 40,
        "Expected PDFium to render crimson ink /AP stream pixels, got only {red_px}"
    );

    // 4. Verify underlying PDF text remains intact & searchable
    let text = after_doc.pages().get(0).unwrap().text().unwrap().all();
    assert!(text.contains("Shortest Paths in Weighted Graphs"));
    assert!(text.contains("Optimal Substructure"));
}
