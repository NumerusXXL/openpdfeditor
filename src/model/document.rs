use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::engine::coords::{normalize_rotation, PageMetrics, PdfRect};
use crate::model::annotation::{Annotation, InkColor, ShapeKind, StudyColor};
use crate::model::history::{EditCommand, UndoStack};

/// Active annotation/navigation tool in the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Select,
    Highlight,
    Underline,
    Squiggly,
    StrikeOut,
    StickyNote,
    Pen,
    Eraser,
    Text,
    Shape,
}

impl Tool {
    pub const ALL: [Self; 10] = [
        Self::Select,
        Self::Highlight,
        Self::Underline,
        Self::Squiggly,
        Self::StrikeOut,
        Self::StickyNote,
        Self::Pen,
        Self::Eraser,
        Self::Text,
        Self::Shape,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Highlight => "Highlight",
            Self::Underline => "Underline",
            Self::Squiggly => "Squiggly",
            Self::StrikeOut => "Strike",
            Self::StickyNote => "Note",
            Self::Pen => "Pen",
            Self::Eraser => "Eraser",
            Self::Text => "Text",
            Self::Shape => "Shape",
        }
    }

    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::Select => "V",
            Self::Highlight => "H",
            Self::Underline => "U",
            Self::Squiggly => "W",
            Self::StrikeOut => "S",
            Self::StickyNote => "N",
            Self::Pen => "P",
            Self::Eraser => "E",
            Self::Text => "T",
            Self::Shape => "A",
        }
    }

    pub const fn is_text_markup(self) -> bool {
        matches!(
            self,
            Self::Highlight | Self::Underline | Self::Squiggly | Self::StrikeOut
        )
    }
}

/// Paper template for inserted blank/study notebook pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlankPageStyle {
    Blank,
    Lined,
    Grid,
    Dotted,
}

impl BlankPageStyle {
    pub const ALL: [Self; 4] = [Self::Blank, Self::Lined, Self::Grid, Self::Dotted];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Blank => "Blank",
            Self::Lined => "Lined",
            Self::Grid => "Grid",
            Self::Dotted => "Dotted",
        }
    }
}

/// Origin of a page in the working document (original PDF, merged PDF, or inserted note page).
#[derive(Debug, Clone, PartialEq)]
pub enum PageSource {
    /// Original document page index (0-based).
    Original(usize),
    /// Page imported from a merged external PDF (`merge_doc_id` indexes `DocumentState::merged_sources`).
    Merged { doc_id: usize, page_index: usize },
    /// Synthesized blank/lined/grid/dotted note page.
    Blank {
        style: BlankPageStyle,
        width_pt: f32,
        height_pt: f32,
    },
}

/// Metadata for a single logical page in the active document view.
#[derive(Debug, Clone, PartialEq)]
pub struct PageEntry {
    pub id: u64,
    pub source: PageSource,
    pub width_pt: f32,
    pub height_pt: f32,
    /// Relative clockwise rotation delta applied by the user (`0`, `90`, `180`, `270`).
    pub rotation_delta_deg: i32,
    /// Intrinsic rotation from the source PDF (`0`, `90`, `180`, `270`).
    pub base_rotation_deg: i32,
}

impl PageEntry {
    pub fn metrics(&self) -> PageMetrics {
        PageMetrics::new(
            self.width_pt,
            self.height_pt,
            self.base_rotation_deg + self.rotation_delta_deg,
        )
    }

    pub fn display_rotation(&self) -> i32 {
        normalize_rotation(self.base_rotation_deg + self.rotation_delta_deg)
    }
}

/// Hierarchical bookmark / table-of-contents node extracted from the PDF.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineItem {
    pub title: String,
    pub page_index: Option<usize>,
    pub level: usize,
}

/// One full-text search hit on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub page_index: usize,
    pub snippet: String,
    pub quads: Vec<PdfRect>,
}

/// Active sidebar tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Pages,
    Notes,
    Outline,
}

/// Filter applied in the Notes (Study Review) sidebar tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotesFilter {
    All,
    Highlights,
    NotesOnly,
    Color(StudyColor),
}

/// Holds a merged source PDF kept in memory for structural export & rendering.
#[derive(Debug, Clone)]
pub struct MergedSource {
    pub id: usize,
    pub bytes: Arc<Vec<u8>>,
    pub display_bytes: Arc<Vec<u8>>,
}

