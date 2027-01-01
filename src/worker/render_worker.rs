use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use crate::engine::annot_reader::{read_annotations, strip_editable_annotations};
use crate::engine::exporter::{build_export_bytes, extract_selected_pages, write_atomic};
use crate::engine::pdfium_backend::{
    extract_outline, extract_page_text_map, init_pdfium, read_page_entries,
    render_blank_page_preview, render_pdf_page, search_page,
};
use crate::engine::{PageTextMap, PdfError, RenderedPage};
use crate::model::{
    Annotation, BlankPageStyle, MergedSource, OutlineItem, PageEntry, PageSource, SearchHit,
};

/// Key identifying a cached rendered bitmap.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RenderRequestKey {
    pub doc_id: u64,
    pub page_id: u64,
    pub scale_q: u32, // scale * 100 rounded
    pub rotation_deg: i32,
    pub night_mode: bool,
    pub is_thumb: bool,
}

/// Commands dispatched from the UI thread to the single dedicated PDFium worker thread.
pub enum WorkerCommand {
    OpenBytes {
        doc_id: u64,
        title: String,
        path: Option<PathBuf>,
        bytes: Vec<u8>,
    },
    LoadMergedSource {
        doc_id: u64,
        merge_doc_id: usize,
        insert_at: usize,
        bytes: Vec<u8>,
        next_page_id: u64,
    },
    RenderPage {
        key: RenderRequestKey,
        generation: u64,
        page_index: usize,
        source: PageSource,
        scale: f32,
        rotation_delta_deg: i32,
        night_mode: bool,
    },
    ExtractText {
        doc_id: u64,
        page_id: u64,
        source: PageSource,
    },
    Search {
        doc_id: u64,
        search_gen: u64,
        query: String,
        pages: Vec<(usize, PageSource)>,
    },
    Save {
        doc_id: u64,
        path: PathBuf,
        original_bytes: Vec<u8>,
        merged_sources: Vec<MergedSource>,
        pages: Vec<PageEntry>,
        annotations: Vec<Annotation>,
        structural_dirty: bool,
    },
    ExtractPages {
        path: PathBuf,
        original_bytes: Vec<u8>,
        merged_sources: Vec<MergedSource>,
        pages: Vec<PageEntry>,
        annotations: Vec<Annotation>,
        indices: Vec<usize>,
    },
    Shutdown,
}

/// Events produced by the PDFium worker thread and polled by the UI.
pub enum WorkerEvent {
    Ready,
    PdfiumUnavailable(String),
    DocumentOpened {
        doc_id: u64,
        title: String,
        path: Option<PathBuf>,
        original_bytes: Vec<u8>,
        display_bytes: Vec<u8>,
        pages: Vec<PageEntry>,
        annotations: Vec<Annotation>,
        outline: Vec<OutlineItem>,
    },
    MergedSourceLoaded {
        doc_id: u64,
        insert_at: usize,
        source: MergedSource,
        pages: Vec<PageEntry>,
    },
    PageRendered {
        key: RenderRequestKey,
        generation: u64,
        image: RenderedPage,
    },
    TextExtracted {
        doc_id: u64,
        page_id: u64,
        text_map: PageTextMap,
    },
    SearchComplete {
        doc_id: u64,
        search_gen: u64,
        hits: Vec<SearchHit>,
    },
    SaveComplete {
        doc_id: u64,
        path: PathBuf,
    },
    ExtractComplete {
        path: PathBuf,
        page_count: usize,
    },
    Error {
        context: String,
        message: String,
    },
}

/// Handle to the background PDFium worker thread (PDFium never crosses thread boundaries).
pub struct PdfWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerEvent>,
    handle: Option<JoinHandle<()>>,
}

impl PdfWorker {
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();

        let handle = thread::Builder::new()
            .name("pdfium-worker".into())
            .spawn(move || worker_loop(cmd_rx, evt_tx))
            .expect("Failed to spawn PDFium worker thread");

