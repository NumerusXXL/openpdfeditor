use openpdfeditor::engine::coords::{
    distance_to_polyline, merge_char_rects_into_lines, pdf_rect_to_screen, pdf_to_screen,
    screen_rect_to_pdf, screen_to_pdf, PageMetrics, PdfPoint, PdfRect,
};
use openpdfeditor::model::{Annotation, AnnotationKind, RgbColor, ShapeKind};

#[test]
fn roundtrip_pdf_screen_all_rotations_and_scales() {
    let sample_pts = [
        PdfPoint::new(0.0, 0.0),
        PdfPoint::new(595.28, 841.89),
        PdfPoint::new(123.4, 456.7),
        PdfPoint::new(410.0, 72.5),
    ];

    for rot in [0, 90, 180, 270] {
        let metrics = PageMetrics::new(595.28, 841.89, rot);
        for scale in [0.5_f32, 1.0, 1.35, 2.25] {
            for &p in &sample_pts {
                let s = pdf_to_screen(p, metrics, scale);
                let back = screen_to_pdf(s, metrics, scale);
                assert!(
                    (back.x - p.x).abs() < 0.01 && (back.y - p.y).abs() < 0.01,
                    "rot={rot} scale={scale} p={p:?} -> s={s:?} -> back={back:?}"
                );
            }
        }
    }
}

#[test]
fn rect_roundtrip_across_rotations() {
    let orig = PdfRect::new(56.0, 300.0, 420.0, 336.0);
    for rot in [0, 90, 180, 270] {
        let metrics = PageMetrics::new(595.28, 841.89, rot);
        let sr = pdf_rect_to_screen(orig, metrics, 1.5);
        assert!(sr.width > 0.0 && sr.height > 0.0);
        let back = screen_rect_to_pdf(sr, metrics, 1.5);
        assert!((back.left - orig.left).abs() < 0.05);
        assert!((back.right - orig.right).abs() < 0.05);
        assert!((back.bottom - orig.bottom).abs() < 0.05);
        assert!((back.top - orig.top).abs() < 0.05);
    }
}

#[test]
fn merge_char_rects_groups_same_line_only() {
    let rects = [
        PdfRect::new(10.0, 100.0, 18.0, 112.0),
        PdfRect::new(19.0, 100.0, 28.0, 112.0),
        PdfRect::new(32.0, 101.0, 44.0, 113.0),
        // Second line below
        PdfRect::new(10.0, 82.0, 20.0, 94.0),
        PdfRect::new(22.0, 82.0, 34.0, 94.0),
    ];
    let merged = merge_char_rects_into_lines(&rects);
    assert_eq!(merged.len(), 2);
    assert!((merged[0].left - 10.0).abs() < 0.01);
    assert!((merged[0].right - 44.0).abs() < 0.01);
    assert!((merged[1].left - 10.0).abs() < 0.01);
    assert!((merged[1].right - 34.0).abs() < 0.01);
}

#[test]
fn hit_test_ink_and_arrow() {
    let ink = Annotation::new(
        0,
        AnnotationKind::Ink {
            paths: vec![vec![
                PdfPoint::new(100.0, 100.0),
                PdfPoint::new(200.0, 100.0),
                PdfPoint::new(200.0, 200.0),
            ]],
        },
        RgbColor::from_hex(0x2563EB),
    );
    assert!(ink.hit_test(PdfPoint::new(150.0, 101.0), 4.0));
    assert!(!ink.hit_test(PdfPoint::new(150.0, 150.0), 4.0));

    let arrow = Annotation::new(
        0,
        AnnotationKind::Shape {
            kind: ShapeKind::Arrow,
            start: PdfPoint::new(50.0, 50.0),
            end: PdfPoint::new(150.0, 150.0),
        },
        RgbColor::from_hex(0xDC2626),
    );
    assert!(arrow.hit_test(PdfPoint::new(100.0, 102.0), 4.0));
    assert!(!arrow.hit_test(PdfPoint::new(50.0, 150.0), 4.0));

    let dist = distance_to_polyline(
        PdfPoint::new(150.0, 103.0),
        &[PdfPoint::new(100.0, 100.0), PdfPoint::new(200.0, 100.0)],
    );
    assert!((dist - 3.0).abs() < 0.01);
}
