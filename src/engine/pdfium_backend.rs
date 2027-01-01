use std::path::{Path, PathBuf};

use pdfium_render::prelude::*;

use crate::engine::coords::{normalize_rotation, PdfRect};
use crate::engine::sample_pdf::create_blank_page_pdf;
use crate::engine::{PageTextMap, PdfError, PdfResult, RenderedPage, TextChar};
use crate::model::{
    BlankPageStyle, MergedSource, OutlineItem, PageEntry, PageSource, SearchHit,
};

pub fn platform_lib_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    }
}

#[cfg(feature = "embed-pdfium")]
const EMBEDDED_PDFIUM_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pdfium.bin.gz"));

/// Extracts the gzip-embedded PDFium shared library once into the user cache directory
/// (falling back to the OS temp dir) and returns its path.
#[cfg(feature = "embed-pdfium")]
pub fn extract_embedded_pdfium(lib_name: &str) -> Option<PathBuf> {
    use std::io::Read;

    let expected_len: u64 = env!("OPE_PDFIUM_RAW_LEN").parse().ok()?;
    let cache_dir = directories::ProjectDirs::from("org", "openpdfeditor", "OpenPDFEditor")
        .map(|d| d.cache_dir().join("pdfium-8179"))
        .unwrap_or_else(|| std::env::temp_dir().join("openpdfeditor-pdfium-8179"));
    let dest = cache_dir.join(lib_name);

    if let Ok(meta) = std::fs::metadata(&dest) {
        if meta.len() == expected_len {
            return Some(dest);
        }
    }

    std::fs::create_dir_all(&cache_dir).ok()?;
    let tmp = cache_dir.join(format!(".{lib_name}.{}.tmp", std::process::id()));

    let mut decoder = flate2::read::GzDecoder::new(EMBEDDED_PDFIUM_GZ);
    let mut raw = Vec::with_capacity(expected_len as usize);
    if decoder.read_to_end(&mut raw).is_err() {
        return None;
    }

    if std::fs::write(&tmp, &raw).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }

    if std::fs::rename(&tmp, &dest).is_err() {
        let _ = std::fs::remove_file(&tmp);
        if let Ok(meta) = std::fs::metadata(&dest) {
            if meta.len() == expected_len {
                return Some(dest);
            }
        }
        return None;
    }

    Some(dest)
}

fn try_bind_path(path: &Path) -> Option<Pdfium> {
    if !path.exists() {
        return None;
    }
    let bindings = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(
        path.parent().unwrap_or_else(|| Path::new(".")),
    ));
    if let Ok(b) = bindings {
        return Some(Pdfium::new(b));
    }
    if let Ok(b) = Pdfium::bind_to_library(path) {
        return Some(Pdfium::new(b));
    }
    None
}

/// Attempts to locate and bind the PDFium shared library across env var, executable dir,
/// workspace `target/pdfium/`, embedded payload (when `embed-pdfium` is enabled), and OS library paths.
pub fn init_pdfium() -> PdfResult<Pdfium> {
    let lib_name = platform_lib_name();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(custom) = std::env::var("PDFIUM_LIB_PATH") {
        let p = PathBuf::from(custom);
        if p.is_file() {
            candidates.push(p);
        } else {
            candidates.push(p.join(lib_name));
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(lib_name));
            candidates.push(dir.join("pdfium").join(lib_name));
            // When running tests inside target/debug/deps or target/debug
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("pdfium").join(lib_name));
                if let Some(grand) = parent.parent() {
                    candidates.push(grand.join("pdfium").join(lib_name));
                }
            }
        }
    }

    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/pdfium").join(lib_name));
    candidates.push(PathBuf::from("target/pdfium").join(lib_name));

    for path in candidates {
        if let Some(pdfium) = try_bind_path(&path) {
            return Ok(pdfium);
        }
    }

    #[cfg(feature = "embed-pdfium")]
    if let Some(extracted) = extract_embedded_pdfium(lib_name) {
        if let Some(pdfium) = try_bind_path(&extracted) {
            return Ok(pdfium);
        }
    }

    if let Ok(b) = Pdfium::bind_to_system_library() {
        return Ok(Pdfium::new(b));
    }

    Err(PdfError::PdfiumMissing)
}

