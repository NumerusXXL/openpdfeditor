use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use crate::config::ThemeMode;

/// Curated editorial color tokens for the studio workspace.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub desk: Color,
    pub chrome: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub surface_alt: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_text: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub paper_shadow: Color,
    pub warning_dot: Color,
    pub is_dark: bool,
}

impl Palette {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                desk: Color::from_rgb(0.945, 0.937, 0.918),         // #F1EFEA
                chrome: Color::from_rgb(0.988, 0.984, 0.976),       // #FCFBF9
                surface: Color::WHITE,
                surface_hover: Color::from_rgb(0.953, 0.945, 0.929),
                surface_alt: Color::from_rgb(0.965, 0.961, 0.949),
                border: Color::from_rgb(0.886, 0.875, 0.847),       // #E2DFD8
                border_strong: Color::from_rgb(0.796, 0.780, 0.745),
                text: Color::from_rgb(0.094, 0.098, 0.110),         // #18191C
                text_secondary: Color::from_rgb(0.365, 0.357, 0.337),
                text_muted: Color::from_rgb(0.553, 0.541, 0.510),
                accent: Color::from_rgb(0.145, 0.388, 0.922),       // #2563EB
                accent_soft: Color::from_rgb(0.910, 0.941, 0.996),  // #E8F0FE
                accent_text: Color::WHITE,
                danger: Color::from_rgb(0.863, 0.149, 0.149),
                danger_soft: Color::from_rgb(0.996, 0.925, 0.925),
                paper_shadow: Color::from_rgba(0.08, 0.07, 0.05, 0.13),
                warning_dot: Color::from_rgb(0.918, 0.549, 0.047),
                is_dark: false,
            },
            ThemeMode::Sepia => Self {
                desk: Color::from_rgb(0.910, 0.878, 0.808),         // #E8E0CE
                chrome: Color::from_rgb(0.965, 0.945, 0.894),       // #F6F1E4
                surface: Color::from_rgb(0.988, 0.976, 0.945),      // #FCF9F1
                surface_hover: Color::from_rgb(0.933, 0.902, 0.835),
                surface_alt: Color::from_rgb(0.945, 0.918, 0.859),
                border: Color::from_rgb(0.847, 0.804, 0.710),
                border_strong: Color::from_rgb(0.753, 0.702, 0.596),
                text: Color::from_rgb(0.180, 0.149, 0.106),         // #2E261B
                text_secondary: Color::from_rgb(0.420, 0.365, 0.282),
                text_muted: Color::from_rgb(0.569, 0.510, 0.420),
                accent: Color::from_rgb(0.706, 0.325, 0.035),       // #B45309
                accent_soft: Color::from_rgb(0.980, 0.918, 0.835),
                accent_text: Color::WHITE,
                danger: Color::from_rgb(0.780, 0.160, 0.160),
                danger_soft: Color::from_rgb(0.975, 0.900, 0.880),
                paper_shadow: Color::from_rgba(0.16, 0.12, 0.05, 0.16),
                warning_dot: Color::from_rgb(0.78, 0.44, 0.04),
                is_dark: false,
            },
            ThemeMode::Dark => Self {
                desk: Color::from_rgb(0.078, 0.082, 0.094),         // #141518
                chrome: Color::from_rgb(0.110, 0.118, 0.133),       // #1C1E22
                surface: Color::from_rgb(0.141, 0.153, 0.173),      // #24272C
                surface_hover: Color::from_rgb(0.180, 0.196, 0.224),
                surface_alt: Color::from_rgb(0.125, 0.133, 0.149),
                border: Color::from_rgb(0.192, 0.208, 0.239),       // #31353D
                border_strong: Color::from_rgb(0.282, 0.306, 0.353),
                text: Color::from_rgb(0.918, 0.925, 0.937),         // #EAECF0
                text_secondary: Color::from_rgb(0.678, 0.706, 0.745),
                text_muted: Color::from_rgb(0.502, 0.533, 0.580),
                accent: Color::from_rgb(0.231, 0.510, 0.965),       // #3B82F6
                accent_soft: Color::from_rgb(0.122, 0.212, 0.369),
                accent_text: Color::WHITE,
                danger: Color::from_rgb(0.937, 0.325, 0.314),
                danger_soft: Color::from_rgb(0.28, 0.13, 0.13),
                paper_shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                warning_dot: Color::from_rgb(0.961, 0.620, 0.043),
                is_dark: true,
            },
        }
    }
}

