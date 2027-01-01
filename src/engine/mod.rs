pub mod annot_reader;
pub mod annot_writer;
pub mod coords;
pub mod exporter;
pub mod pdfium_backend;
pub mod sample_pdf;

use thiserror::Error;

/// Unified error type for PDF loading, rendering, parsing, and export operations.
#[derive(Debug, Error)]
pub enum PdfError {
    #[error("PDFium library not found. Run scripts/fetch-pdfium.sh (Linux/macOS) or scripts/fetch-pdfium.ps1 (Windows), or place libpdfium next to the executable.")]
    PdfiumMissing,

    #[error("PDFium error: {0}")]
    Pdfium(String),

    #[error("PDF structure error: {0}")]
    Structure(String),

    #[error("File I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Document has no pages")]
    EmptyDocument,
}

pub type PdfResult<T> = Result<T, PdfError>;

/// Pixel buffer returned from PDFium rendering (straight RGBA8, row-major top-to-bottom).
#[derive(Debug, Clone)]
pub struct RenderedPage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Extracted character with its exact PDF user-space bounding box.
#[derive(Debug, Clone)]
pub struct TextChar {
    pub ch: char,
    pub rect: coords::PdfRect,
}

/// Extracted text geometry for a single page used for drag selection & highlighting.
#[derive(Debug, Clone, Default)]
pub struct PageTextMap {
    pub chars: Vec<TextChar>,
}

impl PageTextMap {
    /// Finds the character index closest to `pt` (within reasonable vertical tolerance).
    pub fn nearest_char_index(&self, pt: coords::PdfPoint) -> Option<usize> {
        if self.chars.is_empty() {
            return None;
        }
        let mut best_idx = 0;
        let mut best_score = f32::INFINITY;
        for (i, tc) in self.chars.iter().enumerate() {
            if tc.ch == '\r' || tc.ch == '\n' {
                continue;
            }
            if tc.rect.expanded(2.0).contains(pt) {
                return Some(i);
            }
            let c = tc.rect.center();
            let dx = pt.x - c.x;
            let dy = (pt.y - c.y) * 2.6; // weight vertical distance so line snapping feels natural
            let score = dx * dx + dy * dy;
            if score < best_score {
                best_score = score;
                best_idx = i;
            }
        }
        Some(best_idx)
    }

    /// Computes selected text and merged line-level quads between two PDF points.
    pub fn select_range(
        &self,
        start: coords::PdfPoint,
        end: coords::PdfPoint,
    ) -> (String, Vec<coords::PdfRect>) {
        if self.chars.is_empty() {
            return (String::new(), Vec::new());
        }
        let (Some(i0), Some(i1)) = (self.nearest_char_index(start), self.nearest_char_index(end))
        else {
            return (String::new(), Vec::new());
        };
        let lo = i0.min(i1);
        let hi = i0.max(i1);
        let mut text = String::new();
        let mut rects = Vec::new();
        for tc in &self.chars[lo..=hi] {
            text.push(tc.ch);
            if !tc.ch.is_whitespace() && tc.rect.width() > 0.01 && tc.rect.height() > 0.01 {
                rects.push(tc.rect);
            }
        }
        let quads = coords::merge_char_rects_into_lines(&rects);
        let cleaned = text.replace('\r', "").trim().to_string();
        (cleaned, quads)
    }

    /// Returns merged line-level quads for a contiguous character index range.
    pub fn quads_for_char_range(&self, start_idx: usize, count: usize) -> (String, Vec<coords::PdfRect>) {
        if self.chars.is_empty() || count == 0 {
            return (String::new(), Vec::new());
        }
        let lo = start_idx.min(self.chars.len().saturating_sub(1));
        let hi = (start_idx + count).min(self.chars.len());
        let mut text = String::new();
        let mut rects = Vec::new();
        for tc in &self.chars[lo..hi] {
            text.push(tc.ch);
            if !tc.ch.is_whitespace() && tc.rect.width() > 0.01 && tc.rect.height() > 0.01 {
                rects.push(tc.rect);
            }
        }
        (
            text.replace(['\r', '\n'], " ").trim().to_string(),
            coords::merge_char_rects_into_lines(&rects),
        )
    }
}