/// Complete editing state for an open PDF document.
pub struct DocumentState {
    pub doc_id: u64,
    pub title: String,
    pub path: Option<PathBuf>,
    pub original_bytes: Arc<Vec<u8>>,
    /// Display-copy bytes with editable annotations stripped so Canvas is the single source of truth.
    pub display_bytes: Arc<Vec<u8>>,
    pub merged_sources: Vec<MergedSource>,
    pub pages: Vec<PageEntry>,
    pub annotations: Vec<Annotation>,
    pub outline: Vec<OutlineItem>,
    pub history: UndoStack,
    pub dirty: bool,
    pub structural_dirty: bool,
    pub next_page_id: u64,
    pub initial_page_count: usize,
}

impl DocumentState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        doc_id: u64,
        title: String,
        path: Option<PathBuf>,
        original_bytes: Vec<u8>,
        display_bytes: Vec<u8>,
        pages: Vec<PageEntry>,
        annotations: Vec<Annotation>,
        outline: Vec<OutlineItem>,
    ) -> Self {
        let count = pages.len();
        let next_page_id = pages.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        Self {
            doc_id,
            title,
            path,
            original_bytes: Arc::new(original_bytes),
            display_bytes: Arc::new(display_bytes),
            merged_sources: Vec::new(),
            pages,
            annotations,
            outline,
            history: UndoStack::new(),
            dirty: false,
            structural_dirty: false,
            next_page_id,
            initial_page_count: count,
        }
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn annotations_for_page(&self, page_index: usize) -> impl Iterator<Item = &Annotation> {
        self.annotations
            .iter()
            .filter(move |a| a.page_index == page_index)
    }

    /// Recomputes whether the current page sequence differs structurally from the source PDF.
    pub fn recompute_structural_dirty(&mut self) {
        if self.pages.len() != self.initial_page_count {
            self.structural_dirty = true;
            return;
        }
        self.structural_dirty = self.pages.iter().enumerate().any(|(i, p)| match p.source {
            PageSource::Original(orig) => orig != i || p.rotation_delta_deg != 0,
            _ => true,
        });
    }

    pub fn apply_command(&mut self, cmd: &EditCommand) {
        match cmd {
            EditCommand::AddAnnotation(a) => {
                self.annotations.push(a.clone());
            }
            EditCommand::RemoveAnnotation(a) => {
                self.annotations.retain(|x| x.id != a.id);
            }
            EditCommand::UpdateAnnotation { after, .. } => {
                if let Some(slot) = self.annotations.iter_mut().find(|x| x.id == after.id) {
                    *slot = after.clone();
                }
            }
            EditCommand::ReorderPages { from, to } => {
                self.reorder_pages_raw(*from, *to);
                self.recompute_structural_dirty();
            }
            EditCommand::RotatePage {
                page_index,
                delta_deg,
            } => {
                if let Some(p) = self.pages.get_mut(*page_index) {
                    p.rotation_delta_deg = normalize_rotation(p.rotation_delta_deg + *delta_deg);
                }
                self.recompute_structural_dirty();
            }
            EditCommand::DeletePage { page_index, .. } => {
                if self.pages.len() > 1 && *page_index < self.pages.len() {
                    self.pages.remove(*page_index);
                    self.annotations.retain(|a| a.page_index != *page_index);
                    for a in &mut self.annotations {
                        if a.page_index > *page_index {
                            a.page_index -= 1;
                        }
                    }
                    self.structural_dirty = true;
                }
            }
            EditCommand::InsertPage { page_index, page } => {
                let idx = (*page_index).min(self.pages.len());
                self.pages.insert(idx, page.clone());
                for a in &mut self.annotations {
                    if a.page_index >= idx {
                        a.page_index += 1;
                    }
                }
                self.structural_dirty = true;
            }
            EditCommand::InsertMergedPages { insert_at, pages } => {
                let idx = (*insert_at).min(self.pages.len());
                let count = pages.len();
                for (offset, p) in pages.iter().enumerate() {
                    self.pages.insert(idx + offset, p.clone());
                }
                for a in &mut self.annotations {
                    if a.page_index >= idx {
                        a.page_index += count;
                    }
                }
                self.structural_dirty = true;
            }
        }
        self.dirty = true;
    }

    pub fn undo_command(&mut self, cmd: &EditCommand) {
        match cmd {
            EditCommand::AddAnnotation(a) => {
                self.annotations.retain(|x| x.id != a.id);
            }
            EditCommand::RemoveAnnotation(a) => {
                self.annotations.push(a.clone());
            }
            EditCommand::UpdateAnnotation { before, .. } => {
                if let Some(slot) = self.annotations.iter_mut().find(|x| x.id == before.id) {
                    *slot = before.clone();
                }
            }
            EditCommand::ReorderPages { from, to } => {
                self.reorder_pages_raw(*to, *from);
                self.recompute_structural_dirty();
            }
            EditCommand::RotatePage {
                page_index,
                delta_deg,
            } => {
                if let Some(p) = self.pages.get_mut(*page_index) {
                    p.rotation_delta_deg = normalize_rotation(p.rotation_delta_deg - *delta_deg);
                }
                self.recompute_structural_dirty();
            }
            EditCommand::DeletePage {
                page_index,
                page,
                removed_annotations,
            } => {
                let idx = (*page_index).min(self.pages.len());
                for a in &mut self.annotations {
                    if a.page_index >= idx {
                        a.page_index += 1;
                    }
                }
                self.pages.insert(idx, page.clone());
                self.annotations.extend(removed_annotations.iter().cloned());
                self.recompute_structural_dirty();
            }
            EditCommand::InsertPage { page_index, .. } => {
                if *page_index < self.pages.len() {
                    self.pages.remove(*page_index);
                    self.annotations.retain(|a| a.page_index != *page_index);
                    for a in &mut self.annotations {
                        if a.page_index > *page_index {
                            a.page_index -= 1;
                        }
                    }
                }
                self.recompute_structural_dirty();
            }
            EditCommand::InsertMergedPages { insert_at, pages } => {
                let count = pages.len();
                let end = (*insert_at + count).min(self.pages.len());
                if *insert_at < end {
                    self.pages.drain(*insert_at..end);
                    self.annotations
                        .retain(|a| a.page_index < *insert_at || a.page_index >= end);
                    for a in &mut self.annotations {
                        if a.page_index >= end {
                            a.page_index -= end - *insert_at;
                        }
                    }
                }
                self.recompute_structural_dirty();
            }
        }
        self.dirty = true;
    }

    pub fn execute(&mut self, cmd: EditCommand) {
        self.apply_command(&cmd);
        self.history.push(cmd);
    }

    pub fn undo(&mut self) -> bool {
        if let Some(cmd) = self.history.pop_undo() {
            self.undo_command(&cmd);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(cmd) = self.history.pop_redo() {
            self.apply_command(&cmd);
            true
        } else {
            false
        }
    }

    fn reorder_pages_raw(&mut self, from: usize, to: usize) {
        if from == to || from >= self.pages.len() || to >= self.pages.len() {
            return;
        }
        let item = self.pages.remove(from);
        self.pages.insert(to, item);

        // Remap annotation page indices cleanly to follow moved pages.
        for a in &mut self.annotations {
            if a.page_index == from {
                a.page_index = to;
            } else if from < to && a.page_index > from && a.page_index <= to {
                a.page_index -= 1;
            } else if from > to && a.page_index >= to && a.page_index < from {
                a.page_index += 1;
            }
        }
    }

    pub fn alloc_page_id(&mut self) -> u64 {
        let id = self.next_page_id;
        self.next_page_id += 1;
        id
    }
}

/// Active styling preferences shared across editing tools.
#[derive(Debug, Clone)]
pub struct ToolSettings {
    pub active_tool: Tool,
    pub study_color: StudyColor,
    pub ink_color: InkColor,
    pub stroke_width: f32,
    pub text_size: f32,
    pub shape_kind: ShapeKind,
    pub freehand_highlight: bool,
}

impl Default for ToolSettings {
    fn default() -> Self {
        Self {
            active_tool: Tool::Highlight,
            study_color: StudyColor::Yellow,
            ink_color: InkColor::RoyalBlue,
            stroke_width: 2.2,
            text_size: 13.0,
            shape_kind: ShapeKind::Arrow,
            freehand_highlight: false,
        }
    }
}
