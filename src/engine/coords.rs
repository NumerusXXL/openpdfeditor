use serde::{Deserialize, Serialize};

/// A point in PDF user space (points, origin at bottom-left, +Y goes up).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PdfPoint {
    pub x: f32,
    pub y: f32,
}

impl PdfPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// An axis-aligned rectangle in PDF user space (points, origin at bottom-left, top >= bottom).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PdfRect {
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
}

impl PdfRect {
    pub fn new(left: f32, bottom: f32, right: f32, top: f32) -> Self {
        Self {
            left: left.min(right),
            bottom: bottom.min(top),
            right: left.max(right),
            top: bottom.max(top),
        }
    }

    pub fn from_points(a: PdfPoint, b: PdfPoint) -> Self {
        Self::new(a.x, a.y, b.x, b.y)
    }

    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.top - self.bottom).max(0.0)
    }

    pub fn center(self) -> PdfPoint {
        PdfPoint::new(
            (self.left + self.right) * 0.5,
            (self.bottom + self.top) * 0.5,
        )
    }

    pub fn contains(self, p: PdfPoint) -> bool {
        p.x >= self.left && p.x <= self.right && p.y >= self.bottom && p.y <= self.top
    }

    pub fn expanded(self, pad: f32) -> Self {
        Self {
            left: self.left - pad,
            bottom: self.bottom - pad,
            right: self.right + pad,
            top: self.top + pad,
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.max(other.right),
            top: self.top.max(other.top),
        }
    }

    pub fn intersects(self, other: Self) -> bool {
        self.left <= other.right
            && self.right >= other.left
            && self.bottom <= other.top
            && self.top >= other.bottom
    }

    /// Returns the union of a slice of rects, or `None` if empty.
    pub fn union_all(rects: &[PdfRect]) -> Option<Self> {
        let mut iter = rects.iter().copied();
        let first = iter.next()?;
        Some(iter.fold(first, |acc, r| acc.union(r)))
    }
}

/// A point in screen/widget space (CSS logical pixels, origin top-left, +Y goes down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenPoint {
    pub x: f32,
    pub y: f32,
}

impl ScreenPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A rectangle in screen/widget space (origin top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ScreenRect {
    pub fn from_corners(a: ScreenPoint, b: ScreenPoint) -> Self {
        let x0 = a.x.min(b.x);
        let y0 = a.y.min(b.y);
        let x1 = a.x.max(b.x);
        let y1 = a.y.max(b.y);
        Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        }
    }
}

/// Unrotated page dimensions in PDF points plus clockwise display rotation (0, 90, 180, 270).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageMetrics {
    pub width_pt: f32,
    pub height_pt: f32,
    pub rotation_deg: i32,
}

impl PageMetrics {
    pub fn new(width_pt: f32, height_pt: f32, rotation_deg: i32) -> Self {
        Self {
            width_pt,
            height_pt,
            rotation_deg: normalize_rotation(rotation_deg),
        }
    }

    /// Displayed page width in points after applying rotation.
    pub fn display_width_pt(self) -> f32 {
        match self.rotation_deg {
            90 | 270 => self.height_pt,
            _ => self.width_pt,
        }
    }

    /// Displayed page height in points after applying rotation.
    pub fn display_height_pt(self) -> f32 {
        match self.rotation_deg {
            90 | 270 => self.width_pt,
            _ => self.height_pt,
        }
    }

    /// Displayed width in logical pixels at the given zoom scale.
    pub fn display_width_px(self, scale: f32) -> f32 {
        self.display_width_pt() * scale
    }

    /// Displayed height in logical pixels at the given zoom scale.
    pub fn display_height_px(self, scale: f32) -> f32 {
        self.display_height_pt() * scale
    }

    /// Returns a copy with an additional clockwise rotation delta in degrees.
    pub fn rotated_by(self, delta_deg: i32) -> Self {
        Self {
            rotation_deg: normalize_rotation(self.rotation_deg + delta_deg),
            ..self
        }
    }
}

