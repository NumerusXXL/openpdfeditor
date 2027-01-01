use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::engine::coords::{distance_to_polyline, distance_to_segment, PdfPoint, PdfRect};

/// RGB color stored in normalized `0.0..=1.0` channels for direct PDF and UI use.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl RgbColor {
    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as f32 / 255.0,
            g: ((hex >> 8) & 0xFF) as f32 / 255.0,
            b: (hex & 0xFF) as f32 / 255.0,
        }
    }

    pub fn to_iced(self) -> iced::Color {
        iced::Color::from_rgb(self.r, self.g, self.b)
    }

    pub fn to_iced_alpha(self, alpha: f32) -> iced::Color {
        iced::Color::from_rgba(self.r, self.g, self.b, alpha.clamp(0.0, 1.0))
    }

    pub fn to_pdf_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    pub fn eq_approx(self, other: Self) -> bool {
        (self.r - other.r).abs() < 0.04
            && (self.g - other.g).abs() < 0.04
            && (self.b - other.b).abs() < 0.04
    }
}

/// Curated translucent study highlighter swatches (optimized for reading clarity).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StudyColor {
    Yellow,
    Mint,
    Sky,
    Rose,
    Lavender,
}

impl StudyColor {
    pub const ALL: [Self; 5] = [Self::Yellow, Self::Mint, Self::Sky, Self::Rose, Self::Lavender];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Yellow => "Yellow",
            Self::Mint => "Mint",
            Self::Sky => "Sky",
            Self::Rose => "Rose",
            Self::Lavender => "Lavender",
        }
    }

    pub const fn rgb(self) -> RgbColor {
        match self {
            Self::Yellow => RgbColor::from_hex(0xFDE047),
            Self::Mint => RgbColor::from_hex(0x6EE7B7),
            Self::Sky => RgbColor::from_hex(0x7DD3FC),
            Self::Rose => RgbColor::from_hex(0xFDA4AF),
            Self::Lavender => RgbColor::from_hex(0xC4B5FD),
        }
    }

    /// Slightly richer tone used for crisp lines (underline, squiggly, strike, note pin border).
    pub const fn stroke_rgb(self) -> RgbColor {
        match self {
            Self::Yellow => RgbColor::from_hex(0xCA8A04),
            Self::Mint => RgbColor::from_hex(0x059669),
            Self::Sky => RgbColor::from_hex(0x0284C7),
            Self::Rose => RgbColor::from_hex(0xE11D48),
            Self::Lavender => RgbColor::from_hex(0x7C3AED),
        }
    }

    pub fn from_rgb(c: RgbColor) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|s| s.rgb().eq_approx(c) || s.stroke_rgb().eq_approx(c))
    }
}

/// Curated ink/pen/shape colors with high contrast on white lecture slides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InkColor {
    Obsidian,
    RoyalBlue,
    Crimson,
    Forest,
    Amber,
}

impl InkColor {
    pub const ALL: [Self; 5] = [
        Self::Obsidian,
        Self::RoyalBlue,
        Self::Crimson,
        Self::Forest,
        Self::Amber,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Obsidian => "Ink Black",
            Self::RoyalBlue => "Blue",
            Self::Crimson => "Red",
            Self::Forest => "Green",
            Self::Amber => "Amber",
        }
    }

    pub const fn rgb(self) -> RgbColor {
        match self {
            Self::Obsidian => RgbColor::from_hex(0x1E293B),
            Self::RoyalBlue => RgbColor::from_hex(0x2563EB),
            Self::Crimson => RgbColor::from_hex(0xDC2626),
            Self::Forest => RgbColor::from_hex(0x16A34A),
            Self::Amber => RgbColor::from_hex(0xD97706),
        }
    }
}

/// Subtype for vector callout shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShapeKind {
    Arrow,
    Rect,
    Line,
}

