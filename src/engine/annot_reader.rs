use lopdf::{Dictionary, Document, Object};

use crate::engine::coords::{PdfPoint, PdfRect};
use crate::model::{Annotation, AnnotationKind, RgbColor, ShapeKind};

/// Annotation subtypes owned and rendered interactively by OpenPDFEditor's Canvas overlay.
pub const EDITABLE_SUBTYPES: &[&str] = &[
    "Highlight",
    "Underline",
    "Squiggly",
    "StrikeOut",
    "Text",
    "Ink",
    "FreeText",
    "Square",
    "Line",
];

fn as_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(v) => Some(*v as f32),
        Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}

fn read_rect(dict: &Dictionary) -> Option<PdfRect> {
    let arr = dict.get(b"Rect").ok()?.as_array().ok()?;
    if arr.len() < 4 {
        return None;
    }
    Some(PdfRect::new(
        as_f32(&arr[0])?,
        as_f32(&arr[1])?,
        as_f32(&arr[2])?,
        as_f32(&arr[3])?,
    ))
}

fn read_quads(dict: &Dictionary) -> Vec<PdfRect> {
    let Ok(Object::Array(arr)) = dict.get(b"QuadPoints") else {
        return Vec::new();
    };
    let mut quads = Vec::new();
    for chunk in arr.as_chunks::<8>().0 {
        let xs: Vec<f32> = [0, 2, 4, 6].into_iter().filter_map(|i| as_f32(&chunk[i])).collect();
        let ys: Vec<f32> = [1, 3, 5, 7].into_iter().filter_map(|i| as_f32(&chunk[i])).collect();
        if xs.len() == 4 && ys.len() == 4 {
            let min_x = xs.iter().copied().fold(f32::INFINITY, f32::min);
            let max_x = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let min_y = ys.iter().copied().fold(f32::INFINITY, f32::min);
            let max_y = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            quads.push(PdfRect::new(min_x, min_y, max_x, max_y));
        }
    }
    quads
}

fn read_ink_list(dict: &Dictionary) -> Vec<Vec<PdfPoint>> {
    let Ok(Object::Array(paths)) = dict.get(b"InkList") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p_obj in paths {
        if let Object::Array(coords) = p_obj {
            let mut pts = Vec::new();
            for pair in coords.as_chunks::<2>().0 {
                if let (Some(x), Some(y)) = (as_f32(&pair[0]), as_f32(&pair[1])) {
                    pts.push(PdfPoint::new(x, y));
                }
            }
            if !pts.is_empty() {
                out.push(pts);
            }
        }
    }
    out
}

fn read_color(dict: &Dictionary, fallback: RgbColor) -> RgbColor {
    let Ok(Object::Array(arr)) = dict.get(b"C") else {
        return fallback;
    };
    match arr.len() {
        3 => RgbColor {
            r: as_f32(&arr[0]).unwrap_or(fallback.r).clamp(0.0, 1.0),
            g: as_f32(&arr[1]).unwrap_or(fallback.g).clamp(0.0, 1.0),
            b: as_f32(&arr[2]).unwrap_or(fallback.b).clamp(0.0, 1.0),
        },
        1 => {
            let g = as_f32(&arr[0]).unwrap_or(0.0).clamp(0.0, 1.0);
            RgbColor { r: g, g, b: g }
        }
        _ => fallback,
    }
}

fn read_text_string(dict: &Dictionary, key: &[u8]) -> String {
    let Ok(obj) = dict.get(key) else {
        return String::new();
    };
    lopdf::decode_text_string(obj).unwrap_or_default()
}

fn read_border_width(doc: &Document, dict: &Dictionary, fallback: f32) -> f32 {
    if let Ok(bs_obj) = dict.get(b"BS") {
        let bs = match bs_obj {
            Object::Dictionary(d) => Some(d),
            Object::Reference(id) => doc.get_dictionary(*id).ok(),
            _ => None,
        };
        if let Some(d) = bs {
            if let Ok(w) = d.get(b"W") {
                if let Some(v) = as_f32(w) {
                    return v.max(0.5);
                }
            }
        }
    }
    fallback
}

/// Checks if a PDF annotation dictionary subtype is one we import & manage interactively.
pub fn is_editable_annot(dict: &Dictionary) -> bool {
    dict.get(b"Subtype")
        .ok()
        .and_then(|o| o.as_name().ok())
        .and_then(|n| std::str::from_utf8(n).ok())
        .is_some_and(|s| EDITABLE_SUBTYPES.contains(&s))
}

