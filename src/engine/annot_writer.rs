use std::collections::BTreeMap;

use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};

use crate::engine::annot_reader::is_editable_annot;
use crate::engine::coords::{PdfPoint, PdfRect};
use crate::engine::sample_pdf::encode_winansi;
use crate::engine::{PdfError, PdfResult};
use crate::model::{Annotation, AnnotationKind, ShapeKind};

/// Encodes any Rust UTF-8 string as a PDF UTF-16BE string with BOM (`\xFE\xFF`)
/// using hexadecimal format so umlauts, Greek math symbols, and punctuation never corrupt.
pub fn encode_pdf_utf16be(s: &str) -> Object {
    let mut bytes = Vec::with_capacity(2 + s.len() * 2);
    bytes.push(0xFE);
    bytes.push(0xFF);
    for unit in s.encode_utf16() {
        bytes.push((unit >> 8) as u8);
        bytes.push((unit & 0xFF) as u8);
    }
    Object::String(bytes, StringFormat::Hexadecimal)
}

fn quad_points_object(quads: &[PdfRect]) -> Object {
    let mut arr = Vec::with_capacity(quads.len() * 8);
    for q in quads {
        // ISO 32000-1 order: top-left, top-right, bottom-left, bottom-right.
        arr.push(q.left.into());
        arr.push(q.top.into());
        arr.push(q.right.into());
        arr.push(q.top.into());
        arr.push(q.left.into());
        arr.push(q.bottom.into());
        arr.push(q.right.into());
        arr.push(q.bottom.into());
    }
    Object::Array(arr)
}

fn ink_list_object(paths: &[Vec<PdfPoint>]) -> Object {
    Object::Array(
        paths
            .iter()
            .map(|path| {
                let mut coords = Vec::with_capacity(path.len() * 2);
                for p in path {
                    coords.push(p.x.into());
                    coords.push(p.y.into());
                }
                Object::Array(coords)
            })
            .collect(),
    )
}

fn rect_object(r: PdfRect) -> Object {
    Object::Array(vec![
        r.left.into(),
        r.bottom.into(),
        r.right.into(),
        r.top.into(),
    ])
}

fn make_form_ap(
    doc: &mut Document,
    bbox: PdfRect,
    ops: Vec<Operation>,
    resources: lopdf::Dictionary,
) -> ObjectId {
    let stream_bytes = Content { operations: ops }.encode().unwrap_or_default();
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "FormType" => 1,
        "BBox" => rect_object(bbox),
    };
    if !resources.is_empty() {
        dict.set("Resources", resources);
    }
    doc.add_object(Stream::new(dict, stream_bytes))
}