pub fn iced_theme(mode: ThemeMode) -> Theme {
    let p = Palette::for_mode(mode);
    Theme::custom(
        format!("OpenPDFEditor {}", mode.label()),
        iced::theme::Palette {
            background: p.desk,
            text: p.text,
            primary: p.accent,
            success: Color::from_rgb(0.086, 0.639, 0.290),
            warning: p.warning_dot,
            danger: p.danger,
        },
    )
}

pub fn desk_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.desk)),
        text_color: Some(p.text),
        ..Default::default()
    }
}

pub fn top_bar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.chrome)),
        border: Border {
            color: p.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.25 } else { 0.05 }),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 4.0,
        },
        text_color: Some(p.text),
        ..Default::default()
    }
}

pub fn hairline_divider(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.border)),
        ..Default::default()
    }
}

pub fn sidebar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.chrome)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(p.text),
        ..Default::default()
    }
}

pub fn card_style(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.28 } else { 0.06 }),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        text_color: Some(p.text),
        ..Default::default()
    }
}

pub fn floating_pill_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.42 } else { 0.14 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        text_color: Some(p.text),
        ..Default::default()
    }
}

pub fn paper_frame_style(p: Palette, active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if p.is_dark {
            Color::from_rgb(0.118, 0.122, 0.133)
        } else {
            Color::WHITE
        })),
        border: Border {
            color: if active { p.accent } else { p.border },
            width: if active { 1.5 } else { 1.0 },
            radius: 2.0.into(),
        },
        shadow: Shadow {
            color: p.paper_shadow,
            offset: Vector::new(0.0, 3.0),
            blur_radius: 12.0,
        },
        ..Default::default()
    }
}

pub fn ghost_button_style(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.accent_soft
        } else {
            match status {
                button::Status::Hovered => p.surface_hover,
                button::Status::Pressed => p.border,
                _ => Color::TRANSPARENT,
            }
        };
        let fg = if active {
            p.accent
        } else {
            match status {
                button::Status::Disabled => p.text_muted,
                _ => p.text_secondary,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active {
                    Color { a: 0.25, ..p.accent }
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn primary_button_style(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => Color {
                r: (p.accent.r * 0.90).max(0.0),
                g: (p.accent.g * 0.90).max(0.0),
                b: (p.accent.b * 0.95).max(0.0),
                a: 1.0,
            },
            button::Status::Pressed => Color {
                r: (p.accent.r * 0.80).max(0.0),
                g: (p.accent.g * 0.80).max(0.0),
                b: (p.accent.b * 0.88).max(0.0),
                a: 1.0,
            },
            button::Status::Disabled => p.border,
            _ => p.accent,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.accent_text,
            border: Border {
                radius: 7.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn secondary_button_style(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => p.surface_hover,
            button::Status::Pressed => p.border,
            _ => p.surface,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text,
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_button_style(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.danger_soft,
            _ => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.danger,
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn swatch_button_style(
    fill: Color,
    ring_color: Color,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(fill)),
        border: Border {
            color: if selected || matches!(status, button::Status::Hovered) {
                ring_color
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.16)
            },
            width: if selected { 2.0 } else { 1.0 },
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn clean_input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: Background::Color(p.surface_alt),
        border: Border {
            color: match status {
                text_input::Status::Focused { .. } => p.accent,
                _ => p.border,
            },
            width: 1.0,
            radius: 6.0.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text,
        selection: Color { a: 0.28, ..p.accent },
    }
}

pub fn icon_color(p: Palette, active: bool) -> Color {
    if active {
        p.accent
    } else {
        p.text_secondary
    }
}
