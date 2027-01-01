use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{column, container, image, operation, scrollable, space, stack};
use iced::{window, Element, Event, Length, Subscription, Task, Theme};

use crate::config::AppConfig;
use crate::engine::exporter::export_notes_markdown;
use crate::engine::sample_pdf::{create_blank_page_pdf, generate_sample_lecture_pdf};
use crate::engine::PageTextMap;
use crate::model::{
    Annotation, AnnotationKind, BlankPageStyle, DocumentState, EditCommand, InkColor, NotesFilter,
    SearchHit, ShapeKind, SidebarTab, StudyColor, Tool, ToolSettings,
};
use crate::theme::{self, Palette};
use crate::ui::modals::{self, NOTE_INPUT_ID};
use crate::ui::search_bar::{self, SEARCH_INPUT_ID};
use crate::ui::viewport::{self, TextSelection, VIEWPORT_SCROLL_ID};
use crate::ui::{property_bar, sidebar, start_screen, top_bar};
use crate::worker::{default_blank_page, PdfWorker, RenderRequestKey, WorkerCommand, WorkerEvent};

const MAX_CACHED_PAGES: usize = 18;
const THUMB_SCALE: f32 = 0.28;

#[derive(Debug, Clone)]
pub enum ActiveModal {
    None,
    InsertPage,
    Shortcuts,
    NoteEditor {
        annot_id: String,
        draft: String,
        is_freetext: bool,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    Tick,
    KeyPressed(Key, Modifiers),
    FileDropped(PathBuf),
    FileHovered,
    FilesHoveredLeft,

    // Document lifecycle
    OpenFileDialog,
    OpenPath(PathBuf),
    OpenSampleLecture,
    NewBlankDocument(BlankPageStyle),
    GoHome,
    SaveDocument,
    SaveDocumentAs,
    MergePdfDialog,
    ExtractActivePageDialog,
    ExportNotesMarkdownDialog,

    // Navigation & View
    ToggleSidebar,
    SetSidebarTab(SidebarTab),
    SetNotesFilter(NotesFilter),
    JumpToPage(usize),
    PageVisible(usize),
    ThumbVisible(usize),
    ZoomIn,
    ZoomOut,
    FitWidth,
    ToggleNightPageMode,
    CycleTheme,
    WindowResized(f32, f32),

    // Tools & Settings
    SetTool(Tool),
    SetStudyColor(StudyColor),
    SetInkColor(InkColor),
    SetStrokeWidth(f32),
    SetTextSize(f32),
    SetShapeKind(ShapeKind),
    ToggleFreehandHighlight,

    // Annotations & Selection
    AddAnnotation(Annotation),
    AddAnnotationAndEdit(Annotation),
    SelectAnnotation(Option<String>),
    SelectAnnotationAndJump { id: String, page_index: usize },
    ClearSelection,
    SetTextSelection(Option<TextSelection>),
    QuickMarkupSelection { tool: Tool, color: StudyColor },
    QuickHighlightWithNote,
    CopyText(String),
    EraseAt { page_index: usize, point: crate::engine::coords::PdfPoint },
    DeleteSelectedAnnotation,
    DeleteAnnotationById(String),
    EditSelectedComment,
    OpenAnnotationEditor(String),
    NoteEditorChanged(String),
    SaveNoteEditor,
    CancelNoteEditor,
    DeleteAnnotationFromEditor,

    // Undo / Redo
    Undo,
    Redo,

    // Page operations
    RotatePage(usize),
    MovePage { from: usize, to: usize },
    DeletePage(usize),
    InsertBlankPageAfter { after_index: usize, style: BlankPageStyle },

    // Search
    ToggleSearch,
    CloseSearch,
    SearchQueryChanged(String),
    SearchNext,
    SearchPrev,

    // Modals
    ToggleInsertPageModal,
    ToggleShortcutsModal,
    CloseModals,
}

pub struct App {
    pub config: AppConfig,
    pub doc: Option<DocumentState>,
    pub settings: ToolSettings,
    pub sidebar_open: bool,
    pub sidebar_tab: SidebarTab,
    pub notes_filter: NotesFilter,
    pub active_page: usize,
    pub zoom: f32,
    pub window_width: f32,
    pub window_height: f32,
    pub drag_hovering: bool,

    // Caches
    pub page_images: HashMap<u64, image::Handle>,
    page_image_keys: HashMap<u64, RenderRequestKey>,
    page_lru: VecDeque<u64>,
    pub thumbs: HashMap<u64, image::Handle>,
    thumb_keys: HashMap<u64, RenderRequestKey>,
    pub text_maps: HashMap<u64, PageTextMap>,

    // Interactive state
    pub selected_annot_id: Option<String>,
    pub text_selection: Option<TextSelection>,
    pub search_open: bool,
    pub search_query: String,
    pub search_hits: Vec<SearchHit>,
    pub active_search_hit: usize,
    pub modal: ActiveModal,
    pub toast: Option<(String, Instant)>,
    pub pdfium_error: Option<String>,

