use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use pdfium_render::prelude::Pdfium;

use crate::engine::annot_writer::write_annotations;
use crate::engine::pdfium_backend::{assemble_document_pages, init_pdfium};
use crate::engine::{PdfError, PdfResult};
use crate::model::{Annotation, AnnotationKind, DocumentState, MergedSource, PageEntry, StudyColor};

/// Exports the full PDF bytes (assembling page edits only if structurally modified,
/// otherwise keeping original document bytes, bookmarks, and metadata completely untouched),
/// then writes all annotations with spec-compliant `/AP` appearance streams.
pub fn build_export_bytes(
    pdfium: Option<&Pdfium>,
    original_bytes: &[u8],
    merged_sources: &[MergedSource],
    pages: &[PageEntry],
    annotations: &[Annotation],
    structural_dirty: bool,
) -> PdfResult<Vec<u8>> {
    let base_bytes = if structural_dirty {
        match pdfium {
            Some(p) => assemble_document_pages(p, original_bytes, merged_sources, pages)?,
            None => {
                let owned = init_pdfium()?;
                assemble_document_pages(&owned, original_bytes, merged_sources, pages)?
            }
        }
    } else {
        original_bytes.to_vec()
    };

    write_annotations(&base_bytes, annotations)
}

/// Extracts a subset of 0-based page indices into a standalone PDF byte buffer,
/// preserving annotations attached to those pages.
pub fn extract_selected_pages(
    pdfium: &Pdfium,
    doc: &DocumentState,
    indices: &[usize],
) -> PdfResult<Vec<u8>> {
    let selected_pages: Vec<PageEntry> = indices
        .iter()
        .filter_map(|&i| doc.pages.get(i).cloned())
        .collect();
    if selected_pages.is_empty() {
        return Err(PdfError::EmptyDocument);
    }

    let mut remapped_annots = Vec::new();
    for (new_idx, &old_idx) in indices.iter().enumerate() {
        for ann in doc.annotations_for_page(old_idx) {
            let mut cloned = ann.clone();
            cloned.page_index = new_idx;
            remapped_annots.push(cloned);
        }
    }

    let base = assemble_document_pages(
        pdfium,
        &doc.original_bytes,
        &doc.merged_sources,
        &selected_pages,
    )?;
    write_annotations(&base, &remapped_annots)
}

/// Atomically writes bytes to `target` using a sibling temp file + fsync + rename
/// so a crash or power loss never corrupts the user's lecture PDF.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> PdfResult<()> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let fname = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document.pdf");
    let tmp_path: PathBuf = parent.join(format!(".{fname}.{}.pdf.tmp", std::process::id()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(PdfError::Io(e));
    }

    // On Windows, `rename` fails if destination exists; replace gracefully.
    if cfg!(target_os = "windows") && target.exists() {
        let backup = parent.join(format!(".{fname}.{}.bak", std::process::id()));
        let _ = std::fs::rename(target, &backup);
        if let Err(e) = std::fs::rename(&tmp_path, target) {
            let _ = std::fs::rename(&backup, target);
            let _ = std::fs::remove_file(&tmp_path);
            return Err(PdfError::Io(e));
        }
        let _ = std::fs::remove_file(&backup);
    } else if let Err(e) = std::fs::rename(&tmp_path, target) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(PdfError::Io(e));
    }

    Ok(())
}

/// Generates a clean Markdown study summary grouped by page for exam revision.
pub fn export_notes_markdown(doc: &DocumentState) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Study Notes — {}\n\n", doc.title));

    let mut by_page: BTreeMap<usize, Vec<&Annotation>> = BTreeMap::new();
    for ann in &doc.annotations {
        // Skip pure freehand ink strokes without comments so revision notes stay readable.
        if matches!(ann.kind, AnnotationKind::Ink { .. } | AnnotationKind::Shape { .. })
            && ann.display_note_text().is_empty()
        {
            continue;
        }
        by_page.entry(ann.page_index).or_default().push(ann);
    }

    if by_page.is_empty() {
        out.push_str("_No highlights or study notes yet._\n");
        return out;
    }

    for (page_idx, anns) in by_page {
        out.push_str(&format!("## Page {}\n\n", page_idx + 1));
        for ann in anns {
            let color_tag = StudyColor::from_rgb(ann.color)
                .map(|c| c.label())
                .unwrap_or("Custom");
            let label = ann.kind_label();
            out.push_str(&format!("- **[{label} · {color_tag}]**"));
            if !ann.quoted_text.trim().is_empty() {
                out.push_str(&format!(" > \"{}\"", ann.quoted_text.trim().replace('\n', " ")));
            }
            let note_text = ann.display_note_text();
            if !note_text.is_empty() {
                if !ann.quoted_text.trim().is_empty() {
                    out.push_str(&format!("\n  - Note: {note_text}"));
                } else {
                    out.push_str(&format!(" {note_text}"));
                }
            }
            out.push('\n');
        }
        out.push('\n');
    }

    out
}
