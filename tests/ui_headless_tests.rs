use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::{Settings, Size};
use iced_test::simulator::Simulator;
use openpdfeditor::app::{App, Message};
use openpdfeditor::config::ThemeMode;
use openpdfeditor::engine::coords::{PdfPoint, PdfRect};
use openpdfeditor::model::{
    Annotation, AnnotationKind, InkColor, SidebarTab, StudyColor, Tool,
};

fn wait_for_worker(app: &mut App, timeout_ms: u64, pred: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(timeout_ms) {
        app.drain_worker_events();
        if pred(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn screenshot_dir() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/screenshots");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn save_snapshot(app: &App, name: &str) {
    let dir = screenshot_dir();
    let base = dir.join(format!("{name}.png"));
    // Remove previous image so `matches_image` writes a fresh screenshot cleanly.
    let _ = std::fs::remove_file(dir.join(format!("{name}-tiny-skia.png")));
    let _ = std::fs::remove_file(dir.join(format!("{name}-wgpu.png")));

    let theme = app.theme();
    let mut ui = Simulator::with_size(Settings::default(), Size::new(1280.0, 820.0), app.view());
    let snap = ui.snapshot(&theme).expect("snapshot should render");
    let ok = snap.matches_image(&base).expect("save screenshot PNG");
    assert!(ok, "fresh screenshot should write successfully");
}

#[test]
fn headless_ui_workflow_and_screenshots() {
    let (mut app, _) = App::boot(None);
    app.config.theme = ThemeMode::Light;
    app.config.night_page_mode = false;
    app.config.recent_files.clear();

    // 1. Verify Start Screen & capture screenshot
    {
        let mut ui = Simulator::with_size(Settings::default(), Size::new(1280.0, 820.0), app.view());
        assert!(ui.find("Open PDF").is_ok());
        assert!(ui.find("Try Sample Lecture").is_ok());
        assert!(ui.find("Blank Notebook").is_ok());

        // Click "Try Sample Lecture"
        ui.click("Try Sample Lecture").expect("click sample button");
        for msg in ui.into_messages() {
            let _ = app.update(msg);
        }
    }
    if std::env::var_os("OPE_SAVE_SCREENSHOTS").is_some() {
        let (start_app, _) = App::boot(None);
        let mut start_app = start_app;
        start_app.config.theme = ThemeMode::Light;
        start_app.config.recent_files.clear();
        save_snapshot(&start_app, "01_start_screen");
    }

    // 2. Wait for PDFium worker to open sample lecture & render page 1 + text + thumbnails
    wait_for_worker(&mut app, 6000, |a| {
        a.doc.is_some()
            && a.doc
                .as_ref()
                .and_then(|d| d.pages.first())
                .is_some_and(|p| a.page_images.contains_key(&p.id) && a.text_maps.contains_key(&p.id))
            && !a.thumbs.is_empty()
    });

    assert!(app.pdfium_error.is_none(), "PDFium error: {:?}", app.pdfium_error);
    let doc = app.doc.as_ref().expect("Sample lecture should be open");
    assert_eq!(doc.pages.len(), 3);
    assert!(!doc.outline.is_empty(), "Sample lecture should have outline bookmarks");

    // 3. Add realistic study annotations on page 1 using extracted text coordinates!
    app.zoom = 1.08;
    let _ = app.update(Message::JumpToPage(0));
    wait_for_worker(&mut app, 4000, |a| {
        a.doc
            .as_ref()
            .and_then(|d| d.pages.first())
            .is_some_and(|p| a.page_images.contains_key(&p.id))
    });

    // Trigger real PDFium text search so we highlight real lecture phrases accurately
    let _ = app.update(Message::ToggleSearch);
    let _ = app.update(Message::SearchQueryChanged("optimal substructure".into()));
    wait_for_worker(&mut app, 4000, |a| !a.search_hits.is_empty());
    let hit_quads = app.search_hits[0].quads.clone();

    let mut hl = Annotation::new(
        0,
        AnnotationKind::Highlight {
            quads: hit_quads,
            freehand_paths: Vec::new(),
        },
        StudyColor::Yellow.rgb(),
    );
    hl.quoted_text = "optimal substructure".into();
    hl.comment = "Core theorem: every subpath of a shortest path is shortest.".into();
    let _ = app.update(Message::AddAnnotation(hl));

    let _ = app.update(Message::SearchQueryChanged("triangle inequality".into()));
    wait_for_worker(&mut app, 4000, |a| {
        a.search_hits.iter().any(|h| h.snippet.to_lowercase().contains("triangle"))
    });
    if let Some(h) = app.search_hits.first() {
        let mut ul = Annotation::new(
            h.page_index,
            AnnotationKind::Underline {
                quads: h.quads.clone(),
            },
            StudyColor::Sky.stroke_rgb(),
        );
        ul.quoted_text = "Triangle inequality".into();
        ul.comment = "Key exam proof step".into();
        let _ = app.update(Message::AddAnnotation(ul));
    }

    let _ = app.update(Message::SearchQueryChanged("negative-weight cycles".into()));
    wait_for_worker(&mut app, 4000, |a| {
        a.search_hits.iter().any(|h| h.snippet.to_lowercase().contains("negative"))
    });
    if let Some(h) = app.search_hits.first() {
        let sq = Annotation::new(
            h.page_index,
            AnnotationKind::Squiggly {
                quads: h.quads.clone(),
            },
            StudyColor::Rose.stroke_rgb(),
        );
        let _ = app.update(Message::AddAnnotation(sq));
    }

    let mut note = Annotation::new(
        0,
        AnnotationKind::StickyNote {
            pos: PdfPoint::new(515.0, 668.0),
        },
        StudyColor::Mint.rgb(),
    );
    note.comment = "Check Bellman-Ford vs Dijkstra edge case (übung 7)".into();
    let _ = app.update(Message::AddAnnotation(note));

    let ink = Annotation::new(
        0,
        AnnotationKind::Ink {
            paths: vec![vec![
                PdfPoint::new(68.0, 346.0),
                PdfPoint::new(255.0, 346.0),
                PdfPoint::new(255.0, 298.0),
                PdfPoint::new(68.0, 298.0),
                PdfPoint::new(68.0, 346.0),
            ]],
        },
        InkColor::Crimson.rgb(),
    );
    let _ = app.update(Message::AddAnnotation(ink));

    let ft = Annotation::new(
        0,
        AnnotationKind::FreeText {
            rect: PdfRect::new(350.0, 298.0, 532.0, 340.0),
            text: "Remember: O((V+E) log V)!".into(),
            font_size: 11.5,
        },
        InkColor::RoyalBlue.rgb(),
    );
    let _ = app.update(Message::AddAnnotation(ft));

    let _ = app.update(Message::CloseSearch);
    let _ = app.update(Message::SetTool(Tool::Highlight));
    let _ = app.update(Message::SetSidebarTab(SidebarTab::Notes));

    // Verify Notes sidebar actually shows our annotations
    {
        let mut ui = Simulator::with_size(Settings::default(), Size::new(1280.0, 820.0), app.view());
        assert!(ui.find("Export Notes (.md)").is_ok());
        assert!(ui.find("Core theorem: every subpath of a shortest path is shortest.").is_ok());
        assert!(ui.find("Remember: O((V+E) log V)!").is_ok());
    }
    if std::env::var_os("OPE_SAVE_SCREENSHOTS").is_some() {
        save_snapshot(&app, "02_editor_light_notes");
    }

    // 4. Switch to Pages tab + Dark theme + Night Study Page Mode
    let _ = app.update(Message::SetSidebarTab(SidebarTab::Pages));
    let _ = app.update(Message::CycleTheme); // Sepia
    let _ = app.update(Message::CycleTheme); // Dark
    assert_eq!(app.config.theme, ThemeMode::Dark);
    let _ = app.update(Message::ToggleNightPageMode);
    assert!(app.config.night_page_mode);

    // Wait for night-filtered page & thumbnails to re-render
    std::thread::sleep(Duration::from_millis(600));
    app.drain_worker_events();
    if std::env::var_os("OPE_SAVE_SCREENSHOTS").is_some() {
        save_snapshot(&app, "03_editor_dark_night");
    }

    // 5. Switch to Sepia + Outline + Search open
    let _ = app.update(Message::ToggleNightPageMode);
    let _ = app.update(Message::CycleTheme); // Light
    let _ = app.update(Message::CycleTheme); // Sepia
    let _ = app.update(Message::SetSidebarTab(SidebarTab::Outline));
    let _ = app.update(Message::ToggleSearch);
    let _ = app.update(Message::SearchQueryChanged("Dijkstra".into()));
    wait_for_worker(&mut app, 4000, |a| !a.search_hits.is_empty());
    std::thread::sleep(Duration::from_millis(400));
    app.drain_worker_events();
    if std::env::var_os("OPE_SAVE_SCREENSHOTS").is_some() {
        save_snapshot(&app, "04_editor_sepia_search");
    }
}