    // Background worker
    worker: PdfWorker,
    next_doc_id: u64,
    next_merge_id: usize,
    render_gen: u64,
    search_gen: u64,
}

impl App {
    pub fn boot(initial_path: Option<PathBuf>) -> (Self, Task<Message>) {
        let config = AppConfig::load();
        let sidebar_open = config.sidebar_open;
        let mut app = Self {
            config,
            doc: None,
            settings: ToolSettings::default(),
            sidebar_open,
            sidebar_tab: SidebarTab::Pages,
            notes_filter: NotesFilter::All,
            active_page: 0,
            zoom: 1.25,
            window_width: 1280.0,
            window_height: 820.0,
            drag_hovering: false,
            page_images: HashMap::new(),
            page_image_keys: HashMap::new(),
            page_lru: VecDeque::new(),
            thumbs: HashMap::new(),
            thumb_keys: HashMap::new(),
            text_maps: HashMap::new(),
            selected_annot_id: None,
            text_selection: None,
            search_open: false,
            search_query: String::new(),
            search_hits: Vec::new(),
            active_search_hit: 0,
            modal: ActiveModal::None,
            toast: None,
            pdfium_error: None,
            worker: PdfWorker::spawn(),
            next_doc_id: 1,
            next_merge_id: 1,
            render_gen: 1,
            search_gen: 1,
        };

        if let Some(p) = initial_path {
            app.open_path(p);
        }

        (app, Task::none())
    }

    pub fn title(&self) -> String {
        match &self.doc {
            Some(d) => {
                let star = if d.dirty { "• " } else { "" };
                format!("{star}{} — OpenPDFEditor", d.title)
            }
            None => String::from("OpenPDFEditor"),
        }
    }

    pub fn theme(&self) -> Theme {
        theme::iced_theme(self.config.theme)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick = iced::time::every(Duration::from_millis(24)).map(|_| Message::Tick);
        let events = iced::event::listen_with(|event, _status, _id| match event {
            Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
            Event::Window(window::Event::FileHovered(_)) => Some(Message::FileHovered),
            Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FilesHoveredLeft),
            Event::Window(window::Event::Resized(size)) => {
                Some(Message::WindowResized(size.width, size.height))
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                Some(Message::KeyPressed(key, modifiers))
            }
            _ => None,
        });
        Subscription::batch([tick, events])
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Noop => {}
            Message::Tick => {
                self.drain_worker_events();
                if let Some((_, ts)) = &self.toast {
                    if ts.elapsed() > Duration::from_secs(3) {
                        self.toast = None;
                    }
                }
            }
            Message::WindowResized(w, h) => {
                self.window_width = w;
                self.window_height = h;
            }
            Message::FileHovered => self.drag_hovering = true,
            Message::FilesHoveredLeft => self.drag_hovering = false,
            Message::FileDropped(path) => {
                self.drag_hovering = false;
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
                {
                    self.open_path(path);
                } else {
                    self.set_toast("Drop a .pdf file to open");
                }
            }
            Message::KeyPressed(key, modifiers) => return self.handle_key(key, modifiers),

