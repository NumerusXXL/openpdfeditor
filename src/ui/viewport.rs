use std::collections::HashMap;
use std::time::Instant;

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke, LineCap, LineJoin, Text};
use iced::widget::{button, column, container, image, row, scrollable, sensor, space, stack, text, tooltip};
use iced::{Alignment, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::app::Message;
use crate::engine::coords::{
    pdf_rect_to_screen, pdf_to_screen, screen_to_pdf, PageMetrics, PdfPoint, PdfRect, ScreenPoint,
};
use crate::engine::PageTextMap;
use crate::model::{
    Annotation, AnnotationKind, DocumentState, SearchHit, ShapeKind, StudyColor, Tool,
    ToolSettings,
};
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

pub const VIEWPORT_SCROLL_ID: &str = "ope-doc-viewport";

/// Live text selection owned by the user across a page.
#[derive(Debug, Clone)]
pub struct TextSelection {
    pub page_index: usize,
    pub text: String,
    pub quads: Vec<PdfRect>,
}

/// Interactive Canvas state per page (kept lightweight inside Iced's canvas state map).
#[derive(Default)]
pub struct PageOverlayState {
    dragging: bool,
    drag_start: Option<PdfPoint>,
    drag_current: Option<PdfPoint>,
    freehand_pts: Vec<PdfPoint>,
    live_quads: Vec<PdfRect>,
    eraser_cursor: Option<ScreenPoint>,
    last_click: Option<(Instant, PdfPoint, String)>,
}

struct PageOverlayProgram<'a> {
    page_index: usize,
    metrics: PageMetrics,
    scale: f32,
    settings: &'a ToolSettings,
    annotations: Vec<&'a Annotation>,
    selected_annot_id: Option<&'a str>,
    text_map: Option<&'a PageTextMap>,
    active_selection: Option<&'a TextSelection>,
    search_hits: Vec<(&'a SearchHit, bool)>,
    accent: Color,
    night_page_mode: bool,
}

impl<'a> canvas::Program<Message, Theme, Renderer> for PageOverlayProgram<'a> {
    type State = PageOverlayState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let Event::Mouse(mouse_event) = event else {
            return None;
        };

        let to_pdf = |pos: Point| {
            screen_to_pdf(ScreenPoint::new(pos.x, pos.y), self.metrics, self.scale)
        };

        match mouse_event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let pos = cursor.position_in(bounds)?;
                let pdf_pt = to_pdf(pos);
                state.dragging = true;
                state.drag_start = Some(pdf_pt);
                state.drag_current = Some(pdf_pt);
                state.live_quads.clear();
                state.freehand_pts.clear();

                match self.settings.active_tool {
                    Tool::StickyNote => {
                        state.dragging = false;
                        let ann = Annotation::new(
                            self.page_index,
                            AnnotationKind::StickyNote { pos: pdf_pt },
                            self.settings.study_color.rgb(),
                        );
                        Some(
                            canvas::Action::publish(Message::AddAnnotationAndEdit(ann))
                                .and_capture(),
                        )
                    }
                    Tool::Text => {
                        state.dragging = false;
                        let rect = PdfRect::new(
                            pdf_pt.x,
                            (pdf_pt.y - 42.0).max(8.0),
                            (pdf_pt.x + 190.0).min(self.metrics.width_pt - 8.0),
                            pdf_pt.y,
                        );
                        let ann = Annotation::new(
                            self.page_index,
                            AnnotationKind::FreeText {
                                rect,
                                text: String::new(),
                                font_size: self.settings.text_size,
                            },
                            self.settings.ink_color.rgb(),
                        );
                        Some(
                            canvas::Action::publish(Message::AddAnnotationAndEdit(ann))
                                .and_capture(),
                        )
                    }
                    Tool::Pen => {
                        state.freehand_pts.push(pdf_pt);
                        Some(canvas::Action::request_redraw().and_capture())
                    }
                    Tool::Highlight if self.settings.freehand_highlight => {
                        state.freehand_pts.push(pdf_pt);
                        Some(canvas::Action::request_redraw().and_capture())
                    }
                    Tool::Eraser => {
                        state.eraser_cursor = Some(ScreenPoint::new(pos.x, pos.y));
                        Some(
                            canvas::Action::publish(Message::EraseAt {
                                page_index: self.page_index,
                                point: pdf_pt,
                            })
                            .and_capture(),
                        )
                    }
                    Tool::Select => {
                        // Hit-test existing annotations (top-most first).
                        let tol = 5.0 / self.scale.max(0.25);
                        if let Some(hit) = self
                            .annotations
                            .iter()
                            .rev()
                            .find(|a| a.hit_test(pdf_pt, tol))
                        {
                            let id = hit.id.clone();
                            let is_double = state.last_click.as_ref().is_some_and(|(t, prev_pt, prev_id)| {
                                t.elapsed().as_millis() < 420
                                    && prev_id == &id
                                    && prev_pt.distance(pdf_pt) < 8.0
                            });
                            state.last_click = Some((Instant::now(), pdf_pt, id.clone()));
                            state.dragging = false;
                            if is_double {
                                return Some(
                                    canvas::Action::publish(Message::OpenAnnotationEditor(id))
                                        .and_capture(),
                                );
                            }
                            return Some(
                                canvas::Action::publish(Message::SelectAnnotation(Some(id)))
                                    .and_capture(),
                            );
                        }
                        // No annotation hit: begin potential text selection.
                        Some(canvas::Action::request_redraw().and_capture())
                    }
                    _ => Some(canvas::Action::request_redraw().and_capture()),
                }
            }
            mouse::Event::CursorMoved { .. } => {
                if self.settings.active_tool == Tool::Eraser {
                    state.eraser_cursor = cursor
                        .position_in(bounds)
                        .map(|p| ScreenPoint::new(p.x, p.y));
                    if state.dragging {
                        if let Some(pos) = cursor.position_in(bounds) {
                            return Some(
                                canvas::Action::publish(Message::EraseAt {
                                    page_index: self.page_index,
                                    point: to_pdf(pos),
                                })
                                .and_capture(),
                            );
                        }
                    }
                    return Some(canvas::Action::request_redraw());
                }

                if !state.dragging {
                    return None;
                }
                let pos = cursor.position_in(bounds).or_else(|| {
                    cursor.position().map(|p| {
                        Point::new(
                            (p.x - bounds.x).clamp(0.0, bounds.width),
                            (p.y - bounds.y).clamp(0.0, bounds.height),
                        )
                    })
                })?;
                let pdf_pt = to_pdf(pos);
                state.drag_current = Some(pdf_pt);

                match self.settings.active_tool {
                    Tool::Pen => {
                        let should_push = state
                            .freehand_pts
                            .last()
                            .is_none_or(|last| last.distance(pdf_pt) >= 1.8);
                        if should_push {
                            state.freehand_pts.push(pdf_pt);
                        }
                    }
                    Tool::Highlight if self.settings.freehand_highlight => {
                        let should_push = state
                            .freehand_pts
                            .last()
                            .is_none_or(|last| last.distance(pdf_pt) >= 2.2);
                        if should_push {
                            state.freehand_pts.push(pdf_pt);
                        }
                    }
                    Tool::Select
                    | Tool::Highlight
                    | Tool::Underline
                    | Tool::Squiggly
                    | Tool::StrikeOut => {
                        if let (Some(start), Some(tm)) = (state.drag_start, self.text_map) {
                            let (_t, quads) = tm.select_range(start, pdf_pt);
                            state.live_quads = quads;
                        }
                    }
                    Tool::Shape => {}
                    _ => {}
                }
                Some(canvas::Action::request_redraw().and_capture())
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                if !state.dragging {
                    return None;
                }
                state.dragging = false;
                let start = state.drag_start.take();
                let end = state.drag_current.take();
                let pts = std::mem::take(&mut state.freehand_pts);
                let live_quads = std::mem::take(&mut state.live_quads);

                match self.settings.active_tool {
                    Tool::Pen => {
                        if !pts.is_empty() {
                            let mut ann = Annotation::new(
                                self.page_index,
                                AnnotationKind::Ink { paths: vec![pts] },
                                self.settings.ink_color.rgb(),
                            );
                            ann.stroke_width = self.settings.stroke_width;
                            return Some(canvas::Action::publish(Message::AddAnnotation(ann)));
                        }
                    }
                    Tool::Highlight if self.settings.freehand_highlight => {
                        if !pts.is_empty() {
                            let mut ann = Annotation::new(
                                self.page_index,
                                AnnotationKind::Highlight {
                                    quads: Vec::new(),
                                    freehand_paths: vec![pts],
                                },
                                self.settings.study_color.rgb(),
                            );
                            ann.stroke_width = self.settings.stroke_width.max(10.0);
                            ann.opacity = 0.36;
                            return Some(canvas::Action::publish(Message::AddAnnotation(ann)));
                        }
                    }
                    Tool::Highlight | Tool::Underline | Tool::Squiggly | Tool::StrikeOut => {
                        let (Some(s), Some(e)) = (start, end) else {
                            return Some(canvas::Action::request_redraw());
                        };
                        if s.distance(e) < 4.0 {
                            return Some(canvas::Action::request_redraw());
                        }
                        let (quoted, mut quads) = match self.text_map {
                            Some(tm) => tm.select_range(s, e),
                            None => (String::new(), live_quads),
                        };
                        // Fallback to a thin box drag if the page has no text layer (e.g. scanned slide!).
                        if quads.is_empty() && self.settings.active_tool == Tool::Highlight {
                            quads.push(PdfRect::from_points(s, e));
                        }
                        if !quads.is_empty() {
                            let (kind, color) = match self.settings.active_tool {
                                Tool::Highlight => (
                                    AnnotationKind::Highlight {
                                        quads,
                                        freehand_paths: Vec::new(),
                                    },
                                    self.settings.study_color.rgb(),
                                ),
                                Tool::Underline => (
                                    AnnotationKind::Underline { quads },
                                    self.settings.study_color.stroke_rgb(),
                                ),
                                Tool::Squiggly => (
                                    AnnotationKind::Squiggly { quads },
                                    self.settings.study_color.stroke_rgb(),
                                ),
                                _ => (
                                    AnnotationKind::StrikeOut { quads },
                                    self.settings.study_color.stroke_rgb(),
                                ),
                            };
                            let mut ann = Annotation::new(self.page_index, kind, color);
                            ann.quoted_text = quoted;
                            return Some(canvas::Action::publish(Message::AddAnnotation(ann)));
                        }
                    }
                    Tool::Shape => {
                        if let (Some(s), Some(e)) = (start, end) {
                            if s.distance(e) > 5.0 {
                                let mut ann = Annotation::new(
                                    self.page_index,
                                    AnnotationKind::Shape {
                                        kind: self.settings.shape_kind,
                                        start: s,
                                        end: e,
                                    },
                                    self.settings.ink_color.rgb(),
                                );
                                ann.stroke_width = self.settings.stroke_width;
                                return Some(canvas::Action::publish(Message::AddAnnotation(ann)));
                            }
                        }
                    }
                    Tool::Select => {
                        if let (Some(s), Some(e)) = (start, end) {
                            if s.distance(e) > 5.0 {
                                if let Some(tm) = self.text_map {
                                    let (txt, quads) = tm.select_range(s, e);
                                    if !quads.is_empty() {
                                        return Some(canvas::Action::publish(
                                            Message::SetTextSelection(Some(TextSelection {
                                                page_index: self.page_index,
                                                text: txt,
                                                quads,
                                            })),
                                        ));
                                    }
                                }
                            }
                        }
                        return Some(canvas::Action::publish(Message::ClearSelection));
                    }
                    _ => {}
                }
                Some(canvas::Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());

        // 1. Search hit highlights
        for (hit, is_active) in &self.search_hits {
            let fill = if *is_active {
                Color::from_rgba(0.976, 0.451, 0.086, 0.42)
            } else {
                Color::from_rgba(0.984, 0.800, 0.082, 0.30)
            };
            for &q in &hit.quads {
                let sr = pdf_rect_to_screen(q, self.metrics, self.scale);
                let rr = Path::rounded_rectangle(
                    Point::new(sr.x - 1.0, sr.y - 1.0),
                    Size::new(sr.width + 2.0, sr.height + 2.0),
                    2.0.into(),
                );
                frame.fill(&rr, fill);
                if *is_active {
                    frame.stroke(
                        &rr,
                        Stroke::default()
                            .with_color(Color::from_rgb(0.918, 0.345, 0.047))
                            .with_width(1.4),
                    );
                }
            }
        }

        // 2. Existing annotations
        for ann in &self.annotations {
            let is_selected = self.selected_annot_id == Some(ann.id.as_str());
            draw_annotation(
                &mut frame,
                ann,
                self.metrics,
                self.scale,
                is_selected,
                self.accent,
                self.night_page_mode,
            );
        }

        // 3. Committed text selection in Select mode
        if let Some(sel) = self.active_selection {
            if sel.page_index == self.page_index {
                let fill = Color { a: 0.24, ..self.accent };
                for &q in &sel.quads {
                    let sr = pdf_rect_to_screen(q, self.metrics, self.scale);
                    frame.fill_rectangle(
                        Point::new(sr.x, sr.y),
                        Size::new(sr.width, sr.height),
                        fill,
                    );
                }
            }
        }

        // 4. Live drag preview
        if state.dragging {
            match self.settings.active_tool {
                Tool::Pen if state.freehand_pts.len() >= 2 => {
                    draw_polyline(
                        &mut frame,
                        &state.freehand_pts,
                        self.metrics,
                        self.scale,
                        self.settings.ink_color.rgb().to_iced(),
                        self.settings.stroke_width * self.scale,
                    );
                }
                Tool::Highlight if self.settings.freehand_highlight && state.freehand_pts.len() >= 2 => {
                    draw_polyline(
                        &mut frame,
                        &state.freehand_pts,
                        self.metrics,
                        self.scale,
                        self.settings.study_color.rgb().to_iced_alpha(0.38),
                        self.settings.stroke_width.max(10.0) * self.scale,
                    );
                }
                Tool::Select | Tool::Highlight | Tool::Underline | Tool::Squiggly | Tool::StrikeOut => {
                    let color = match self.settings.active_tool {
                        Tool::Select => Color { a: 0.24, ..self.accent },
                        Tool::Highlight => self.settings.study_color.rgb().to_iced_alpha(0.40),
                        _ => self.settings.study_color.stroke_rgb().to_iced(),
                    };
                    for &q in &state.live_quads {
                        let sr = pdf_rect_to_screen(q, self.metrics, self.scale);
                        match self.settings.active_tool {
                            Tool::Underline => {
                                let p = Path::line(
                                    Point::new(sr.x, sr.y + sr.height),
                                    Point::new(sr.x + sr.width, sr.y + sr.height),
                                );
                                frame.stroke(&p, Stroke::default().with_color(color).with_width(1.8));
                            }
                            Tool::Squiggly => {
                                draw_squiggly(&mut frame, sr.x, sr.x + sr.width, sr.y + sr.height, color, 1.5);
                            }
                            Tool::StrikeOut => {
                                let y = sr.y + sr.height * 0.52;
                                let p = Path::line(Point::new(sr.x, y), Point::new(sr.x + sr.width, y));
                                frame.stroke(&p, Stroke::default().with_color(color).with_width(1.8));
                            }
                            _ => {
                                let rr = Path::rounded_rectangle(
                                    Point::new(sr.x, sr.y - 1.0),
                                    Size::new(sr.width, sr.height + 2.0),
                                    2.0.into(),
                                );
                                frame.fill(&rr, color);
                            }
                        }
                    }
                    // Box fallback preview when dragging highlight on a non-text area
                    if state.live_quads.is_empty() && self.settings.active_tool == Tool::Highlight {
                        if let (Some(s), Some(e)) = (state.drag_start, state.drag_current) {
                            let sr = pdf_rect_to_screen(PdfRect::from_points(s, e), self.metrics, self.scale);
                            frame.fill_rectangle(
                                Point::new(sr.x, sr.y),
                                Size::new(sr.width, sr.height),
                                color,
                            );
                        }
                    }
                }
                Tool::Shape => {
                    if let (Some(s), Some(e)) = (state.drag_start, state.drag_current) {
                        draw_shape(
                            &mut frame,
                            self.settings.shape_kind,
                            s,
                            e,
                            self.metrics,
                            self.scale,
                            self.settings.ink_color.rgb().to_iced(),
                            self.settings.stroke_width * self.scale,
                        );
                    }
                }
                _ => {}
            }
        }

        // 5. Eraser hover indicator ring
        if self.settings.active_tool == Tool::Eraser {
            if let Some(ec) = state.eraser_cursor {
                let circle = Path::circle(Point::new(ec.x, ec.y), 9.0);
                frame.stroke(
                    &circle,
                    Stroke::default()
                        .with_color(Color::from_rgba(0.86, 0.15, 0.15, 0.78))
                        .with_width(1.5),
                );
            }
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if !cursor.is_over(bounds) {
            return mouse::Interaction::default();
        }
        match self.settings.active_tool {
            Tool::Select => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let pt = screen_to_pdf(ScreenPoint::new(pos.x, pos.y), self.metrics, self.scale);
                    let tol = 5.0 / self.scale.max(0.25);
                    if self.annotations.iter().any(|a| a.hit_test(pt, tol)) {
                        return mouse::Interaction::Pointer;
                    }
                }
                mouse::Interaction::Text
            }
            Tool::Highlight | Tool::Underline | Tool::Squiggly | Tool::StrikeOut => {
                if self.settings.freehand_highlight && self.settings.active_tool == Tool::Highlight {
                    mouse::Interaction::Crosshair
                } else {
                    mouse::Interaction::Text
                }
            }
            Tool::Pen | Tool::Shape | Tool::StickyNote => mouse::Interaction::Crosshair,
            Tool::Text => mouse::Interaction::Text,
            Tool::Eraser => {
                if state.dragging {
                    mouse::Interaction::Grabbing
                } else {
                    mouse::Interaction::Pointer
                }
            }
        }
    }
}

