use iced::widget::{button, container, row, space, text, tooltip};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::model::Tool;
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Select => Icon::Select,
        Tool::Highlight => Icon::Highlight,
        Tool::Underline => Icon::Underline,
        Tool::Squiggly => Icon::Squiggly,
        Tool::StrikeOut => Icon::Strike,
        Tool::StickyNote => Icon::Note,
        Tool::Pen => Icon::Pen,
        Tool::Eraser => Icon::Eraser,
        Tool::Text => Icon::Text,
        Tool::Shape => Icon::Shape,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    p: Palette,
    doc_title: &'a str,
    dirty: bool,
    sidebar_open: bool,
    active_tool: Tool,
    can_undo: bool,
    can_redo: bool,
    zoom: f32,
    night_page_mode: bool,
    search_open: bool,
) -> Element<'a, Message> {
    let sep = || {
        container(space::horizontal())
            .width(1)
            .height(20)
            .style(theme::hairline_divider(p))
    };

    // Left group: home, sidebar, open, save, title
    let left = row![
        tooltip(
            button(icon(Icon::Home, 15.0, p.text_secondary))
                .padding([6, 7])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::GoHome),
            "Start screen",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(icon(Icon::Sidebar, 15.0, theme::icon_color(p, sidebar_open)))
                .padding([6, 7])
                .style(theme::ghost_button_style(p, sidebar_open))
                .on_press(Message::ToggleSidebar),
            "Toggle sidebar (Ctrl+B)",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(icon(Icon::Open, 15.0, p.text_secondary))
                .padding([6, 7])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::OpenFileDialog),
            "Open PDF (Ctrl+O)",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(
                row![
                    icon(Icon::Save, 15.0, if dirty { p.accent } else { p.text_secondary }),
                    if dirty {
                        Element::from(
                            container(space::horizontal())
                                .width(6)
                                .height(6)
                                .style(move |_| container::Style {
                                    background: Some(iced::Background::Color(p.warning_dot)),
                                    border: iced::Border {
                                        radius: 999.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }),
                        )
                    } else {
                        Element::from(space::horizontal().width(0))
                    }
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([6, 8])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::SaveDocument),
            "Save PDF (Ctrl+S)",
            tooltip::Position::Bottom,
        ),
        container(text(doc_title).size(12.5).color(p.text))
            .max_width(170)
            .padding([0, 4]),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    // Center group: focused study markup tools
    let mut tools = row![].spacing(2).align_y(Alignment::Center);
    for tool in Tool::ALL {
        let active = tool == active_tool;
        let tip_label = format!("{} ({})", tool.label(), tool.shortcut());
        let btn = button(icon(tool_icon(tool), 15.5, theme::icon_color(p, active)))
            .padding([6, 7])
            .style(theme::ghost_button_style(p, active))
            .on_press(Message::SetTool(tool));
        tools = tools.push(tooltip(
            btn,
            text(tip_label).size(11.5),
            tooltip::Position::Bottom,
        ));
    }

    // Right group: undo/redo, search, zoom pill, night page, theme
    let zoom_pct = format!("{}%", (zoom * 100.0).round() as i32);
    let mut undo_btn = button(icon(
        Icon::Undo,
        15.0,
        if can_undo { p.text_secondary } else { p.text_muted },
    ))
    .padding([6, 6])
    .style(theme::ghost_button_style(p, false));
    if can_undo {
        undo_btn = undo_btn.on_press(Message::Undo);
    }

    let mut redo_btn = button(icon(
        Icon::Redo,
        15.0,
        if can_redo { p.text_secondary } else { p.text_muted },
    ))
    .padding([6, 6])
    .style(theme::ghost_button_style(p, false));
    if can_redo {
        redo_btn = redo_btn.on_press(Message::Redo);
    }

    let right = row![
        tooltip(undo_btn, "Undo (Ctrl+Z)", tooltip::Position::Bottom),
        tooltip(redo_btn, "Redo (Ctrl+Y)", tooltip::Position::Bottom),
        sep(),
        tooltip(
            button(icon(Icon::Search, 15.0, theme::icon_color(p, search_open)))
                .padding([6, 7])
                .style(theme::ghost_button_style(p, search_open))
                .on_press(Message::ToggleSearch),
            "Find in document (Ctrl+F)",
            tooltip::Position::Bottom,
        ),
        row![
            button(icon(Icon::ZoomOut, 13.0, p.text_secondary))
                .padding([5, 5])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::ZoomOut),
            tooltip(
                button(text(zoom_pct).size(11.5).color(p.text))
                    .padding([4, 6])
                    .style(theme::ghost_button_style(p, false))
                    .on_press(Message::FitWidth),
                "Fit width (Ctrl+0)",
                tooltip::Position::Bottom,
            ),
            button(icon(Icon::ZoomIn, 13.0, p.text_secondary))
                .padding([5, 5])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::ZoomIn),
        ]
        .spacing(1)
        .align_y(Alignment::Center),
        sep(),
        tooltip(
            button(icon(Icon::Contrast, 15.0, theme::icon_color(p, night_page_mode)))
                .padding([6, 7])
                .style(theme::ghost_button_style(p, night_page_mode))
                .on_press(Message::ToggleNightPageMode),
            "Night study page filter",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(icon(
                if p.is_dark { Icon::Moon } else { Icon::Sun },
                15.0,
                p.text_secondary,
            ))
            .padding([6, 7])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::CycleTheme),
            "Switch theme (Light / Sepia / Dark)",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(icon(Icon::Help, 15.0, p.text_secondary))
                .padding([6, 7])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::ToggleShortcutsModal),
            "Keyboard shortcuts (?)",
            tooltip::Position::Bottom,
        ),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let bar = row![
        left,
        space::horizontal(),
        tools,
        space::horizontal(),
        right,
    ]
    .padding([0, 10])
    .height(46)
    .align_y(Alignment::Center);

    container(bar)
        .width(Length::Fill)
        .style(theme::top_bar_style(p))
        .into()
}