        Self {
            tx: cmd_tx,
            rx: evt_rx,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: WorkerCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for PdfWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerCommand::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct ActiveBytes {
    doc_id: u64,
    display_bytes: Vec<u8>,
    merged_display_bytes: HashMap<usize, Vec<u8>>,
}

fn worker_loop(rx: Receiver<WorkerCommand>, tx: Sender<WorkerEvent>) {
    let pdfium = match init_pdfium() {
        Ok(p) => {
            let _ = tx.send(WorkerEvent::Ready);
            p
        }
        Err(e) => {
            let _ = tx.send(WorkerEvent::PdfiumUnavailable(e.to_string()));
            // Keep consuming shutdown gracefully.
            while let Ok(cmd) = rx.recv() {
                if matches!(cmd, WorkerCommand::Shutdown) {
                    return;
                }
                let _ = tx.send(WorkerEvent::PdfiumUnavailable(e.to_string()));
            }
            return;
        }
    };

    let mut active: Option<ActiveBytes> = None;

    while let Ok(cmd) = rx.recv() {
        // Coalesce burst render requests: drain pending commands so stale zooms skip immediately.
        let mut queue = vec![cmd];
        while let Ok(next) = rx.try_recv() {
            if matches!(next, WorkerCommand::Shutdown) {
                return;
            }
            queue.push(next);
        }

        // Track latest generation per (doc_id, page_id, is_thumb)
        let mut latest_gen: HashMap<(u64, u64, bool), u64> = HashMap::new();
        for c in &queue {
            if let WorkerCommand::RenderPage { key, generation, .. } = c {
                let slot = (key.doc_id, key.page_id, key.is_thumb);
                latest_gen
                    .entry(slot)
                    .and_modify(|g| *g = (*g).max(*generation))
                    .or_insert(*generation);
            }
        }

        for cmd in queue {
            match cmd {
                WorkerCommand::Shutdown => return,
                WorkerCommand::OpenBytes {
                    doc_id,
                    title,
                    path,
                    bytes,
                } => {
                    let annotations = read_annotations(&bytes);
                    let display_bytes = strip_editable_annotations(&bytes);
                    match pdfium.load_pdf_from_byte_vec(display_bytes.clone(), None) {
                        Ok(doc) => {
                            let pages = read_page_entries(&doc, 1, None);
                            let outline = extract_outline(&doc);
                            active = Some(ActiveBytes {
                                doc_id,
                                display_bytes: display_bytes.clone(),
                                merged_display_bytes: HashMap::new(),
                            });
                            let _ = tx.send(WorkerEvent::DocumentOpened {
                                doc_id,
                                title,
                                path,
                                original_bytes: bytes,
                                display_bytes,
                                pages,
                                annotations,
                                outline,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Error {
                                context: "Open PDF".into(),
                                message: format!("Could not open PDF: {e}"),
                            });
                        }
                    }
                }
                WorkerCommand::LoadMergedSource {
                    doc_id,
                    merge_doc_id,
                    insert_at,
                    bytes,
                    next_page_id,
                } => {
                    let display_bytes = strip_editable_annotations(&bytes);
                    match pdfium.load_pdf_from_byte_vec(display_bytes.clone(), None) {
                        Ok(doc) => {
                            let pages = read_page_entries(&doc, next_page_id, Some(merge_doc_id));
                            if let Some(ref mut act) = active {
                                if act.doc_id == doc_id {
                                    act.merged_display_bytes
                                        .insert(merge_doc_id, display_bytes.clone());
                                }
                            }
                            let _ = tx.send(WorkerEvent::MergedSourceLoaded {
                                doc_id,
                                insert_at,
                                source: MergedSource {
                                    id: merge_doc_id,
                                    bytes: std::sync::Arc::new(bytes),
                                    display_bytes: std::sync::Arc::new(display_bytes),
                                },
                                pages,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Error {
                                context: "Merge PDF".into(),
                                message: format!("Could not load merged PDF: {e}"),
                            });
                        }
                    }
                }
                WorkerCommand::RenderPage {
                    key,
                    generation,
                    page_index: _,
                    source,
                    scale,
                    rotation_delta_deg,
                    night_mode,
                } => {
                    let slot = (key.doc_id, key.page_id, key.is_thumb);
                    if latest_gen.get(&slot).is_some_and(|&g| generation < g) {
                        continue;
                    }
                    let Some(ref act) = active else { continue };
                    if act.doc_id != key.doc_id {
                        continue;
                    }

                    let rendered = match source {
                        PageSource::Original(orig_idx) => pdfium
                            .load_pdf_from_byte_vec(act.display_bytes.clone(), None)
                            .map_err(|e| PdfError::Pdfium(e.to_string()))
                            .and_then(|d| {
                                render_pdf_page(&d, orig_idx, scale, rotation_delta_deg, night_mode)
                            }),
                        PageSource::Merged {
                            doc_id: mid,
                            page_index: mp,
                        } => match act.merged_display_bytes.get(&mid) {
                            Some(mbytes) => pdfium
                                .load_pdf_from_byte_vec(mbytes.clone(), None)
                                .map_err(|e| PdfError::Pdfium(e.to_string()))
                                .and_then(|d| {
                                    render_pdf_page(&d, mp, scale, rotation_delta_deg, night_mode)
                                }),
                            None => Err(PdfError::Structure("Missing merged PDF bytes".into())),
                        },
                        PageSource::Blank {
                            style,
                            width_pt,
                            height_pt,
                        } => render_blank_page_preview(
                            &pdfium,
                            style,
                            width_pt,
                            height_pt,
                            scale,
                            rotation_delta_deg,
                            night_mode,
                        ),
                    };

                    if let Ok(image) = rendered {
                        let _ = tx.send(WorkerEvent::PageRendered {
                            key,
                            generation,
                            image,
                        });
                    }
                }
                WorkerCommand::ExtractText {
                    doc_id,
                    page_id,
                    source,
                } => {
                    let Some(ref act) = active else { continue };
                    if act.doc_id != doc_id {
                        continue;
                    }
                    let map = match source {
                        PageSource::Original(orig_idx) => pdfium
                            .load_pdf_from_byte_vec(act.display_bytes.clone(), None)
                            .ok()
                            .and_then(|d| extract_page_text_map(&d, orig_idx).ok())
                            .unwrap_or_default(),
                        PageSource::Merged {
                            doc_id: mid,
                            page_index: mp,
                        } => act
                            .merged_display_bytes
                            .get(&mid)
                            .and_then(|mb| pdfium.load_pdf_from_byte_vec(mb.clone(), None).ok())
                            .and_then(|d| extract_page_text_map(&d, mp).ok())
                            .unwrap_or_default(),
                        PageSource::Blank { .. } => PageTextMap::default(),
                    };
                    let _ = tx.send(WorkerEvent::TextExtracted {
                        doc_id,
                        page_id,
                        text_map: map,
                    });
                }
                WorkerCommand::Search {
                    doc_id,
                    search_gen,
                    query,
                    pages,
                } => {
                    let Some(ref act) = active else { continue };
                    if act.doc_id != doc_id {
                        continue;
                    }
                    let mut all_hits = Vec::new();
                    let main_doc = pdfium
                        .load_pdf_from_byte_vec(act.display_bytes.clone(), None)
                        .ok();
                    for (display_idx, source) in pages {
                        match source {
                            PageSource::Original(orig_idx) => {
                                if let Some(ref d) = main_doc {
                                    if let Ok(mut hits) = search_page(d, orig_idx, &query) {
                                        for h in &mut hits {
                                            h.page_index = display_idx;
                                        }
                                        all_hits.extend(hits);
                                    }
                                }
                            }
                            PageSource::Merged {
                                doc_id: mid,
                                page_index: mp,
                            } => {
                                if let Some(mb) = act.merged_display_bytes.get(&mid) {
                                    if let Ok(d) = pdfium.load_pdf_from_byte_vec(mb.clone(), None) {
                                        if let Ok(mut hits) = search_page(&d, mp, &query) {
                                            for h in &mut hits {
                                                h.page_index = display_idx;
                                            }
                                            all_hits.extend(hits);
                                        }
                                    }
                                }
                            }
                            PageSource::Blank { .. } => {}
                        }
                    }
                    let _ = tx.send(WorkerEvent::SearchComplete {
                        doc_id,
                        search_gen,
                        hits: all_hits,
                    });
                }
                WorkerCommand::Save {
                    doc_id,
                    path,
                    original_bytes,
                    merged_sources,
                    pages,
                    annotations,
                    structural_dirty,
                } => {
                    let res = build_export_bytes(
                        Some(&pdfium),
                        &original_bytes,
                        &merged_sources,
                        &pages,
                        &annotations,
                        structural_dirty,
                    )
                    .and_then(|bytes| write_atomic(&path, &bytes));

                    match res {
                        Ok(()) => {
                            let _ = tx.send(WorkerEvent::SaveComplete { doc_id, path });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Error {
                                context: "Save PDF".into(),
                                message: e.to_string(),
                            });
                        }
                    }
                }
                WorkerCommand::ExtractPages {
                    path,
                    original_bytes,
                    merged_sources,
                    pages,
                    annotations,
                    indices,
                } => {
                    let dummy = crate::model::DocumentState::new(
                        0,
                        String::new(),
                        None,
                        original_bytes,
                        Vec::new(),
                        pages,
                        annotations,
                        Vec::new(),
                    );
                    let mut dummy = dummy;
                    dummy.merged_sources = merged_sources;
                    let count = indices.len();
                    let res = extract_selected_pages(&pdfium, &dummy, &indices)
                        .and_then(|bytes| write_atomic(&path, &bytes));
                    match res {
                        Ok(()) => {
                            let _ = tx.send(WorkerEvent::ExtractComplete {
                                path,
                                page_count: count,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Error {
                                context: "Extract Page".into(),
                                message: e.to_string(),
                            });
                        }
                    }
                }
            }
        }
    }
}

/// Convenience helper for blank page creation matching A4 defaults.
pub fn default_blank_page(page_id: u64, style: BlankPageStyle, width_pt: f32, height_pt: f32) -> PageEntry {
    PageEntry {
        id: page_id,
        source: PageSource::Blank {
            style,
            width_pt,
            height_pt,
        },
        width_pt,
        height_pt,
        rotation_delta_deg: 0,
        base_rotation_deg: 0,
    }
}