fn draw_annotation(
    frame: &mut Frame,
    ann: &Annotation,
    metrics: PageMetrics,
    scale: f32,
    selected: bool,
    accent: Color,
    night_page_mode: bool,
) {
    match &ann.kind {
        AnnotationKind::Highlight {
            quads,
            freehand_paths,
        } => {
            let fill = ann.color.to_iced_alpha(ann.opacity.clamp(0.18, 0.55));
            for &q in quads {
                let sr = pdf_rect_to_screen(q, metrics, scale);
                let rr = Path::rounded_rectangle(
                    Point::new(sr.x, sr.y - 1.0),
                    Size::new(sr.width, sr.height + 2.0),
                    2.0.into(),
                );
                frame.fill(&rr, fill);
            }
            for path in freehand_paths {
                draw_polyline(
                    frame,
                    path,
                    metrics,
                    scale,
                    ann.color.to_iced_alpha(ann.opacity.clamp(0.18, 0.52)),
                    ann.stroke_width * scale,
                );
            }
        }
        AnnotationKind::Underline { quads } => {
            let col = ann.color.to_iced();
            let lw = (ann.stroke_width * scale).max(1.4);
            for &q in quads {
                let sr = pdf_rect_to_screen(q, metrics, scale);
                let y = sr.y + sr.height;
                let line = Path::line(Point::new(sr.x, y), Point::new(sr.x + sr.width, y));
                frame.stroke(
                    &line,
                    Stroke::default()
                        .with_color(col)
                        .with_width(lw)
                        .with_line_cap(LineCap::Round),
                );
            }
        }
        AnnotationKind::Squiggly { quads } => {
            let col = ann.color.to_iced();
            let lw = (ann.stroke_width * scale * 0.85).max(1.2);
            for &q in quads {
                let sr = pdf_rect_to_screen(q, metrics, scale);
                draw_squiggly(frame, sr.x, sr.x + sr.width, sr.y + sr.height, col, lw);
            }
        }
        AnnotationKind::StrikeOut { quads } => {
            let col = ann.color.to_iced();
            let lw = (ann.stroke_width * scale).max(1.4);
            for &q in quads {
                let sr = pdf_rect_to_screen(q, metrics, scale);
                let y = sr.y + sr.height * 0.52;
                let line = Path::line(Point::new(sr.x, y), Point::new(sr.x + sr.width, y));
                frame.stroke(
                    &line,
                    Stroke::default()
                        .with_color(col)
                        .with_width(lw)
                        .with_line_cap(LineCap::Round),
                );
            }
        }
        AnnotationKind::StickyNote { pos } => {
            let sp = pdf_to_screen(*pos, metrics, scale);
            let s = (22.0 * scale).clamp(18.0, 30.0);
            // Soft shadow
            let shadow = Path::rounded_rectangle(
                Point::new(sp.x + 1.0, sp.y + 2.0),
                Size::new(s, s),
                5.0.into(),
            );
            frame.fill(&shadow, Color::from_rgba(0.0, 0.0, 0.0, 0.18));
            // Note badge
            let badge = Path::rounded_rectangle(Point::new(sp.x, sp.y), Size::new(s, s), 5.0.into());
            frame.fill(&badge, ann.color.to_iced());
            frame.stroke(
                &badge,
                Stroke::default()
                    .with_color(Color::from_rgb(
                        ann.color.r * 0.58,
                        ann.color.g * 0.58,
                        ann.color.b * 0.58,
                    ))
                    .with_width(1.2),
            );
            // Three crisp mini text lines inside the pin
            let line_col = Color::from_rgba(0.10, 0.12, 0.16, 0.72);
            for (i, w_frac) in [0.58_f32, 0.58, 0.36].iter().enumerate() {
                let y = sp.y + s * (0.30 + i as f32 * 0.21);
                let l = Path::line(
                    Point::new(sp.x + s * 0.21, y),
                    Point::new(sp.x + s * (0.21 + w_frac), y),
                );
                frame.stroke(
                    &l,
                    Stroke::default()
                        .with_color(line_col)
                        .with_width((1.4 * scale).clamp(1.2, 2.0))
                        .with_line_cap(LineCap::Round),
                );
            }
        }
        AnnotationKind::Ink { paths } => {
            let col = ann.color.to_iced_alpha(ann.opacity);
            let lw = (ann.stroke_width * scale).max(1.2);
            for path in paths {
                draw_polyline(frame, path, metrics, scale, col, lw);
            }
        }
        AnnotationKind::FreeText {
            rect,
            text: content,
            font_size,
        } => {
            let sr = pdf_rect_to_screen(*rect, metrics, scale);
            let card = Path::rounded_rectangle(
                Point::new(sr.x, sr.y),
                Size::new(sr.width.max(40.0), sr.height.max(24.0)),
                4.0.into(),
            );
            let (card_bg, text_color, border_color) = if night_page_mode {
                let c = ann.color.to_iced();
                let soft_text = Color::from_rgb(
                    0.55 + c.r * 0.45,
                    0.55 + c.g * 0.45,
                    0.55 + c.b * 0.45,
                );
                (
                    Color::from_rgba(0.16, 0.18, 0.22, 0.94),
                    soft_text,
                    Color { a: 0.65, ..soft_text },
                )
            } else {
                (
                    Color::from_rgba(1.0, 0.992, 0.945, 0.92),
                    ann.color.to_iced(),
                    ann.color.to_iced_alpha(0.65),
                )
            };
            frame.fill(&card, card_bg);
            frame.stroke(
                &card,
                Stroke::default()
                    .with_color(border_color)
                    .with_width(1.0),
            );
            let shown = if content.trim().is_empty() {
                "Double-click to edit"
            } else {
                content.as_str()
            };
            frame.fill_text(Text {
                content: shown.to_string(),
                position: Point::new(sr.x + 6.0, sr.y + 5.0),
                color: text_color,
                size: (font_size * scale).max(9.0).into(),
                max_width: (sr.width - 12.0).max(20.0),
                ..Default::default()
            });
        }
        AnnotationKind::Shape { kind, start, end } => {
            draw_shape(
                frame,
                *kind,
                *start,
                *end,
                metrics,
                scale,
                ann.color.to_iced(),
                (ann.stroke_width * scale).max(1.4),
            );
        }
    }

    if selected {
        let br = pdf_rect_to_screen(ann.bounds().expanded(3.0), metrics, scale);
        let box_path = Path::rounded_rectangle(
            Point::new(br.x - 2.0, br.y - 2.0),
            Size::new(br.width + 4.0, br.height + 4.0),
            3.0.into(),
        );
        frame.stroke(
            &box_path,
            Stroke::default().with_color(accent).with_width(1.6),
        );
    }
}