fn to_pdfium_rotation(deg: i32) -> PdfPageRenderRotation {
    match normalize_rotation(deg) {
        90 => PdfPageRenderRotation::Degrees90,
        180 => PdfPageRenderRotation::Degrees180,
        270 => PdfPageRenderRotation::Degrees270,
        _ => PdfPageRenderRotation::None,
    }
}

fn from_pdfium_rotation(rot: PdfPageRenderRotation) -> i32 {
    match rot {
        PdfPageRenderRotation::Degrees90 => 90,
        PdfPageRenderRotation::Degrees180 => 180,
        PdfPageRenderRotation::Degrees270 => 270,
        PdfPageRenderRotation::None => 0,
    }
}

/// Applies a gentle luminance-preserving dark-paper filter for comfortable late-night studying:
/// white paper becomes soft warm charcoal (`#1E1F22`), dark ink becomes soft ivory (`#E8E6DF`),
/// while colorful diagrams and slides retain their natural hues.
pub fn apply_night_study_filter(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) * 0.5;
        let d = max - min;

        // Compute HSL hue & saturation, invert lightness smoothly into [0.11, 0.91]
        let new_l = 0.91 - l * 0.80;
        let s = if d < 1e-4 {
            0.0
        } else {
            (d / (1.0 - (2.0 * l - 1.0).abs())).clamp(0.0, 1.0)
        };

        let (nr, ng, nb) = if s < 1e-3 {
            // Subtle warm tint on grayscale paper & text to avoid harsh blue glare
            (new_l * 1.01, new_l, new_l * 0.97)
        } else {
            let h = if (max - r).abs() < 1e-5 {
                ((g - b) / d).rem_euclid(6.0)
            } else if (max - g).abs() < 1e-5 {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
            let c = (1.0 - (2.0 * new_l - 1.0).abs()) * s * 0.9;
            let x = c * (1.0 - ((h.rem_euclid(2.0)) - 1.0).abs());
            let m = new_l - c * 0.5;
            let (r1, g1, b1) = match h as i32 {
                0 => (c, x, 0.0),
                1 => (x, c, 0.0),
                2 => (0.0, c, x),
                3 => (0.0, x, c),
                4 => (x, 0.0, c),
                _ => (c, 0.0, x),
            };
            (r1 + m, g1 + m, b1 + m)
        };

        px[0] = (nr.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (ng.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (nb.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// Reads page metadata (unrotated width/height + intrinsic rotation) from a loaded PDFium document.
pub fn read_page_entries(doc: &PdfDocument<'_>, start_id: u64, doc_id: Option<usize>) -> Vec<PageEntry> {
    let mut entries = Vec::with_capacity(doc.pages().len() as usize);
    for (i, page) in doc.pages().iter().enumerate() {
        let base_rot = page.rotation().map(from_pdfium_rotation).unwrap_or(0);
        // Use unrotated PDF media box dimensions when available so our rotation math stays exact.
        let (w, h) = page
            .boundaries()
            .crop()
            .or_else(|_| page.boundaries().media())
            .map(|b| (b.bounds.width().value.abs(), b.bounds.height().value.abs()))
            .unwrap_or_else(|_| (page.width().value.abs(), page.height().value.abs()));

        let source = match doc_id {
            Some(id) => PageSource::Merged {
                doc_id: id,
                page_index: i,
            },
            None => PageSource::Original(i),
        };
        entries.push(PageEntry {
            id: start_id + i as u64,
            source,
            width_pt: w.max(1.0),
            height_pt: h.max(1.0),
            rotation_delta_deg: 0,
            base_rotation_deg: base_rot,
        });
    }
    entries
}

/// Renders a single page at `scale` (pixels per PDF point) with an optional clockwise rotation delta.
pub fn render_pdf_page(
    doc: &PdfDocument<'_>,
    page_index: usize,
    scale: f32,
    rotation_delta_deg: i32,
    night_mode: bool,
) -> PdfResult<RenderedPage> {
    let page = doc
        .pages()
        .get(page_index as i32)
        .map_err(|e| PdfError::Pdfium(format!("Page {page_index}: {e}")))?;

    let base_rot = page.rotation().map(from_pdfium_rotation).unwrap_or(0);
    let total_rot = normalize_rotation(base_rot + rotation_delta_deg);

    let (unrot_w, unrot_h) = page
        .boundaries()
        .crop()
        .or_else(|_| page.boundaries().media())
        .map(|b| (b.bounds.width().value.abs(), b.bounds.height().value.abs()))
        .unwrap_or_else(|_| (page.width().value.abs(), page.height().value.abs()));

    let (disp_w, disp_h) = match total_rot {
        90 | 270 => (unrot_h, unrot_w),
        _ => (unrot_w, unrot_h),
    };

    let target_w = ((disp_w * scale).round() as i32).clamp(16, 4096);
    let target_h = ((disp_h * scale).round() as i32).clamp(16, 4096);

    // Note: PdfPageRenderConfig::rotate applies relative rotation on top of intrinsic page rotation.
    let rel_rot = to_pdfium_rotation(rotation_delta_deg);
    let config = PdfRenderConfig::new()
        .set_fixed_size(target_w, target_h)
        .rotate(rel_rot, false)
        .set_clear_color(PdfColor::WHITE)
        .clear_before_rendering(true)
        .render_form_data(true)
        .render_annotations(true);

    let bitmap = page
        .render_with_config(&config)
        .map_err(|e| PdfError::Pdfium(format!("Render failed on page {page_index}: {e}")))?;

    let width = bitmap.width() as u32;
    let height = bitmap.height() as u32;
    let mut rgba = bitmap.as_rgba_bytes();

    if night_mode {
        apply_night_study_filter(&mut rgba);
    }

    Ok(RenderedPage {
        width,
        height,
        rgba,
    })
}

/// Extracts character-level bounding boxes in unrotated PDF user space for text selection/markup.
pub fn extract_page_text_map(doc: &PdfDocument<'_>, page_index: usize) -> PdfResult<PageTextMap> {
    let page = doc
        .pages()
        .get(page_index as i32)
        .map_err(|e| PdfError::Pdfium(format!("Page {page_index}: {e}")))?;
    let text = page
        .text()
        .map_err(|e| PdfError::Pdfium(format!("Text extraction failed on page {page_index}: {e}")))?;

    let mut chars = Vec::new();
    for ch in text.chars().iter() {
        let Some(c) = ch.unicode_char() else {
            continue;
        };
        let rect = ch
            .tight_bounds()
            .or_else(|_| ch.loose_bounds())
            .map(|b| PdfRect::new(b.left().value, b.bottom().value, b.right().value, b.top().value))
            .unwrap_or(PdfRect::new(0.0, 0.0, 0.0, 0.0));
        chars.push(TextChar { ch: c, rect });
    }
    Ok(PageTextMap { chars })
}

/// Extracts the full document outline (bookmarks / table of contents).
pub fn extract_outline(doc: &PdfDocument<'_>) -> Vec<OutlineItem> {
    fn walk(bookmark: PdfBookmark<'_>, level: usize, out: &mut Vec<OutlineItem>) {
        let mut current = Some(bookmark);
        while let Some(bm) = current {
            let title = bm.title().unwrap_or_default().trim().to_string();
            let page_index = bm
                .destination()
                .and_then(|d| d.page_index().ok())
                .map(|i| i as usize);
            if !title.is_empty() {
                out.push(OutlineItem {
                    title,
                    page_index,
                    level,
                });
            }
            if let Some(child) = bm.first_child() {
                walk(child, level + 1, out);
            }
            current = bm.next_sibling();
        }
    }

    let mut items = Vec::new();
    if let Some(root) = doc.bookmarks().root() {
        walk(root, 0, &mut items);
    }
    items
}

/// Searches a single page using PDFium's text search engine, returning matching quads & snippets.
pub fn search_page(
    doc: &PdfDocument<'_>,
    page_index: usize,
    query: &str,
) -> PdfResult<Vec<SearchHit>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let page = doc
        .pages()
        .get(page_index as i32)
        .map_err(|e| PdfError::Pdfium(format!("Page {page_index}: {e}")))?;
    let text = page
        .text()
        .map_err(|e| PdfError::Pdfium(format!("Text load failed on page {page_index}: {e}")))?;

    let opts = PdfSearchOptions::new().match_case(false).match_whole_word(false);
    let Ok(search) = text.search(trimmed, &opts) else {
        return Ok(Vec::new());
    };

    let mut hits = Vec::new();
    for segs in search.iter(PdfSearchDirection::SearchForward) {
        let mut quads = Vec::new();
        let mut snippet = String::new();
        for seg in segs.iter() {
            let b = seg.bounds();
            quads.push(PdfRect::new(
                b.left().value,
                b.bottom().value,
                b.right().value,
                b.top().value,
            ));
            snippet.push_str(&seg.text());
        }
        if !quads.is_empty() {
            hits.push(SearchHit {
                page_index,
                snippet: snippet.replace(['\r', '\n'], " ").trim().to_string(),
                quads,
            });
        }
    }
    Ok(hits)
}

/// Assembles a new PDF byte buffer reflecting reordered, rotated, deleted, blank/lined/grid,
/// and merged pages using PDFium.
pub fn assemble_document_pages(
    pdfium: &Pdfium,
    original_bytes: &[u8],
    merged_sources: &[MergedSource],
    pages: &[PageEntry],
) -> PdfResult<Vec<u8>> {
    if pages.is_empty() {
        return Err(PdfError::EmptyDocument);
    }

    let orig_doc = pdfium
        .load_pdf_from_byte_vec(original_bytes.to_vec(), None)
        .map_err(|e| PdfError::Pdfium(format!("Failed to load source PDF: {e}")))?;

    let mut loaded_merged = Vec::with_capacity(merged_sources.len());
    for src in merged_sources {
        let d = pdfium
            .load_pdf_from_byte_vec(src.bytes.as_ref().clone(), None)
            .map_err(|e| PdfError::Pdfium(format!("Failed to load merged PDF: {e}")))?;
        loaded_merged.push((src.id, d));
    }

    let mut out_doc = pdfium
        .create_new_pdf()
        .map_err(|e| PdfError::Pdfium(format!("Failed to create output PDF: {e}")))?;

    for (dst_idx, entry) in pages.iter().enumerate() {
        match entry.source {
            PageSource::Original(src_idx) => {
                out_doc
                    .pages_mut()
                    .copy_page_from_document(&orig_doc, src_idx as i32, dst_idx as i32)
                    .map_err(|e| PdfError::Pdfium(format!("Copy page {src_idx}: {e}")))?;
            }
            PageSource::Merged { doc_id, page_index } => {
                let (_, mdoc) = loaded_merged
                    .iter()
                    .find(|(id, _)| *id == doc_id)
                    .ok_or_else(|| PdfError::Structure(format!("Missing merged source {doc_id}")))?;
                out_doc
                    .pages_mut()
                    .copy_page_from_document(mdoc, page_index as i32, dst_idx as i32)
                    .map_err(|e| PdfError::Pdfium(format!("Copy merged page {page_index}: {e}")))?;
            }
            PageSource::Blank {
                style,
                width_pt,
                height_pt,
            } => {
                let blank_bytes = create_blank_page_pdf(width_pt, height_pt, style);
                let bdoc = pdfium
                    .load_pdf_from_byte_vec(blank_bytes, None)
                    .map_err(|e| PdfError::Pdfium(format!("Load blank template: {e}")))?;
                out_doc
                    .pages_mut()
                    .copy_page_from_document(&bdoc, 0, dst_idx as i32)
                    .map_err(|e| PdfError::Pdfium(format!("Insert blank page: {e}")))?;
            }
        }

        if entry.rotation_delta_deg != 0 {
            if let Ok(mut page) = out_doc.pages_mut().get(dst_idx as i32) {
                let new_rot = normalize_rotation(entry.base_rotation_deg + entry.rotation_delta_deg);
                page.set_rotation(to_pdfium_rotation(new_rot));
            }
        }
    }

    out_doc
        .save_to_bytes()
        .map_err(|e| PdfError::Pdfium(format!("Failed to save assembled PDF: {e}")))
}

/// Renders a single synthesized blank/lined/grid/dotted note page into an RGBA bitmap.
pub fn render_blank_page_preview(
    pdfium: &Pdfium,
    style: BlankPageStyle,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
    rotation_delta_deg: i32,
    night_mode: bool,
) -> PdfResult<RenderedPage> {
    let bytes = create_blank_page_pdf(width_pt, height_pt, style);
    let doc = pdfium
        .load_pdf_from_byte_vec(bytes, None)
        .map_err(|e| PdfError::Pdfium(format!("Render blank preview: {e}")))?;
    render_pdf_page(&doc, 0, scale, rotation_delta_deg, night_mode)
}