/// Normalizes any multiple-of-90 rotation angle into `{0, 90, 180, 270}`.
pub fn normalize_rotation(deg: i32) -> i32 {
    let r = deg.rem_euclid(360);
    match r {
        45..=134 => 90,
        135..=224 => 180,
        225..=314 => 270,
        _ => 0,
    }
}

/// Transforms a point from unrotated PDF page space (bottom-left origin, +Y up)
/// into rotated screen pixel space (top-left origin, +Y down).
pub fn pdf_to_screen(pt: PdfPoint, metrics: PageMetrics, scale: f32) -> ScreenPoint {
    let w = metrics.width_pt;
    let h = metrics.height_pt;
    let (dx, dy) = match normalize_rotation(metrics.rotation_deg) {
        90 => (pt.y, pt.x),
        180 => (w - pt.x, pt.y),
        270 => (h - pt.y, w - pt.x),
        _ => (pt.x, h - pt.y),
    };
    ScreenPoint::new(dx * scale, dy * scale)
}

/// Inverse of [`pdf_to_screen`]: transforms a point from rotated screen pixel space
/// back into unrotated PDF page space (points, bottom-left origin).
pub fn screen_to_pdf(pt: ScreenPoint, metrics: PageMetrics, scale: f32) -> PdfPoint {
    let inv = if scale.abs() < f32::EPSILON {
        1.0
    } else {
        1.0 / scale
    };
    let dx = pt.x * inv;
    let dy = pt.y * inv;
    let w = metrics.width_pt;
    let h = metrics.height_pt;
    let (px, py) = match normalize_rotation(metrics.rotation_deg) {
        90 => (dy, dx),
        180 => (w - dx, dy),
        270 => (w - dy, h - dx),
        _ => (dx, h - dy),
    };
    PdfPoint::new(px, py)
}

/// Transforms a PDF rectangle into the tightest enclosing screen rectangle.
pub fn pdf_rect_to_screen(rect: PdfRect, metrics: PageMetrics, scale: f32) -> ScreenRect {
    let a = pdf_to_screen(PdfPoint::new(rect.left, rect.bottom), metrics, scale);
    let b = pdf_to_screen(PdfPoint::new(rect.right, rect.top), metrics, scale);
    ScreenRect::from_corners(a, b)
}

/// Inverse of [`pdf_rect_to_screen`].
pub fn screen_rect_to_pdf(rect: ScreenRect, metrics: PageMetrics, scale: f32) -> PdfRect {
    let a = screen_to_pdf(ScreenPoint::new(rect.x, rect.y), metrics, scale);
    let b = screen_to_pdf(
        ScreenPoint::new(rect.x + rect.width, rect.y + rect.height),
        metrics,
        scale,
    );
    PdfRect::from_points(a, b)
}

/// Shortest Euclidean distance from point `p` to line segment `a -> b`.
pub fn distance_to_segment(p: PdfPoint, a: PdfPoint, b: PdfPoint) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    let proj = PdfPoint::new(a.x + t * abx, a.y + t * aby);
    p.distance(proj)
}

/// Shortest Euclidean distance from point `p` to any segment of a polyline.
pub fn distance_to_polyline(p: PdfPoint, pts: &[PdfPoint]) -> f32 {
    match pts.len() {
        0 => f32::INFINITY,
        1 => p.distance(pts[0]),
        _ => pts
            .windows(2)
            .map(|w| distance_to_segment(p, w[0], w[1]))
            .fold(f32::INFINITY, f32::min),
    }
}

/// Merges adjacent character bounding boxes on the same baseline into clean line-level quads.
pub fn merge_char_rects_into_lines(rects: &[PdfRect]) -> Vec<PdfRect> {
    if rects.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<PdfRect> = Vec::new();
    for &r in rects {
        if r.width() <= 0.0 && r.height() <= 0.0 {
            continue;
        }
        if let Some(last) = lines.last_mut() {
            let line_h = last.height().max(r.height()).max(4.0);
            let same_line = (last.center().y - r.center().y).abs() < line_h * 0.55;
            let close_horizontally =
                r.left <= last.right + line_h * 2.5 && r.right >= last.left - line_h * 2.5;
            if same_line && close_horizontally {
                *last = last.union(r);
                continue;
            }
        }
        lines.push(r);
    }
    lines
}