fn draw_polyline(
    frame: &mut Frame,
    pts: &[PdfPoint],
    metrics: PageMetrics,
    scale: f32,
    color: Color,
    width: f32,
) {
    if pts.is_empty() {
        return;
    }
    let path = Path::new(|b| {
        let p0 = pdf_to_screen(pts[0], metrics, scale);
        b.move_to(Point::new(p0.x, p0.y));
        if pts.len() == 1 {
            b.line_to(Point::new(p0.x + 0.4, p0.y));
        } else {
            for p in &pts[1..] {
                let sp = pdf_to_screen(*p, metrics, scale);
                b.line_to(Point::new(sp.x, sp.y));
            }
        }
    });
    frame.stroke(
        &path,
        Stroke::default()
            .with_color(color)
            .with_width(width.max(1.0))
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    );
}

fn draw_squiggly(frame: &mut Frame, x0: f32, x1: f32, base_y: f32, color: Color, width: f32) {
    let step = 3.2_f32;
    let amp = 1.6_f32;
    let path = Path::new(|b| {
        let mut x = x0;
        let mut up = true;
        b.move_to(Point::new(x, base_y));
        while x < x1 {
            x = (x + step).min(x1);
            let yy = if up { base_y - amp } else { base_y + amp };
            up = !up;
            b.line_to(Point::new(x, yy));
        }
    });
    frame.stroke(
        &path,
        Stroke::default()
            .with_color(color)
            .with_width(width)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_shape(
    frame: &mut Frame,
    kind: ShapeKind,
    start: PdfPoint,
    end: PdfPoint,
    metrics: PageMetrics,
    scale: f32,
    color: Color,
    width: f32,
) {
    let s = pdf_to_screen(start, metrics, scale);
    let e = pdf_to_screen(end, metrics, scale);
    let stroke = Stroke::default()
        .with_color(color)
        .with_width(width.max(1.2))
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round);

    match kind {
        ShapeKind::Rect => {
            let x = s.x.min(e.x);
            let y = s.y.min(e.y);
            let w = (e.x - s.x).abs();
            let h = (e.y - s.y).abs();
            let rr = Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), 3.0.into());
            frame.stroke(&rr, stroke);
        }
        ShapeKind::Line | ShapeKind::Arrow => {
            let line = Path::line(Point::new(s.x, s.y), Point::new(e.x, e.y));
            frame.stroke(&line, stroke);
            if kind == ShapeKind::Arrow {
                let dx = e.x - s.x;
                let dy = e.y - s.y;
                let len = (dx * dx + dy * dy).sqrt();
                if len > 1.0 {
                    let ux = dx / len;
                    let uy = dy / len;
                    let head_len = (width * 4.5).clamp(9.0, 20.0);
                    let head_w = head_len * 0.55;
                    let lp = Point::new(e.x - ux * head_len - uy * head_w, e.y - uy * head_len + ux * head_w);
                    let rp = Point::new(e.x - ux * head_len + uy * head_w, e.y - uy * head_len - ux * head_w);
                    let head = Path::new(|b| {
                        b.move_to(lp);
                        b.line_to(Point::new(e.x, e.y));
                        b.line_to(rp);
                    });
                    frame.stroke(&head, stroke);
                }
            }
        }
    }
}