fn wrap_text_lines(text: &str, max_width_pt: f32, font_size: f32) -> Vec<String> {
    let avg_char_w = (font_size * 0.54).max(3.5);
    let max_chars = ((max_width_pt / avg_char_w).floor() as usize).max(8);
    let mut out = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in raw_line.split_whitespace() {
            if cur.is_empty() {
                cur.push_str(word);
            } else if cur.len() + 1 + word.len() <= max_chars {
                cur.push(' ');
                cur.push_str(word);
            } else {
                out.push(cur);
                cur = word.to_string();
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn build_annotation_object(doc: &mut Document, ann: &Annotation) -> ObjectId {
    let r = ann.color.r;
    let g = ann.color.g;
    let b = ann.color.b;
    let bbox = ann.bounds().expanded(2.0);

    let mut dict = dictionary! {
        "Type" => "Annot",
        "Rect" => rect_object(bbox),
        "C" => vec![r.into(), g.into(), b.into()],
        "CA" => ann.opacity,
        "F" => 4, // Print flag so annotations show when printing
        "NM" => encode_pdf_utf16be(&ann.id),
        "T" => encode_pdf_utf16be(&ann.author),
    };

    if !ann.comment.is_empty() {
        dict.set("Contents", encode_pdf_utf16be(&ann.comment));
    }
    if !ann.quoted_text.is_empty() {
        dict.set("OPE_Quote", encode_pdf_utf16be(&ann.quoted_text));
    }

    match &ann.kind {
        AnnotationKind::Highlight {
            quads,
            freehand_paths,
        } => {
            dict.set("Subtype", "Highlight");
            if !quads.is_empty() {
                dict.set("QuadPoints", quad_points_object(quads));
            }
            if !freehand_paths.is_empty() {
                dict.set("InkList", ink_list_object(freehand_paths));
                dict.set("BS", dictionary! { "W" => ann.stroke_width });
            }

            let mut ops = vec![
                Operation::new("q", vec![]),
                Operation::new("gs", vec!["GS0".into()]),
                Operation::new("rg", vec![r.into(), g.into(), b.into()]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
            ];
            for q in quads {
                let pad_y = 0.8;
                ops.push(Operation::new(
                    "re",
                    vec![
                        q.left.into(),
                        (q.bottom - pad_y).into(),
                        q.width().into(),
                        (q.height() + pad_y * 2.0).into(),
                    ],
                ));
                ops.push(Operation::new("f", vec![]));
            }
            if !freehand_paths.is_empty() {
                ops.push(Operation::new("w", vec![ann.stroke_width.into()]));
                ops.push(Operation::new("J", vec![1.into()])); // Round cap
                ops.push(Operation::new("j", vec![1.into()])); // Round join
                for path in freehand_paths {
                    if path.len() >= 2 {
                        ops.push(Operation::new("m", vec![path[0].x.into(), path[0].y.into()]));
                        for pt in &path[1..] {
                            ops.push(Operation::new("l", vec![pt.x.into(), pt.y.into()]));
                        }
                        ops.push(Operation::new("S", vec![]));
                    } else if let Some(p) = path.first() {
                        ops.push(Operation::new("m", vec![p.x.into(), p.y.into()]));
                        ops.push(Operation::new("l", vec![(p.x + 0.2).into(), p.y.into()]));
                        ops.push(Operation::new("S", vec![]));
                    }
                }
            }
            ops.push(Operation::new("Q", vec![]));

            let gs = dictionary! {
                "Type" => "ExtGState",
                "BM" => "Multiply",
                "ca" => ann.opacity.clamp(0.05, 1.0),
                "CA" => ann.opacity.clamp(0.05, 1.0),
            };
            let resources = dictionary! {
                "ExtGState" => dictionary! { "GS0" => gs },
            };
            let ap_id = make_form_ap(doc, bbox, ops, resources);
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::Underline { quads } => {
            dict.set("Subtype", "Underline");
            dict.set("QuadPoints", quad_points_object(quads));
            let lw = ann.stroke_width.max(1.2);
            let mut ops = vec![
                Operation::new("q", vec![]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
                Operation::new("w", vec![lw.into()]),
                Operation::new("J", vec![1.into()]),
            ];
            for q in quads {
                let y = q.bottom + 0.6;
                ops.push(Operation::new("m", vec![q.left.into(), y.into()]));
                ops.push(Operation::new("l", vec![q.right.into(), y.into()]));
                ops.push(Operation::new("S", vec![]));
            }
            ops.push(Operation::new("Q", vec![]));
            let ap_id = make_form_ap(doc, bbox, ops, lopdf::Dictionary::new());
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::Squiggly { quads } => {
            dict.set("Subtype", "Squiggly");
            dict.set("QuadPoints", quad_points_object(quads));
            let lw = ann.stroke_width.max(1.0);
            let mut ops = vec![
                Operation::new("q", vec![]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
                Operation::new("w", vec![lw.into()]),
                Operation::new("J", vec![1.into()]),
                Operation::new("j", vec![1.into()]),
            ];
            for q in quads {
                let base_y = q.bottom + 1.0;
                let step = 2.6_f32;
                let amp = 1.4_f32;
                let mut x = q.left;
                let mut up = true;
                ops.push(Operation::new("m", vec![x.into(), base_y.into()]));
                while x < q.right {
                    x = (x + step).min(q.right);
                    let yy = if up { base_y + amp } else { base_y - amp };
                    up = !up;
                    ops.push(Operation::new("l", vec![x.into(), yy.into()]));
                }
                ops.push(Operation::new("S", vec![]));
            }
            ops.push(Operation::new("Q", vec![]));
            let ap_id = make_form_ap(doc, bbox, ops, lopdf::Dictionary::new());
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::StrikeOut { quads } => {
            dict.set("Subtype", "StrikeOut");
            dict.set("QuadPoints", quad_points_object(quads));
            let lw = ann.stroke_width.max(1.2);
            let mut ops = vec![
                Operation::new("q", vec![]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
                Operation::new("w", vec![lw.into()]),
                Operation::new("J", vec![1.into()]),
            ];
            for q in quads {
                let y = q.bottom + q.height() * 0.46;
                ops.push(Operation::new("m", vec![q.left.into(), y.into()]));
                ops.push(Operation::new("l", vec![q.right.into(), y.into()]));
                ops.push(Operation::new("S", vec![]));
            }
            ops.push(Operation::new("Q", vec![]));
            let ap_id = make_form_ap(doc, bbox, ops, lopdf::Dictionary::new());
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::StickyNote { pos } => {
            dict.set("Subtype", "Text");
            dict.set("Name", "Comment");
            dict.set("Open", false);
            let nr = PdfRect::new(pos.x, pos.y - 22.0, pos.x + 22.0, pos.y);
            dict.set("Rect", rect_object(nr));

            // Draw a crisp rounded-look sticky note pin with 3 mini text lines.
            let x = nr.left + 1.5;
            let y = nr.bottom + 1.5;
            let s = 19.0_f32;
            let dr = (r * 0.65).clamp(0.0, 1.0);
            let dg = (g * 0.65).clamp(0.0, 1.0);
            let db = (b * 0.65).clamp(0.0, 1.0);
            let ops = vec![
                Operation::new("q", vec![]),
                Operation::new("rg", vec![r.into(), g.into(), b.into()]),
                Operation::new("RG", vec![dr.into(), dg.into(), db.into()]),
                Operation::new("w", vec![1.1.into()]),
                Operation::new("re", vec![x.into(), y.into(), s.into(), s.into()]),
                Operation::new("B", vec![]),
                // Little note lines inside the icon
                Operation::new("RG", vec![0.18.into(), 0.20.into(), 0.24.into()]),
                Operation::new("w", vec![1.2.into()]),
                Operation::new("m", vec![(x + 4.0).into(), (y + 13.0).into()]),
                Operation::new("l", vec![(x + 15.0).into(), (y + 13.0).into()]),
                Operation::new("m", vec![(x + 4.0).into(), (y + 9.0).into()]),
                Operation::new("l", vec![(x + 15.0).into(), (y + 9.0).into()]),
                Operation::new("m", vec![(x + 4.0).into(), (y + 5.0).into()]),
                Operation::new("l", vec![(x + 11.0).into(), (y + 5.0).into()]),
                Operation::new("S", vec![]),
                Operation::new("Q", vec![]),
            ];
            let ap_id = make_form_ap(doc, nr, ops, lopdf::Dictionary::new());
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::Ink { paths } => {
            dict.set("Subtype", "Ink");
            dict.set("InkList", ink_list_object(paths));
            dict.set("BS", dictionary! { "W" => ann.stroke_width });

            let mut ops = vec![
                Operation::new("q", vec![]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
                Operation::new("w", vec![ann.stroke_width.into()]),
                Operation::new("J", vec![1.into()]),
                Operation::new("j", vec![1.into()]),
            ];
            for path in paths {
                if path.len() >= 2 {
                    ops.push(Operation::new("m", vec![path[0].x.into(), path[0].y.into()]));
                    for pt in &path[1..] {
                        ops.push(Operation::new("l", vec![pt.x.into(), pt.y.into()]));
                    }
                    ops.push(Operation::new("S", vec![]));
                } else if let Some(p) = path.first() {
                    ops.push(Operation::new("m", vec![p.x.into(), p.y.into()]));
                    ops.push(Operation::new("l", vec![(p.x + 0.2).into(), p.y.into()]));
                    ops.push(Operation::new("S", vec![]));
                }
            }
            ops.push(Operation::new("Q", vec![]));
            let ap_id = make_form_ap(doc, bbox, ops, lopdf::Dictionary::new());
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::FreeText {
            rect,
            text,
            font_size,
        } => {
            dict.set("Subtype", "FreeText");
            dict.set("Contents", encode_pdf_utf16be(text));
            dict.set("OPE_FontSize", *font_size);
            dict.set(
                "DA",
                Object::String(
                    format!("{r:.3} {g:.3} {b:.3} rg /Helv {font_size:.1} Tf").into_bytes(),
                    StringFormat::Literal,
                ),
            );
            let font_id = doc.add_object(dictionary! {
                "Type" => "Font",
                "Subtype" => "Type1",
                "BaseFont" => "Helvetica",
                "Encoding" => "WinAnsiEncoding",
            });
            let lines = wrap_text_lines(text, (rect.width() - 8.0).max(24.0), *font_size);
            let line_h = font_size * 1.3;
            let mut ops = vec![
                Operation::new("q", vec![]),
                // Soft warm translucent card background for readability over slides
                Operation::new("rg", vec![1.0.into(), 0.99.into(), 0.94.into()]),
                Operation::new(
                    "re",
                    vec![
                        rect.left.into(),
                        rect.bottom.into(),
                        rect.width().into(),
                        rect.height().into(),
                    ],
                ),
                Operation::new("f", vec![]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
                Operation::new("w", vec![0.8.into()]),
                Operation::new(
                    "re",
                    vec![
                        rect.left.into(),
                        rect.bottom.into(),
                        rect.width().into(),
                        rect.height().into(),
                    ],
                ),
                Operation::new("S", vec![]),
                Operation::new("rg", vec![r.into(), g.into(), b.into()]),
            ];
            for (i, line) in lines.iter().enumerate() {
                let y = rect.top - 4.0 - *font_size - (i as f32) * line_h;
                if y < rect.bottom {
                    break;
                }
                ops.push(Operation::new("BT", vec![]));
                ops.push(Operation::new("Tf", vec!["F1".into(), (*font_size).into()]));
                ops.push(Operation::new("Td", vec![(rect.left + 4.0).into(), y.into()]));
                ops.push(Operation::new(
                    "Tj",
                    vec![Object::String(encode_winansi(line), StringFormat::Literal)],
                ));
                ops.push(Operation::new("ET", vec![]));
            }
            ops.push(Operation::new("Q", vec![]));
            let resources = dictionary! {
                "Font" => dictionary! { "F1" => font_id },
            };
            let ap_id = make_form_ap(doc, *rect, ops, resources);
            dict.set("AP", dictionary! { "N" => ap_id });
        }
        AnnotationKind::Shape { kind, start, end } => {
            dict.set("BS", dictionary! { "W" => ann.stroke_width });
            let lw = ann.stroke_width.max(1.2);
            let mut ops = vec![
                Operation::new("q", vec![]),
                Operation::new("RG", vec![r.into(), g.into(), b.into()]),
                Operation::new("w", vec![lw.into()]),
                Operation::new("J", vec![1.into()]),
                Operation::new("j", vec![1.into()]),
            ];
            match kind {
                ShapeKind::Rect => {
                    let sr = PdfRect::from_points(*start, *end);
                    dict.set("Subtype", "Square");
                    dict.set("Rect", rect_object(sr.expanded(lw)));
                    ops.push(Operation::new(
                        "re",
                        vec![sr.left.into(), sr.bottom.into(), sr.width().into(), sr.height().into()],
                    ));
                    ops.push(Operation::new("S", vec![]));
                }
                ShapeKind::Line | ShapeKind::Arrow => {
                    dict.set("Subtype", "Line");
                    dict.set(
                        "L",
                        vec![start.x.into(), start.y.into(), end.x.into(), end.y.into()],
                    );
                    ops.push(Operation::new("m", vec![start.x.into(), start.y.into()]));
                    ops.push(Operation::new("l", vec![end.x.into(), end.y.into()]));
                    ops.push(Operation::new("S", vec![]));

                    if *kind == ShapeKind::Arrow {
                        dict.set("LE", vec!["None".into(), "OpenArrow".into()]);
                        let dx = end.x - start.x;
                        let dy = end.y - start.y;
                        let len = (dx * dx + dy * dy).sqrt();
                        if len > 1.0 {
                            let ux = dx / len;
                            let uy = dy / len;
                            let head_len = (lw * 4.5).clamp(8.0, 18.0);
                            let head_w = head_len * 0.55;
                            let lx = end.x - ux * head_len - uy * head_w;
                            let ly = end.y - uy * head_len + ux * head_w;
                            let rx = end.x - ux * head_len + uy * head_w;
                            let ry = end.y - uy * head_len - ux * head_w;
                            ops.push(Operation::new("m", vec![lx.into(), ly.into()]));
                            ops.push(Operation::new("l", vec![end.x.into(), end.y.into()]));
                            ops.push(Operation::new("l", vec![rx.into(), ry.into()]));
                            ops.push(Operation::new("S", vec![]));
                        }
                    }
                }
            }
            ops.push(Operation::new("Q", vec![]));
            let ap_id = make_form_ap(doc, bbox.expanded(lw + 8.0), ops, lopdf::Dictionary::new());
            dict.set("AP", dictionary! { "N" => ap_id });
        }
    }

    doc.add_object(dict)
}

/// Replaces all editable annotations in `pdf_bytes` with `annotations`, writing spec-compliant
/// ISO 32000-1 `/Annots` entries and `/AP << /N ... >>` Form XObject Appearance Streams.
pub fn write_annotations(pdf_bytes: &[u8], annotations: &[Annotation]) -> PdfResult<Vec<u8>> {
    let mut doc = Document::load_mem(pdf_bytes)
        .map_err(|e| PdfError::Structure(format!("Failed to parse PDF for annotation write: {e}")))?;

    let pages: Vec<(usize, ObjectId)> = doc
        .get_pages()
        .into_values()
        .enumerate()
        .collect();

    let mut by_page: BTreeMap<usize, Vec<&Annotation>> = BTreeMap::new();
    for ann in annotations {
        by_page.entry(ann.page_index).or_default().push(ann);
    }

    for (page_idx, page_id) in pages {
        // Keep any non-editable annotations (form widgets, hyperlinks, stamps, etc.) intact.
        let mut kept_annots: Vec<Object> = Vec::new();
        let existing_entry = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Annots").ok())
            .cloned();

        let existing_arr_id = match existing_entry {
            Some(Object::Array(items)) => {
                for item in items {
                    let editable = match &item {
                        Object::Dictionary(d) => is_editable_annot(d),
                        Object::Reference(id) => doc.get_dictionary(*id).is_ok_and(is_editable_annot),
                        _ => false,
                    };
                    if !editable {
                        kept_annots.push(item);
                    }
                }
                None
            }
            Some(Object::Reference(id)) => {
                if let Ok(Object::Array(items)) = doc.get_object(id).cloned() {
                    for item in items {
                        let editable = match &item {
                            Object::Dictionary(d) => is_editable_annot(d),
                            Object::Reference(rid) => {
                                doc.get_dictionary(*rid).is_ok_and(is_editable_annot)
                            }
                            _ => false,
                        };
                        if !editable {
                            kept_annots.push(item);
                        }
                    }
                }
                Some(id)
            }
            _ => None,
        };

        if let Some(page_anns) = by_page.get(&page_idx) {
            for ann in page_anns {
                let id = build_annotation_object(&mut doc, ann);
                kept_annots.push(Object::Reference(id));
            }
        }

        if let Some(arr_id) = existing_arr_id {
            doc.objects.insert(arr_id, Object::Array(kept_annots));
        } else if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
            if kept_annots.is_empty() {
                page_dict.remove(b"Annots");
            } else {
                page_dict.set("Annots", Object::Array(kept_annots));
            }
        }
    }

    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| PdfError::Structure(format!("Failed to serialize annotated PDF: {e}")))?;
    Ok(out)
}