impl ShapeKind {
    pub const ALL: [Self; 3] = [Self::Arrow, Self::Rect, Self::Line];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Arrow => "Arrow",
            Self::Rect => "Box",
            Self::Line => "Line",
        }
    }
}

/// Core annotation payload stored in PDF user-space points (unrotated).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Highlight {
        quads: Vec<PdfRect>,
        freehand_paths: Vec<Vec<PdfPoint>>,
    },
    Underline {
        quads: Vec<PdfRect>,
    },
    Squiggly {
        quads: Vec<PdfRect>,
    },
    StrikeOut {
        quads: Vec<PdfRect>,
    },
    StickyNote {
        pos: PdfPoint,
    },
    Ink {
        paths: Vec<Vec<PdfPoint>>,
    },
    FreeText {
        rect: PdfRect,
        text: String,
        font_size: f32,
    },
    Shape {
        kind: ShapeKind,
        start: PdfPoint,
        end: PdfPoint,
    },
}

/// A single editable annotation attached to a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    pub id: String,
    pub page_index: usize,
    pub kind: AnnotationKind,
    pub color: RgbColor,
    pub opacity: f32,
    pub stroke_width: f32,
    pub comment: String,
    pub quoted_text: String,
    pub author: String,
}

impl Annotation {
    pub fn new(page_index: usize, kind: AnnotationKind, color: RgbColor) -> Self {
        let (opacity, stroke_width) = match &kind {
            AnnotationKind::Highlight { .. } => (0.38, 12.0),
            AnnotationKind::Underline { .. }
            | AnnotationKind::Squiggly { .. }
            | AnnotationKind::StrikeOut { .. } => (1.0, 1.6),
            AnnotationKind::StickyNote { .. } => (1.0, 1.5),
            AnnotationKind::Ink { .. } => (1.0, 2.2),
            AnnotationKind::FreeText { .. } => (1.0, 1.0),
            AnnotationKind::Shape { .. } => (1.0, 2.0),
        };
        Self {
            id: format!("ope-{}", Uuid::new_v4().simple()),
            page_index,
            kind,
            color,
            opacity,
            stroke_width,
            comment: String::new(),
            quoted_text: String::new(),
            author: String::from("Student"),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match &self.kind {
            AnnotationKind::Highlight { .. } => "Highlight",
            AnnotationKind::Underline { .. } => "Underline",
            AnnotationKind::Squiggly { .. } => "Squiggly",
            AnnotationKind::StrikeOut { .. } => "Strikethrough",
            AnnotationKind::StickyNote { .. } => "Note",
            AnnotationKind::Ink { .. } => "Ink",
            AnnotationKind::FreeText { .. } => "Text Note",
            AnnotationKind::Shape {
                kind: ShapeKind::Arrow,
                ..
            } => "Arrow",
            AnnotationKind::Shape {
                kind: ShapeKind::Rect,
                ..
            } => "Box",
            AnnotationKind::Shape {
                kind: ShapeKind::Line,
                ..
            } => "Line",
        }
    }

    pub fn is_text_markup(&self) -> bool {
        matches!(
            self.kind,
            AnnotationKind::Highlight { .. }
                | AnnotationKind::Underline { .. }
                | AnnotationKind::Squiggly { .. }
                | AnnotationKind::StrikeOut { .. }
        )
    }

    /// Returns the human-readable note text (comment if present, otherwise FreeText body).
    pub fn display_note_text(&self) -> &str {
        let trimmed = self.comment.trim();
        if !trimmed.is_empty() {
            return trimmed;
        }
        if let AnnotationKind::FreeText { text, .. } = &self.kind {
            return text.trim();
        }
        ""
    }

    /// Tight bounding rectangle in unrotated PDF user space.
    pub fn bounds(&self) -> PdfRect {
        match &self.kind {
            AnnotationKind::Highlight {
                quads,
                freehand_paths,
            } => {
                let mut rect = PdfRect::union_all(quads);
                for path in freehand_paths {
                    for &p in path {
                        let pad = self.stroke_width * 0.5;
                        let pr = PdfRect::new(p.x - pad, p.y - pad, p.x + pad, p.y + pad);
                        rect = Some(rect.map_or(pr, |r| r.union(pr)));
                    }
                }
                rect.unwrap_or(PdfRect::new(0.0, 0.0, 0.0, 0.0))
            }
            AnnotationKind::Underline { quads }
            | AnnotationKind::Squiggly { quads }
            | AnnotationKind::StrikeOut { quads } => {
                PdfRect::union_all(quads).unwrap_or(PdfRect::new(0.0, 0.0, 0.0, 0.0))
            }
            AnnotationKind::StickyNote { pos } => {
                PdfRect::new(pos.x, pos.y - 22.0, pos.x + 22.0, pos.y)
            }
            AnnotationKind::Ink { paths } => {
                let mut rect: Option<PdfRect> = None;
                let pad = self.stroke_width * 0.5 + 1.0;
                for path in paths {
                    for &p in path {
                        let pr = PdfRect::new(p.x - pad, p.y - pad, p.x + pad, p.y + pad);
                        rect = Some(rect.map_or(pr, |r| r.union(pr)));
                    }
                }
                rect.unwrap_or(PdfRect::new(0.0, 0.0, 0.0, 0.0))
            }
            AnnotationKind::FreeText { rect, .. } => *rect,
            AnnotationKind::Shape { start, end, .. } => {
                PdfRect::from_points(*start, *end).expanded(self.stroke_width + 4.0)
            }
        }
    }

    /// Returns `true` if `pt` (in PDF points) hits this annotation within `tolerance_pt`.
    pub fn hit_test(&self, pt: PdfPoint, tolerance_pt: f32) -> bool {
        match &self.kind {
            AnnotationKind::Highlight {
                quads,
                freehand_paths,
            } => {
                if quads.iter().any(|q| q.expanded(tolerance_pt).contains(pt)) {
                    return true;
                }
                let hit_r = self.stroke_width * 0.5 + tolerance_pt;
                freehand_paths
                    .iter()
                    .any(|p| distance_to_polyline(pt, p) <= hit_r)
            }
            AnnotationKind::Underline { quads } | AnnotationKind::Squiggly { quads } => {
                quads.iter().any(|q| q.expanded(tolerance_pt + 2.0).contains(pt))
            }
            AnnotationKind::StrikeOut { quads } => {
                quads.iter().any(|q| q.expanded(tolerance_pt + 2.0).contains(pt))
            }
            AnnotationKind::StickyNote { .. } => self.bounds().expanded(tolerance_pt + 4.0).contains(pt),
            AnnotationKind::Ink { paths } => {
                let hit_r = self.stroke_width * 0.5 + tolerance_pt + 2.0;
                paths
                    .iter()
                    .any(|p| distance_to_polyline(pt, p) <= hit_r)
            }
            AnnotationKind::FreeText { rect, .. } => rect.expanded(tolerance_pt + 2.0).contains(pt),
            AnnotationKind::Shape { kind, start, end } => match kind {
                ShapeKind::Arrow | ShapeKind::Line => {
                    distance_to_segment(pt, *start, *end) <= self.stroke_width * 0.5 + tolerance_pt + 3.0
                }
                ShapeKind::Rect => {
                    let r = PdfRect::from_points(*start, *end);
                    let tol = self.stroke_width * 0.5 + tolerance_pt + 3.0;
                    let on_h = pt.x >= r.left - tol
                        && pt.x <= r.right + tol
                        && ((pt.y - r.top).abs() <= tol || (pt.y - r.bottom).abs() <= tol);
                    let on_v = pt.y >= r.bottom - tol
                        && pt.y <= r.top + tol
                        && ((pt.x - r.left).abs() <= tol || (pt.x - r.right).abs() <= tol);
                    on_h || on_v
                }
            },
        }
    }
}