/// Renders the scrollable document viewport with virtualized HiDPI page rendering
/// and interactive annotation overlays.
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    p: Palette,
    doc: &'a DocumentState,
    scale: f32,
    viewport_avail_width: f32,
    settings: &'a ToolSettings,
    page_images: &'a HashMap<u64, image::Handle>,
    text_maps: &'a HashMap<u64, PageTextMap>,
    selected_annot_id: Option<&'a str>,
    active_selection: Option<&'a TextSelection>,
    search_hits: &'a [SearchHit],
    active_search_hit: usize,
    active_page: usize,
    night_page_mode: bool,
) -> Element<'a, Message> {
    let max_page_w = doc
        .pages
        .iter()
        .map(|pg| pg.metrics().display_width_px(scale))
        .fold(0.0_f32, f32::max);
    let col_width = (max_page_w + 64.0).max(viewport_avail_width - 16.0);

    let mut pages_col = column![]
        .spacing(22)
        .padding([24, 32])
        .align_x(Alignment::Center)
        .width(Length::Fixed(col_width));

    for (idx, page) in doc.pages.iter().enumerate() {
        let metrics = page.metrics();
        let w = metrics.display_width_px(scale);
        let h = metrics.display_height_px(scale);

        let page_bg = if let Some(handle) = page_images.get(&page.id) {
            Element::from(
                image(handle.clone())
                    .width(w)
                    .height(h)
                    .content_fit(iced::ContentFit::Fill),
            )
        } else {
            Element::from(
                container(text(format!("Page {}", idx + 1)).size(14).color(p.text_muted))
                    .width(w)
                    .height(h)
                    .center_x(w)
                    .center_y(h)
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(if night_page_mode {
                            Color::from_rgb(0.118, 0.122, 0.133)
                        } else {
                            Color::WHITE
                        })),
                        ..Default::default()
                    }),
            )
        };

        let page_hits: Vec<(&SearchHit, bool)> = search_hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.page_index == idx)
            .map(|(gi, h)| (h, gi == active_search_hit))
            .collect();

        let overlay = Canvas::new(PageOverlayProgram {
            page_index: idx,
            metrics,
            scale,
            settings,
            annotations: doc.annotations_for_page(idx).collect(),
            selected_annot_id,
            text_map: text_maps.get(&page.id),
            active_selection,
            search_hits: page_hits,
            accent: p.accent,
            night_page_mode,
        })
        .width(w)
        .height(h);

        let stacked = container(stack![page_bg, overlay].width(w).height(h))
            .width(w)
            .height(h)
            .style(theme::paper_frame_style(p, idx == active_page));

        let sensed = sensor(stacked)
            .key((page.id, (scale * 100.0).round() as u32, page.rotation_delta_deg, night_page_mode))
            .on_show(move |_| Message::PageVisible(idx));

        let caption = text(format!("{} / {}", idx + 1, doc.pages.len()))
            .size(11)
            .color(p.text_muted);

        pages_col = pages_col.push(
            column![sensed, caption]
                .spacing(6)
                .align_x(Alignment::Center),
        );
    }

    let scroll_area = scrollable(pages_col)
        .id(VIEWPORT_SCROLL_ID)
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default(),
            horizontal: scrollable::Scrollbar::default(),
        });

    let mut layers = vec![Element::from(scroll_area)];

    // Sleek floating quick-markup popup bar when text is selected in Select mode!
    if let Some(sel) = active_selection {
        let mut bar = row![].spacing(5).align_y(Alignment::Center);
        for sc in StudyColor::ALL {
            bar = bar.push(tooltip(
                button(space::horizontal().width(14).height(14))
                    .padding(0)
                    .width(20)
                    .height(20)
                    .style(theme::swatch_button_style(sc.rgb().to_iced(), p.text, false))
                    .on_press(Message::QuickMarkupSelection {
                        tool: Tool::Highlight,
                        color: sc,
                    }),
                text(format!("Highlight {}", sc.label())).size(11.5),
                tooltip::Position::Top,
            ));
        }
        bar = bar.push(
            container(space::horizontal())
                .width(1)
                .height(16)
                .style(theme::hairline_divider(p)),
        );
        bar = bar.push(tooltip(
            button(icon(Icon::Underline, 14.0, p.text_secondary))
                .padding([5, 6])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::QuickMarkupSelection {
                    tool: Tool::Underline,
                    color: settings.study_color,
                }),
            "Underline selection",
            tooltip::Position::Top,
        ));
        bar = bar.push(tooltip(
            button(icon(Icon::Squiggly, 14.0, p.text_secondary))
                .padding([5, 6])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::QuickMarkupSelection {
                    tool: Tool::Squiggly,
                    color: settings.study_color,
                }),
            "Squiggly underline",
            tooltip::Position::Top,
        ));
        bar = bar.push(tooltip(
            button(icon(Icon::Strike, 14.0, p.text_secondary))
                .padding([5, 6])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::QuickMarkupSelection {
                    tool: Tool::StrikeOut,
                    color: settings.study_color,
                }),
            "Strikethrough",
            tooltip::Position::Top,
        ));
        bar = bar.push(tooltip(
            button(icon(Icon::Note, 14.0, p.text_secondary))
                .padding([5, 6])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::QuickHighlightWithNote),
            "Highlight + add note",
            tooltip::Position::Top,
        ));
        bar = bar.push(tooltip(
            button(icon(Icon::Copy, 14.0, p.text_secondary))
                .padding([5, 6])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::CopyText(sel.text.clone())),
            "Copy text (Ctrl+C)",
            tooltip::Position::Top,
        ));
        bar = bar.push(
            button(icon(Icon::Close, 13.0, p.text_muted))
                .padding([5, 5])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::SetTextSelection(None)),
        );

        let floating = container(
            container(bar)
                .padding([6, 10])
                .style(theme::floating_pill_style(p)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Bottom)
        .padding(iced::Padding::new(0.0).bottom(20.0));

        layers.push(floating.into());
    }

    container(iced::widget::Stack::with_children(layers))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::desk_style(p))
        .into()
}
