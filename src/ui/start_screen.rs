use iced::widget::{button, column, container, row, scrollable, space, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::Message;
use crate::config::RecentFile;
use crate::model::BlankPageStyle;
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

pub fn view<'a>(
    p: Palette,
    recent_files: &'a [RecentFile],
    pdfium_error: Option<&'a str>,
    drag_hovering: bool,
) -> Element<'a, Message> {
    // Minimal header strip for theme switch & shortcuts help on the start screen.
    let header = row![
        row![
            container(icon(Icon::Book, 17.0, p.accent))
                .padding(6)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.accent_soft)),
                    border: Border {
                        radius: 7.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            text("OpenPDFEditor").size(14).color(p.text),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        space::horizontal(),
        tooltip(
            button(icon(Icon::Help, 16.0, p.text_secondary))
                .padding([6, 8])
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::ToggleShortcutsModal),
            "Keyboard shortcuts (?)",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(
                row![
                    icon(
                        if p.is_dark { Icon::Moon } else { Icon::Sun },
                        15.0,
                        p.text_secondary,
                    ),
                    text("Theme").size(12).color(p.text_secondary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::CycleTheme),
            "Switch Light / Sepia / Dark",
            tooltip::Position::Bottom,
        ),
    ]
    .padding([12, 20])
    .spacing(8)
    .align_y(Alignment::Center);

    let mut content = column![].spacing(24).max_width(680).align_x(Alignment::Center);

    if let Some(err) = pdfium_error {
        let banner = container(
            column![
                text("PDFium engine library not found")
                    .size(14)
                    .color(p.danger),
                text(err).size(12).color(p.text_secondary),
                text("Run ./scripts/fetch-pdfium.sh (Linux/macOS) or scripts\\fetch-pdfium.ps1 (Windows).")
                    .size(11.5)
                    .color(p.text_muted),
            ]
            .spacing(4),
        )
        .width(Length::Fill)
        .padding(14)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.danger_soft)),
            border: Border {
                color: p.danger,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        });
        content = content.push(banner);
    }

    // Hero drop zone card
    let drop_border = if drag_hovering { p.accent } else { p.border_strong };
    let drop_bg = if drag_hovering { p.accent_soft } else { p.surface };
    let hero = container(
        column![
            container(icon(Icon::FilePdf, 28.0, p.accent))
                .padding(14)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.accent_soft)),
                    border: Border {
                        radius: 14.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            column![
                text("Read, highlight, and study effortlessly.")
                    .size(26)
                    .color(p.text),
                text("Drop a lecture PDF anywhere in this window, or pick a file to start. Fast, private, 100% offline.")
                    .size(13.5)
                    .color(p.text_secondary),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
            row![
                button(
                    row![
                        icon(Icon::Open, 15.0, p.accent_text),
                        text("Open PDF").size(13.5).color(p.accent_text),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 20])
                .style(theme::primary_button_style(p))
                .on_press(Message::OpenFileDialog),
                button(
                    row![
                        icon(Icon::Book, 15.0, p.text),
                        text("Try Sample Lecture").size(13.5).color(p.text),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 18])
                .style(theme::secondary_button_style(p))
                .on_press(Message::OpenSampleLecture),
                button(
                    row![
                        icon(Icon::Plus, 15.0, p.text),
                        text("Blank Notebook").size(13.5).color(p.text),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 18])
                .style(theme::secondary_button_style(p))
                .on_press(Message::NewBlankDocument(BlankPageStyle::Lined)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text("Shortcuts: ").size(11.5).color(p.text_muted),
                text("V").size(11).color(p.text_secondary),
                text("Select  · ").size(11.5).color(p.text_muted),
                text("H").size(11).color(p.text_secondary),
                text("Highlight  · ").size(11.5).color(p.text_muted),
                text("U").size(11).color(p.text_secondary),
                text("Underline  · ").size(11.5).color(p.text_muted),
                text("N").size(11).color(p.text_secondary),
                text("Note  · ").size(11.5).color(p.text_muted),
                text("P").size(11).color(p.text_secondary),
                text("Pen  · ").size(11.5).color(p.text_muted),
                text("Ctrl+S").size(11).color(p.text_secondary),
                text("Save").size(11.5).color(p.text_muted),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        ]
        .spacing(22)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([46, 36])
    .style(move |_| container::Style {
        background: Some(Background::Color(drop_bg)),
        border: Border {
            color: drop_border,
            width: if drag_hovering { 2.0 } else { 1.0 },
            radius: 14.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.32 } else { 0.06 }),
            offset: iced::Vector::new(0.0, 6.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    });

    content = content.push(hero);

    if !recent_files.is_empty() {
        let mut list = column![].spacing(6).width(Length::Fill);
        list = list.push(
            text("RECENT DOCUMENTS")
                .size(11)
                .color(p.text_muted),
        );
        for item in recent_files.iter().take(5) {
            let path = item.path.clone();
            let path_label = item.path.display().to_string();
            let row_btn = button(
                row![
                    icon(Icon::FilePdf, 16.0, p.accent),
                    column![
                        text(&item.title).size(13).color(p.text),
                        text(path_label).size(11).color(p.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(theme::secondary_button_style(p))
            .on_press(Message::OpenPath(path));
            list = list.push(row_btn);
        }
        content = content.push(list);
    } else {
        // Subtle 3-feature capability strip for first-time users
        let features = row![
            feature_item(p, Icon::Highlight, "Study Markup", "Highlight, underline, squiggly, and strike text cleanly."),
            feature_item(p, Icon::Note, "Margin Notes & Ink", "Drop sticky notes, freehand math, and arrows anywhere."),
            feature_item(p, Icon::Save, "Standard PDF Files", "Annotations save with real /AP streams readable in any viewer."),
        ]
        .spacing(14)
        .width(Length::Fill);
        content = content.push(features);
    }

    let body = container(scrollable(
        container(content)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding([36, 24]),
    ))
    .width(Length::Fill)
    .height(Length::Fill)
    .center_y(Length::Fill);

    let footer = container(
        row![
            text("OpenPDFEditor  ·  Free & Open Source (GPLv3)  ·  Local Native Rust Engine")
                .size(11)
                .color(p.text_muted),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .center_x(Length::Fill)
    .padding([10, 16]);

    container(column![header, body, footer].height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::desk_style(p))
        .into()
}

fn feature_item<'a>(p: Palette, ico: Icon, title: &'a str, desc: &'a str) -> Element<'a, Message> {
    container(
        column![
            icon(ico, 17.0, p.accent),
            text(title).size(12.5).color(p.text),
            text(desc).size(11.5).color(p.text_muted),
        ]
        .spacing(5),
    )
    .width(Length::FillPortion(1))
    .padding(14)
    .style(theme::card_style(p, 10.0))
    .into()
}