/// Parses all supported ISO 32000-1 annotations from raw PDF bytes using `lopdf`.
pub fn read_annotations(pdf_bytes: &[u8]) -> Vec<Annotation> {
    let Ok(doc) = Document::load_mem(pdf_bytes) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    let pages = doc.get_pages(); // BTreeMap<page_num (1-based), ObjectId>

    for (page_idx, (_page_num, page_id)) in pages.into_iter().enumerate() {
        let Ok(annots) = doc.get_page_annotations(page_id) else {
            continue;
        };
        for dict in annots {
            let Some(subtype) = dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name().ok())
                .and_then(|n| std::str::from_utf8(n).ok())
            else {
                continue;
            };
            if !EDITABLE_SUBTYPES.contains(&subtype) {
                continue;
            }
            let Some(rect) = read_rect(dict) else {
                continue;
            };
            let color = read_color(dict, RgbColor::from_hex(0xFDE047));
            let opacity = dict
                .get(b"CA")
                .ok()
                .and_then(as_f32)
                .unwrap_or(if subtype == "Highlight" { 0.38 } else { 1.0 })
                .clamp(0.05, 1.0);
            let comment = read_text_string(dict, b"Contents");
            let author = {
                let t = read_text_string(dict, b"T");
                if t.is_empty() {
                    String::from("Student")
                } else {
                    t
                }
            };
            let nm = read_text_string(dict, b"NM");
            let quoted_text = read_text_string(dict, b"OPE_Quote");
            let stroke_width = read_border_width(&doc, dict, 2.0);

            let kind = match subtype {
                "Highlight" => {
                    let mut quads = read_quads(dict);
                    let freehand_paths = read_ink_list(dict);
                    if quads.is_empty() && freehand_paths.is_empty() {
                        quads.push(rect);
                    }
                    AnnotationKind::Highlight {
                        quads,
                        freehand_paths,
                    }
                }
                "Underline" => {
                    let mut quads = read_quads(dict);
                    if quads.is_empty() {
                        quads.push(rect);
                    }
                    AnnotationKind::Underline { quads }
                }
                "Squiggly" => {
                    let mut quads = read_quads(dict);
                    if quads.is_empty() {
                        quads.push(rect);
                    }
                    AnnotationKind::Squiggly { quads }
                }
                "StrikeOut" => {
                    let mut quads = read_quads(dict);
                    if quads.is_empty() {
                        quads.push(rect);
                    }
                    AnnotationKind::StrikeOut { quads }
                }
                "Text" => AnnotationKind::StickyNote {
                    pos: PdfPoint::new(rect.left, rect.top),
                },
                "Ink" => {
                    let paths = read_ink_list(dict);
                    if paths.is_empty() {
                        continue;
                    }
                    AnnotationKind::Ink { paths }
                }
                "FreeText" => {
                    let font_size = dict
                        .get(b"OPE_FontSize")
                        .ok()
                        .and_then(as_f32)
                        .unwrap_or(13.0)
                        .clamp(7.0, 48.0);
                    AnnotationKind::FreeText {
                        rect,
                        text: comment.clone(),
                        font_size,
                    }
                }
                "Square" => AnnotationKind::Shape {
                    kind: ShapeKind::Rect,
                    start: PdfPoint::new(rect.left, rect.top),
                    end: PdfPoint::new(rect.right, rect.bottom),
                },
                "Line" => {
                    let (start, end) = match dict.get(b"L").ok().and_then(|o| o.as_array().ok()) {
                        Some(l) if l.len() >= 4 => (
                            PdfPoint::new(
                                as_f32(&l[0]).unwrap_or(rect.left),
                                as_f32(&l[1]).unwrap_or(rect.bottom),
                            ),
                            PdfPoint::new(
                                as_f32(&l[2]).unwrap_or(rect.right),
                                as_f32(&l[3]).unwrap_or(rect.top),
                            ),
                        ),
                        _ => (
                            PdfPoint::new(rect.left, rect.bottom),
                            PdfPoint::new(rect.right, rect.top),
                        ),
                    };
                    let has_arrow = dict
                        .get(b"LE")
                        .ok()
                        .and_then(|o| o.as_array().ok())
                        .is_some_and(|arr| {
                            arr.get(1)
                                .and_then(|o| o.as_name().ok())
                                .is_some_and(|n| n == b"OpenArrow" || n == b"ClosedArrow")
                        });
                    AnnotationKind::Shape {
                        kind: if has_arrow {
                            ShapeKind::Arrow
                        } else {
                            ShapeKind::Line
                        },
                        start,
                        end,
                    }
                }
                _ => continue,
            };

            let mut ann = Annotation::new(page_idx, kind, color);
            if !nm.is_empty() {
                ann.id = nm;
            }
            ann.opacity = opacity;
            ann.stroke_width = if subtype == "Highlight" {
                read_border_width(&doc, dict, 12.0)
            } else {
                stroke_width
            };
            ann.comment = comment;
            ann.quoted_text = quoted_text;
            ann.author = author;
            results.push(ann);
        }
    }

    results
}

/// Returns a display-only copy of `pdf_bytes` with editable annotations removed from each page's
/// `/Annots` array so our interactive Canvas overlay renders them cleanly with zero double-drawing.
/// Non-editable annotations (links, form widgets, stamps) are left intact for PDFium to render.
pub fn strip_editable_annotations(pdf_bytes: &[u8]) -> Vec<u8> {
    let Ok(mut doc) = Document::load_mem(pdf_bytes) else {
        return pdf_bytes.to_vec();
    };
    let page_ids: Vec<_> = doc.get_pages().into_values().collect();
    let mut modified = false;

    for page_id in page_ids {
        let annots_entry = match doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Annots").ok())
            .cloned()
        {
            Some(entry) => entry,
            None => continue,
        };

        let (arr_obj_id, items) = match annots_entry {
            Object::Array(items) => (None, items),
            Object::Reference(id) => match doc.get_object(id).ok().cloned() {
                Some(Object::Array(items)) => (Some(id), items),
                _ => continue,
            },
            _ => continue,
        };

        let mut kept = Vec::with_capacity(items.len());
        let mut page_changed = false;
        for item in items {
            let is_editable = match &item {
                Object::Dictionary(d) => is_editable_annot(d),
                Object::Reference(id) => doc.get_dictionary(*id).is_ok_and(is_editable_annot),
                _ => false,
            };
            if is_editable {
                page_changed = true;
            } else {
                kept.push(item);
            }
        }

        if page_changed {
            modified = true;
            if let Some(id) = arr_obj_id {
                doc.objects.insert(id, Object::Array(kept));
            } else if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
                page_dict.set("Annots", Object::Array(kept));
            }
        }
    }

    if !modified {
        return pdf_bytes.to_vec();
    }

    let mut out = Vec::new();
    if doc.save_to(&mut out).is_ok() {
        out
    } else {
        pdf_bytes.to_vec()
    }
}