            Message::OpenFileDialog => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF Documents", &["pdf"])
                    .pick_file()
                {
                    self.open_path(path);
                }
            }
            Message::OpenPath(path) => self.open_path(path),
            Message::OpenSampleLecture => {
                let bytes = generate_sample_lecture_pdf();
                self.open_bytes("CS 201 — Shortest Paths.pdf".into(), None, bytes);
            }
            Message::NewBlankDocument(style) => {
                let bytes = create_blank_page_pdf(595.28, 841.89, style);
                self.open_bytes("Study Notes.pdf".into(), None, bytes);
                self.settings.active_tool = Tool::Pen;
            }
            Message::GoHome => {
                self.doc = None;
                self.clear_caches();
                self.search_open = false;
                self.modal = ActiveModal::None;
                self.selected_annot_id = None;
                self.text_selection = None;
            }
            Message::SaveDocument => self.save_document(false),
            Message::SaveDocumentAs => self.save_document(true),
            Message::MergePdfDialog => {
                if let Some(doc) = &self.doc {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Merge PDF After Current Page")
                        .add_filter("PDF Documents", &["pdf"])
                        .pick_file()
                    {
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                let merge_id = self.next_merge_id;
                                self.next_merge_id += 1;
                                let insert_at = (self.active_page + 1).min(doc.pages.len());
                                self.worker.send(WorkerCommand::LoadMergedSource {
                                    doc_id: doc.doc_id,
                                    merge_doc_id: merge_id,
                                    insert_at,
                                    bytes,
                                    next_page_id: doc.next_page_id,
                                });
                            }
                            Err(e) => self.set_toast(format!("Merge failed: {e}")),
                        }
                    }
                }
            }
            Message::ExtractActivePageDialog => {
                if let Some(doc) = &self.doc {
                    let default_name = format!(
                        "{}-page-{}.pdf",
                        doc.title.trim_end_matches(".pdf"),
                        self.active_page + 1
                    );
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("PDF Documents", &["pdf"])
                        .save_file()
                    {
                        self.worker.send(WorkerCommand::ExtractPages {
                            path,
                            original_bytes: doc.original_bytes.as_ref().clone(),
                            merged_sources: doc.merged_sources.clone(),
                            pages: doc.pages.clone(),
                            annotations: doc.annotations.clone(),
                            indices: vec![self.active_page],
                        });
                    }
                }
            }
            Message::ExportNotesMarkdownDialog => {
                if let Some(doc) = &self.doc {
                    let md = export_notes_markdown(doc);
                    let default_name = format!("{}-notes.md", doc.title.trim_end_matches(".pdf"));
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Markdown", &["md"])
                        .save_file()
                    {
                        match std::fs::write(&path, md) {
                            Ok(()) => self.set_toast("Study notes exported to Markdown"),
                            Err(e) => self.set_toast(format!("Export failed: {e}")),
                        }
                    }
                }
            }

            Message::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                self.config.sidebar_open = self.sidebar_open;
                self.config.save();
            }
            Message::SetSidebarTab(tab) => {
                self.sidebar_tab = tab;
                if tab == SidebarTab::Pages {
                    self.request_initial_thumbs();
                }
            }
            Message::SetNotesFilter(f) => self.notes_filter = f,
            Message::JumpToPage(idx) => {
                self.active_page = idx;
                self.request_page_render(idx);
                return self.scroll_to_page(idx);
            }
            Message::PageVisible(idx) => {
                self.active_page = idx;
                self.request_page_render(idx);
                self.request_text_extract(idx);
                if idx > 0 {
                    self.request_page_render(idx - 1);
                }
                if self.doc.as_ref().is_some_and(|d| idx + 1 < d.pages.len()) {
                    self.request_page_render(idx + 1);
                }
            }
            Message::ThumbVisible(idx) => {
                self.request_thumb_render(idx);
            }
            Message::ZoomIn => {
                self.zoom = (self.zoom * 1.18).clamp(0.45, 3.5);
                self.refresh_visible_pages();
            }
            Message::ZoomOut => {
                self.zoom = (self.zoom / 1.18).clamp(0.45, 3.5);
                self.refresh_visible_pages();
            }
            Message::FitWidth => {
                if let Some(doc) = &self.doc {
                    if let Some(page) = doc.pages.get(self.active_page) {
                        let avail = self.window_width
                            - if self.sidebar_open { 248.0 } else { 0.0 }
                            - 96.0;
                        let pw = page.metrics().display_width_pt().max(100.0);
                        self.zoom = (avail / pw).clamp(0.5, 2.5);
                        self.refresh_visible_pages();
                    }
                }
            }
            Message::ToggleNightPageMode => {
                self.config.night_page_mode = !self.config.night_page_mode;
                self.config.save();
                self.refresh_visible_pages();
                self.thumbs.clear();
                self.thumb_keys.clear();
                self.request_initial_thumbs();
            }
            Message::CycleTheme => {
                self.config.theme = self.config.theme.next();
                self.config.save();
            }

            Message::SetTool(tool) => {
                self.settings.active_tool = tool;
                if tool != Tool::Select {
                    self.text_selection = None;
                }
            }
            Message::SetStudyColor(sc) => {
                self.settings.study_color = sc;
                if let (Some(id), Some(doc)) = (self.selected_annot_id.clone(), self.doc.as_mut()) {
                    if let Some(before) = doc.annotations.iter().find(|a| a.id == id).cloned() {
                        let mut after = before.clone();
                        after.color = if matches!(after.kind, AnnotationKind::Highlight { .. } | AnnotationKind::StickyNote { .. }) {
                            sc.rgb()
                        } else {
                            sc.stroke_rgb()
                        };
                        doc.execute(EditCommand::UpdateAnnotation { before, after });
                    }
                }
            }
            Message::SetInkColor(ic) => {
                self.settings.ink_color = ic;
                if let (Some(id), Some(doc)) = (self.selected_annot_id.clone(), self.doc.as_mut()) {
                    if let Some(before) = doc.annotations.iter().find(|a| a.id == id).cloned() {
                        if matches!(
                            before.kind,
                            AnnotationKind::Ink { .. }
                                | AnnotationKind::Shape { .. }
                                | AnnotationKind::FreeText { .. }
                        ) {
                            let mut after = before.clone();
                            after.color = ic.rgb();
                            doc.execute(EditCommand::UpdateAnnotation { before, after });
                        }
                    }
                }
            }
            Message::SetStrokeWidth(w) => self.settings.stroke_width = w,
            Message::SetTextSize(sz) => self.settings.text_size = sz,
            Message::SetShapeKind(k) => self.settings.shape_kind = k,
            Message::ToggleFreehandHighlight => {
                self.settings.freehand_highlight = !self.settings.freehand_highlight;
                if self.settings.freehand_highlight && self.settings.stroke_width < 8.0 {
                    self.settings.stroke_width = 14.0;
                }
            }

            Message::AddAnnotation(ann) => {
                if let Some(doc) = &mut self.doc {
                    let id = ann.id.clone();
                    doc.execute(EditCommand::AddAnnotation(ann));
                    self.selected_annot_id = Some(id);
                }
            }
            Message::AddAnnotationAndEdit(ann) => {
                let id = ann.id.clone();
                let is_freetext = matches!(ann.kind, AnnotationKind::FreeText { .. });
                if let Some(doc) = &mut self.doc {
                    doc.execute(EditCommand::AddAnnotation(ann));
                }
                self.selected_annot_id = Some(id.clone());
                self.modal = ActiveModal::NoteEditor {
                    annot_id: id,
                    draft: String::new(),
                    is_freetext,
                };
                return operation::focus(NOTE_INPUT_ID);
            }
            Message::SelectAnnotation(opt) => {
                self.selected_annot_id = opt;
                if self.selected_annot_id.is_some() {
                    self.text_selection = None;
                }
            }
            Message::SelectAnnotationAndJump { id, page_index } => {
                self.selected_annot_id = Some(id);
                self.active_page = page_index;
                self.request_page_render(page_index);
                return self.scroll_to_page(page_index);
            }
            Message::ClearSelection => {
                self.selected_annot_id = None;
                self.text_selection = None;
            }
            Message::SetTextSelection(sel) => {
                self.text_selection = sel;
                if self.text_selection.is_some() {
                    self.selected_annot_id = None;
                }
            }
            Message::QuickMarkupSelection { tool, color } => {
                if let (Some(sel), Some(doc)) = (self.text_selection.take(), self.doc.as_mut()) {
                    let (kind, rgb) = match tool {
                        Tool::Highlight => (
                            AnnotationKind::Highlight {
                                quads: sel.quads,
                                freehand_paths: Vec::new(),
                            },
                            color.rgb(),
                        ),
                        Tool::Underline => (AnnotationKind::Underline { quads: sel.quads }, color.stroke_rgb()),
                        Tool::Squiggly => (AnnotationKind::Squiggly { quads: sel.quads }, color.stroke_rgb()),
                        _ => (AnnotationKind::StrikeOut { quads: sel.quads }, color.stroke_rgb()),
                    };
                    let mut ann = Annotation::new(sel.page_index, kind, rgb);
                    ann.quoted_text = sel.text;
                    let id = ann.id.clone();
                    doc.execute(EditCommand::AddAnnotation(ann));
                    self.selected_annot_id = Some(id);
                }
            }
            Message::QuickHighlightWithNote => {
                if let (Some(sel), Some(doc)) = (self.text_selection.take(), self.doc.as_mut()) {
                    let mut ann = Annotation::new(
                        sel.page_index,
                        AnnotationKind::Highlight {
                            quads: sel.quads,
                            freehand_paths: Vec::new(),
                        },
                        self.settings.study_color.rgb(),
                    );
                    ann.quoted_text = sel.text;
                    let id = ann.id.clone();
                    doc.execute(EditCommand::AddAnnotation(ann));
                    self.selected_annot_id = Some(id.clone());
                    self.modal = ActiveModal::NoteEditor {
                        annot_id: id,
                        draft: String::new(),
                        is_freetext: false,
                    };
                    return operation::focus(NOTE_INPUT_ID);
                }
            }
            Message::CopyText(s) => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(s);
                    self.set_toast("Copied to clipboard");
                }
            }
            Message::EraseAt { page_index, point } => {
                if let Some(doc) = &mut self.doc {
                    let tol = 7.0 / self.zoom.max(0.4);
                    if let Some(found) = doc
                        .annotations
                        .iter()
                        .rev()
                        .find(|a| a.page_index == page_index && a.hit_test(point, tol))
                        .cloned()
                    {
                        if self.selected_annot_id.as_deref() == Some(found.id.as_str()) {
                            self.selected_annot_id = None;
                        }
                        doc.execute(EditCommand::RemoveAnnotation(found));
                    }
                }
            }
            Message::DeleteSelectedAnnotation => {
                if let Some(id) = self.selected_annot_id.take() {
                    self.delete_annot_by_id(&id);
                }
            }
            Message::DeleteAnnotationById(id) => {
                if self.selected_annot_id.as_deref() == Some(id.as_str()) {
                    self.selected_annot_id = None;
                }
                self.delete_annot_by_id(&id);
            }
            Message::EditSelectedComment => {
                if let Some(id) = self.selected_annot_id.clone() {
                    return self.open_annot_editor(&id);
                }
            }
            Message::OpenAnnotationEditor(id) => return self.open_annot_editor(&id),
            Message::NoteEditorChanged(val) => {
                if let ActiveModal::NoteEditor { draft, .. } = &mut self.modal {
                    *draft = val;
                }
            }
            Message::SaveNoteEditor => {
                if let ActiveModal::NoteEditor {
                    annot_id,
                    draft,
                    is_freetext,
                } = std::mem::replace(&mut self.modal, ActiveModal::None)
                {
                    if let Some(doc) = &mut self.doc {
                        if let Some(before) = doc.annotations.iter().find(|a| a.id == annot_id).cloned()
                        {
                            let mut after = before.clone();
                            if is_freetext {
                                if let AnnotationKind::FreeText { text: t, .. } = &mut after.kind {
                                    *t = draft.clone();
                                }
                                after.comment = draft;
                            } else {
                                after.comment = draft;
                            }
                            doc.execute(EditCommand::UpdateAnnotation { before, after });
                        }
                    }
                }
            }
            Message::CancelNoteEditor => {
                // If user opened a brand-new empty sticky/freetext note and cancelled immediately, clean it up.
                if let ActiveModal::NoteEditor { annot_id, .. } =
                    std::mem::replace(&mut self.modal, ActiveModal::None)
                {
                    if let Some(doc) = &mut self.doc {
                        if let Some(ann) = doc.annotations.iter().find(|a| a.id == annot_id).cloned()
                        {
                            let is_empty_note = match &ann.kind {
                                AnnotationKind::StickyNote { .. } => ann.comment.trim().is_empty(),
                                AnnotationKind::FreeText { text: t, .. } => t.trim().is_empty(),
                                _ => false,
                            };
                            if is_empty_note {
                                doc.execute(EditCommand::RemoveAnnotation(ann));
                                if self.selected_annot_id.as_deref() == Some(annot_id.as_str()) {
                                    self.selected_annot_id = None;
                                }
                            }
                        }
                    }
                }
            }
            Message::DeleteAnnotationFromEditor => {
                if let ActiveModal::NoteEditor { annot_id, .. } =
                    std::mem::replace(&mut self.modal, ActiveModal::None)
                {
                    self.delete_annot_by_id(&annot_id);
                    if self.selected_annot_id.as_deref() == Some(annot_id.as_str()) {
                        self.selected_annot_id = None;
                    }
                }
            }

            Message::Undo => {
                if let Some(doc) = &mut self.doc {
                    if doc.undo() {
                        self.refresh_visible_pages();
                        self.thumbs.clear();
                        self.thumb_keys.clear();
                        self.request_initial_thumbs();
                        self.set_toast("Undid last change");
                    }
                }
            }
            Message::Redo => {
                if let Some(doc) = &mut self.doc {
                    if doc.redo() {
                        self.refresh_visible_pages();
                        self.thumbs.clear();
                        self.thumb_keys.clear();
                        self.request_initial_thumbs();
                        self.set_toast("Redid change");
                    }
                }
            }

            Message::RotatePage(idx) => {
                if let Some(doc) = &mut self.doc {
                    if let Some(page) = doc.pages.get(idx) {
                        let pid = page.id;
                        doc.execute(EditCommand::RotatePage {
                            page_index: idx,
                            delta_deg: 90,
                        });
                        self.page_images.remove(&pid);
                        self.page_image_keys.remove(&pid);
                        self.thumbs.remove(&pid);
                        self.thumb_keys.remove(&pid);
                        self.request_page_render(idx);
                        self.request_thumb_render(idx);
                    }
                }
            }
            Message::MovePage { from, to } => {
                if let Some(doc) = &mut self.doc {
                    doc.execute(EditCommand::ReorderPages { from, to });
                    self.active_page = to;
                    self.refresh_visible_pages();
                }
            }
            Message::DeletePage(idx) => {
                if let Some(doc) = &mut self.doc {
                    if doc.pages.len() > 1 && idx < doc.pages.len() {
                        let page = doc.pages[idx].clone();
                        let removed_annotations: Vec<Annotation> =
                            doc.annotations_for_page(idx).cloned().collect();
                        doc.execute(EditCommand::DeletePage {
                            page_index: idx,
                            page,
                            removed_annotations,
                        });
                        self.active_page = idx.min(doc.pages.len() - 1);
                        self.refresh_visible_pages();
                    }
                }
            }
            Message::InsertBlankPageAfter { after_index, style } => {
                self.modal = ActiveModal::None;
                if let Some(doc) = &mut self.doc {
                    let (w, h) = doc
                        .pages
                        .get(after_index)
                        .map(|p| (p.width_pt, p.height_pt))
                        .unwrap_or((595.28, 841.89));
                    let pid = doc.alloc_page_id();
                    let entry = default_blank_page(pid, style, w, h);
                    let idx = (after_index + 1).min(doc.pages.len());
                    doc.execute(EditCommand::InsertPage {
                        page_index: idx,
                        page: entry,
                    });
                    self.active_page = idx;
                    self.request_page_render(idx);
                    self.request_thumb_render(idx);
                    self.set_toast(format!("Inserted {} study page", style.label()));
                    return self.scroll_to_page(idx);
                }
            }

            Message::ToggleSearch => {
                self.search_open = !self.search_open;
                if self.search_open {
                    return operation::focus(SEARCH_INPUT_ID);
                } else {
                    self.search_hits.clear();
                }
            }
            Message::CloseSearch => {
                self.search_open = false;
                self.search_hits.clear();
            }
            Message::SearchQueryChanged(q) => {
                self.search_query = q.clone();
                self.trigger_search();
            }
            Message::SearchNext => {
                if !self.search_hits.is_empty() {
                    self.active_search_hit = (self.active_search_hit + 1) % self.search_hits.len();
                    let p = self.search_hits[self.active_search_hit].page_index;
                    self.active_page = p;
                    return self.scroll_to_page(p);
                }
            }
            Message::SearchPrev => {
                if !self.search_hits.is_empty() {
                    self.active_search_hit = if self.active_search_hit == 0 {
                        self.search_hits.len() - 1
                    } else {
                        self.active_search_hit - 1
                    };
                    let p = self.search_hits[self.active_search_hit].page_index;
                    self.active_page = p;
                    return self.scroll_to_page(p);
                }
            }

            Message::ToggleInsertPageModal => {
                self.modal = match self.modal {
                    ActiveModal::InsertPage => ActiveModal::None,
                    _ => ActiveModal::InsertPage,
                };
            }
            Message::ToggleShortcutsModal => {
                self.modal = match self.modal {
                    ActiveModal::Shortcuts => ActiveModal::None,
                    _ => ActiveModal::Shortcuts,
                };
            }
            Message::CloseModals => self.modal = ActiveModal::None,
        }

        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = Palette::for_mode(self.config.theme);

        let base: Element<'_, Message> = match &self.doc {
            None => start_screen::view(
                p,
                &self.config.recent_files,
                self.pdfium_error.as_deref(),
                self.drag_hovering,
            ),
            Some(doc) => {
                let top = top_bar::view(
                    p,
                    &doc.title,
                    doc.dirty,
                    self.sidebar_open,
                    self.settings.active_tool,
                    doc.history.can_undo(),
                    doc.history.can_redo(),
                    self.zoom,
                    self.config.night_page_mode,
                    self.search_open,
                );

                let selected_label = self
                    .selected_annot_id
                    .as_deref()
                    .and_then(|id| doc.annotations.iter().find(|a| a.id == id))
                    .map(|a| a.kind_label());

                let props = property_bar::view(
                    p,
                    &self.settings,
                    self.selected_annot_id.is_some(),
                    selected_label,
                    self.toast.as_ref().map(|(s, _)| s.as_str()),
                );

                let viewport_avail_width = (self.window_width
                    - if self.sidebar_open { 248.0 } else { 0.0 })
                .max(320.0);

                let vp = viewport::view(
                    p,
                    doc,
                    self.zoom,
                    viewport_avail_width,
                    &self.settings,
                    &self.page_images,
                    &self.text_maps,
                    self.selected_annot_id.as_deref(),
                    self.text_selection.as_ref(),
                    &self.search_hits,
                    self.active_search_hit,
                    self.active_page,
                    self.config.night_page_mode,
                );

                let vp_with_search: Element<'_, Message> = if self.search_open {
                    let pill = container(search_bar::view(
                        p,
                        &self.search_query,
                        self.search_hits.len(),
                        self.active_search_hit,
                    ))
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .padding([12, 20]);
                    stack![vp, pill].width(Length::Fill).height(Length::Fill).into()
                } else {
                    vp
                };

                let workspace: Element<'_, Message> = if self.sidebar_open {
                    iced::widget::row![
                        sidebar::view(
                            p,
                            doc,
                            self.sidebar_tab,
                            self.active_page,
                            self.notes_filter,
                            &self.thumbs,
                        ),
                        vp_with_search,
                    ]
                    .height(Length::Fill)
                    .into()
                } else {
                    vp_with_search
                };

                column![
                    top,
                    container(space::horizontal())
                        .width(Length::Fill)
                        .height(1)
                        .style(theme::hairline_divider(p)),
                    props,
                    container(space::horizontal())
                        .width(Length::Fill)
                        .height(1)
                        .style(theme::hairline_divider(p)),
                    workspace,
                ]
                .height(Length::Fill)
                .into()
            }
        };

        // Modals sit cleanly on top of the active screen.
        match &self.modal {
            ActiveModal::None => base,
            ActiveModal::InsertPage => {
                stack![base, modals::insert_page_modal(p, self.active_page)]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
            ActiveModal::Shortcuts => stack![base, modals::shortcuts_modal(p)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            ActiveModal::NoteEditor {
                annot_id,
                draft,
                is_freetext,
            } => {
                let (title, quoted) = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.annotations.iter().find(|a| a.id == *annot_id))
                    .map(|a| {
                        (
                            if *is_freetext {
                                "Inline Text Note"
                            } else {
                                "Study Note"
                            },
                            a.quoted_text.as_str(),
                        )
                    })
                    .unwrap_or(("Study Note", ""));
                stack![
                    base,
                    modals::note_editor_modal(p, title, quoted, draft, true)
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            }
        }
    }

    fn handle_key(&mut self, key: Key, modifiers: Modifiers) -> Task<Message> {
        // Ignore single-key tool shortcuts while typing inside a modal or search input.
        let typing_in_input =
            matches!(self.modal, ActiveModal::NoteEditor { .. }) || self.search_open;

        if let Key::Named(Named::Escape) = key {
            if !matches!(self.modal, ActiveModal::None) {
                return self.update(Message::CancelNoteEditor);
            }
            if self.search_open {
                return self.update(Message::CloseSearch);
            }
            return self.update(Message::ClearSelection);
        }

        if modifiers.command() {
            if let Key::Character(ref ch) = key {
                match ch.to_lowercase().as_str() {
                    "o" => return self.update(Message::OpenFileDialog),
                    "s" if modifiers.shift() => return self.update(Message::SaveDocumentAs),
                    "s" => return self.update(Message::SaveDocument),
                    "f" => return self.update(Message::ToggleSearch),
                    "b" => return self.update(Message::ToggleSidebar),
                    "z" if modifiers.shift() => return self.update(Message::Redo),
                    "z" => return self.update(Message::Undo),
                    "y" => return self.update(Message::Redo),
                    "=" | "+" => return self.update(Message::ZoomIn),
                    "-" => return self.update(Message::ZoomOut),
                    "0" => return self.update(Message::FitWidth),
                    "c" => {
                        if let Some(sel) = &self.text_selection {
                            let txt = sel.text.clone();
                            return self.update(Message::CopyText(txt));
                        }
                    }
                    _ => {}
                }
            }
            return Task::none();
        }

        if typing_in_input || self.doc.is_none() {
            return Task::none();
        }

        match key {
            Key::Named(Named::Delete | Named::Backspace) => {
                if self.selected_annot_id.is_some() {
                    return self.update(Message::DeleteSelectedAnnotation);
                }
            }
            Key::Character(ref ch) => match ch.to_lowercase().as_str() {
                "v" => self.settings.active_tool = Tool::Select,
                "h" => self.settings.active_tool = Tool::Highlight,
                "u" => self.settings.active_tool = Tool::Underline,
                "w" => self.settings.active_tool = Tool::Squiggly,
                "s" => self.settings.active_tool = Tool::StrikeOut,
                "n" => self.settings.active_tool = Tool::StickyNote,
                "p" => self.settings.active_tool = Tool::Pen,
                "e" => self.settings.active_tool = Tool::Eraser,
                "t" => self.settings.active_tool = Tool::Text,
                "a" => self.settings.active_tool = Tool::Shape,
                "?" => return self.update(Message::ToggleShortcutsModal),
                _ => {}
            },
            _ => {}
        }

        Task::none()
    }

    pub fn open_path(&mut self, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Document.pdf")
                    .to_string();
                self.config.push_recent(&path);
                self.open_bytes(title, Some(path), bytes);
            }
            Err(e) => self.set_toast(format!("Failed to read file: {e}")),
        }
    }

    pub fn open_bytes(&mut self, title: String, path: Option<PathBuf>, bytes: Vec<u8>) {
        let doc_id = self.next_doc_id;
        self.next_doc_id += 1;
        self.clear_caches();
        self.worker.send(WorkerCommand::OpenBytes {
            doc_id,
            title,
            path,
            bytes,
        });
    }

    /// Synchronously drains pending worker events — also handy for headless tests.
    pub fn drain_worker_events(&mut self) {
        while let Some(evt) = self.worker.try_recv() {
            match evt {
                WorkerEvent::Ready => self.pdfium_error = None,
                WorkerEvent::PdfiumUnavailable(err) => self.pdfium_error = Some(err),
                WorkerEvent::DocumentOpened {
                    doc_id,
                    title,
                    path,
                    original_bytes,
                    display_bytes,
                    pages,
                    annotations,
                    outline,
                } => {
                    let count = pages.len();
                    self.doc = Some(DocumentState::new(
                        doc_id,
                        title,
                        path,
                        original_bytes,
                        display_bytes,
                        pages,
                        annotations,
                        outline,
                    ));
                    self.active_page = 0;
                    self.selected_annot_id = None;
                    self.text_selection = None;
                    self.search_hits.clear();
                    self.search_query.clear();
                    self.clear_caches();
                    // Pre-render the first 2 pages and initial thumbnails immediately.
                    for i in 0..count.min(2) {
                        self.request_page_render(i);
                        self.request_text_extract(i);
                    }
                    self.request_initial_thumbs();
                }
                WorkerEvent::MergedSourceLoaded {
                    doc_id,
                    insert_at,
                    source,
                    pages,
                } => {
                    if let Some(doc) = &mut self.doc {
                        if doc.doc_id == doc_id {
                            let added = pages.len();
                            doc.next_page_id += added as u64;
                            doc.merged_sources.push(source);
                            doc.execute(EditCommand::InsertMergedPages { insert_at, pages });
                            self.request_initial_thumbs();
                            self.set_toast(format!("Merged {added} pages"));
                        }
                    }
                }
                WorkerEvent::PageRendered { key, image, .. } => {
                    if self.doc.as_ref().is_none_or(|d| d.doc_id != key.doc_id) {
                        continue;
                    }
                    let handle = image::Handle::from_rgba(image.width, image.height, image.rgba);
                    if key.is_thumb {
                        self.thumbs.insert(key.page_id, handle);
                        self.thumb_keys.insert(key.page_id, key);
                    } else {
                        self.page_images.insert(key.page_id, handle);
                        self.page_image_keys.insert(key.page_id, key.clone());
                        self.page_lru.retain(|&id| id != key.page_id);
                        self.page_lru.push_back(key.page_id);
                        while self.page_lru.len() > MAX_CACHED_PAGES {
                            if let Some(old_id) = self.page_lru.pop_front() {
                                self.page_images.remove(&old_id);
                                self.page_image_keys.remove(&old_id);
                            }
                        }
                    }
                }
                WorkerEvent::TextExtracted {
                    doc_id,
                    page_id,
                    text_map,
                } => {
                    if self.doc.as_ref().is_some_and(|d| d.doc_id == doc_id) {
                        self.text_maps.insert(page_id, text_map);
                    }
                }
                WorkerEvent::SearchComplete {
                    doc_id,
                    search_gen,
                    hits,
                } => {
                    if self.doc.as_ref().is_some_and(|d| d.doc_id == doc_id)
                        && search_gen == self.search_gen
                    {
                        self.search_hits = hits;
                        self.active_search_hit = 0;
                    }
                }
                WorkerEvent::SaveComplete { doc_id, path } => {
                    if let Some(doc) = &mut self.doc {
                        if doc.doc_id == doc_id {
                            doc.dirty = false;
                            doc.path = Some(path.clone());
                            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                                doc.title = name.to_string();
                            }
                            self.config.push_recent(&path);
                            self.set_toast("Saved successfully");
                        }
                    }
                }
                WorkerEvent::ExtractComplete { page_count, .. } => {
                    self.set_toast(format!("Extracted {page_count} page(s)"));
                }
                WorkerEvent::Error { context, message } => {
                    self.set_toast(format!("{context}: {message}"));
                }
            }
        }
    }

    fn save_document(&mut self, force_save_as: bool) {
        let Some(doc) = &self.doc else { return };
        let target = if !force_save_as {
            doc.path.clone()
        } else {
            None
        }
        .or_else(|| {
            rfd::FileDialog::new()
                .set_file_name(&doc.title)
                .add_filter("PDF Documents", &["pdf"])
                .save_file()
        });
        let Some(path) = target else { return };
        self.worker.send(WorkerCommand::Save {
            doc_id: doc.doc_id,
            path,
            original_bytes: doc.original_bytes.as_ref().clone(),
            merged_sources: doc.merged_sources.clone(),
            pages: doc.pages.clone(),
            annotations: doc.annotations.clone(),
            structural_dirty: doc.structural_dirty,
        });
    }

    fn delete_annot_by_id(&mut self, id: &str) {
        if let Some(doc) = &mut self.doc {
            if let Some(found) = doc.annotations.iter().find(|a| a.id == id).cloned() {
                doc.execute(EditCommand::RemoveAnnotation(found));
            }
        }
    }

    fn open_annot_editor(&mut self, id: &str) -> Task<Message> {
        let Some(doc) = &self.doc else {
            return Task::none();
        };
        let Some(ann) = doc.annotations.iter().find(|a| a.id == id) else {
            return Task::none();
        };
        let (draft, is_freetext) = match &ann.kind {
            AnnotationKind::FreeText { text: t, .. } => (t.clone(), true),
            _ => (ann.comment.clone(), false),
        };
        self.modal = ActiveModal::NoteEditor {
            annot_id: id.to_string(),
            draft,
            is_freetext,
        };
        operation::focus(NOTE_INPUT_ID)
    }

    fn request_page_render(&mut self, page_index: usize) {
        let Some(doc) = &self.doc else { return };
        let Some(page) = doc.pages.get(page_index) else {
            return;
        };
        let key = RenderRequestKey {
            doc_id: doc.doc_id,
            page_id: page.id,
            scale_q: (self.zoom * 100.0).round() as u32,
            rotation_deg: page.rotation_delta_deg,
            night_mode: self.config.night_page_mode,
            is_thumb: false,
        };
        if self.page_image_keys.get(&page.id) == Some(&key) {
            return;
        }
        self.render_gen += 1;
        self.worker.send(WorkerCommand::RenderPage {
            key,
            generation: self.render_gen,
            page_index,
            source: page.source.clone(),
            scale: self.zoom,
            rotation_delta_deg: page.rotation_delta_deg,
            night_mode: self.config.night_page_mode,
        });
    }

    fn request_thumb_render(&mut self, page_index: usize) {
        let Some(doc) = &self.doc else { return };
        let Some(page) = doc.pages.get(page_index) else {
            return;
        };
        let key = RenderRequestKey {
            doc_id: doc.doc_id,
            page_id: page.id,
            scale_q: (THUMB_SCALE * 100.0).round() as u32,
            rotation_deg: page.rotation_delta_deg,
            night_mode: self.config.night_page_mode,
            is_thumb: true,
        };
        if self.thumb_keys.get(&page.id) == Some(&key) {
            return;
        }
        self.render_gen += 1;
        self.worker.send(WorkerCommand::RenderPage {
            key,
            generation: self.render_gen,
            page_index,
            source: page.source.clone(),
            scale: THUMB_SCALE,
            rotation_delta_deg: page.rotation_delta_deg,
            night_mode: self.config.night_page_mode,
        });
    }

    fn request_initial_thumbs(&mut self) {
        let count = self.doc.as_ref().map(|d| d.pages.len()).unwrap_or(0);
        for i in 0..count.min(8) {
            self.request_thumb_render(i);
        }
    }

    fn request_text_extract(&mut self, page_index: usize) {
        let Some(doc) = &self.doc else { return };
        let Some(page) = doc.pages.get(page_index) else {
            return;
        };
        if self.text_maps.contains_key(&page.id) {
            return;
        }
        self.worker.send(WorkerCommand::ExtractText {
            doc_id: doc.doc_id,
            page_id: page.id,
            source: page.source.clone(),
        });
    }

    fn refresh_visible_pages(&mut self) {
        self.page_image_keys.clear();
        self.request_page_render(self.active_page);
        if self.active_page > 0 {
            self.request_page_render(self.active_page - 1);
        }
        if self.doc.as_ref().is_some_and(|d| self.active_page + 1 < d.pages.len()) {
            self.request_page_render(self.active_page + 1);
        }
    }

    fn trigger_search(&mut self) {
        let Some(doc) = &self.doc else { return };
        self.search_gen += 1;
        if self.search_query.trim().is_empty() {
            self.search_hits.clear();
            return;
        }
        let pages = doc
            .pages
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.source.clone()))
            .collect();
        self.worker.send(WorkerCommand::Search {
            doc_id: doc.doc_id,
            search_gen: self.search_gen,
            query: self.search_query.clone(),
            pages,
        });
    }

    fn scroll_to_page(&self, page_index: usize) -> Task<Message> {
        let Some(doc) = &self.doc else {
            return Task::none();
        };
        let y = if page_index == 0 {
            0.0
        } else {
            let mut offset = 8.0_f32;
            for (i, page) in doc.pages.iter().enumerate() {
                if i == page_index {
                    break;
                }
                offset += page.metrics().display_height_px(self.zoom) + 46.0;
            }
            offset
        };
        operation::scroll_to(VIEWPORT_SCROLL_ID, scrollable::AbsoluteOffset { x: 0.0, y })
    }

    fn clear_caches(&mut self) {
        self.page_images.clear();
        self.page_image_keys.clear();
        self.page_lru.clear();
        self.thumbs.clear();
        self.thumb_keys.clear();
        self.text_maps.clear();
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }
}
