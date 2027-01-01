use iced::widget::{svg, Svg};
use iced::{Color, Theme};

macro_rules! icon_bytes {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/icons/", $name, ".svg"))
    };
}

/// Embedded crisp monochrome SVG icons (bundled into the native binary).
#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Select,
    Highlight,
    Underline,
    Squiggly,
    Strike,
    Note,
    Pen,
    Eraser,
    Text,
    Shape,
    Arrow,
    Rect,
    Line,
    Open,
    Save,
    Undo,
    Redo,
    Search,
    Sidebar,
    Sun,
    Moon,
    Book,
    ZoomIn,
    ZoomOut,
    Rotate,
    Trash,
    Plus,
    Up,
    Down,
    Close,
    Copy,
    Export,
    Merge,
    Contrast,
    Help,
    FilePdf,
    Pages,
    List,
    Home,
}

impl Icon {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Select => icon_bytes!("select"),
            Self::Highlight => icon_bytes!("highlight"),
            Self::Underline => icon_bytes!("underline"),
            Self::Squiggly => icon_bytes!("squiggly"),
            Self::Strike => icon_bytes!("strike"),
            Self::Note => icon_bytes!("note"),
            Self::Pen => icon_bytes!("pen"),
            Self::Eraser => icon_bytes!("eraser"),
            Self::Text => icon_bytes!("text"),
            Self::Shape => icon_bytes!("shape"),
            Self::Arrow => icon_bytes!("arrow"),
            Self::Rect => icon_bytes!("rect"),
            Self::Line => icon_bytes!("line"),
            Self::Open => icon_bytes!("open"),
            Self::Save => icon_bytes!("save"),
            Self::Undo => icon_bytes!("undo"),
            Self::Redo => icon_bytes!("redo"),
            Self::Search => icon_bytes!("search"),
            Self::Sidebar => icon_bytes!("sidebar"),
            Self::Sun => icon_bytes!("sun"),
            Self::Moon => icon_bytes!("moon"),
            Self::Book => icon_bytes!("book"),
            Self::ZoomIn => icon_bytes!("zoom_in"),
            Self::ZoomOut => icon_bytes!("zoom_out"),
            Self::Rotate => icon_bytes!("rotate"),
            Self::Trash => icon_bytes!("trash"),
            Self::Plus => icon_bytes!("plus"),
            Self::Up => icon_bytes!("up"),
            Self::Down => icon_bytes!("down"),
            Self::Close => icon_bytes!("close"),
            Self::Copy => icon_bytes!("copy"),
            Self::Export => icon_bytes!("export"),
            Self::Merge => icon_bytes!("merge"),
            Self::Contrast => icon_bytes!("contrast"),
            Self::Help => icon_bytes!("help"),
            Self::FilePdf => icon_bytes!("file_pdf"),
            Self::Pages => icon_bytes!("pages"),
            Self::List => icon_bytes!("list"),
            Self::Home => icon_bytes!("home"),
        }
    }
}

/// Renders an embedded SVG icon at `size` logical pixels tinted with `color`.
pub fn icon<'a>(kind: Icon, size: f32, color: Color) -> Svg<'a, Theme> {
    let handle = svg::Handle::from_memory(kind.bytes());
    svg(handle)
        .width(size)
        .height(size)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}
