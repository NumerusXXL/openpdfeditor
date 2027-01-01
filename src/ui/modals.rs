use iced::widget::{button, column, container, mouse_area, row, space, text, text_input};
use iced::{Alignment, Background, Color, Element, Length};

use crate::app::Message;
use crate::model::BlankPageStyle;
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

pub const NOTE_INPUT_ID: &str = "ope-note-input";

/// Clean backdrop-dimmed overlay dialog for inserting a study note page.
pub fn insert_page_modal<'a>(p: Palette, active_page: usize) -> Element<'a, Message> {
    let styles = [
        (BlankPageStyle::Lined, "Ruled / Lined", "Classic lecture notes with subtle left margin rule."),
        (BlankPageStyle::Grid, "5mm Grid", "Ideal for math proofs, tables, and graphs."),
        (BlankPageStyle::Dotted, "Dot Grid", "Minimal dots for diagrams and free sketching."),
        (BlankPageStyle::Blank, "Blank White", "Clean unruled page for diagrams or pasted notes."),
    ];

    let mut grid = column![].spacing(8);
    for (style, title, desc) in styles {
        grid = grid.push(
            button(
                row![
                    container(icon(Icon::FilePdf, 16.0, p.accent))
                        .padding(8)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(p.accent_soft)),
                            border: iced::Border {
                                radius: 7.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    column![
                        text(title).size(13).color(p.text),
                        text(desc).size(11.5).color(p.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(theme::secondary_button_style(p))
            .on_press(Message::InsertBlankPageAfter {
                after_index: active_page,
                style,
            }),
        );
    }

    let card = container(
        column![
            row![
                text(format!("Insert Note Page After Page {}", active_page + 1))
                    .size(15)
                    .color(p.text),
                space::horizontal(),
                button(icon(Icon::Close, 15.0, p.text_secondary))
                    .padding(4)
                    .style(theme::ghost_button_style(p, false))
                    .on_press(Message::CloseModals),
            ]
            .align_y(Alignment::Center),
            grid,
        ]
        .spacing(14),
    )
    .width(420)
    .padding(20)
    .style(theme::floating_pill_style(p));

    backdrop(card, Message::CloseModals)
}

/// Clean popover editor for Sticky Notes, FreeText notes, and comments on highlights.
pub fn note_editor_modal<'a>(
    p: Palette,
    title: &'a str,
    quoted_text: &'a str,
    draft: &'a str,
    can_delete: bool,
) -> Element<'a, Message> {
    let mut col = column![
        row![
            icon(Icon::Note, 15.0, p.accent),
            text(title).size(14).color(p.text),
            space::horizontal(),
            button(icon(Icon::Close, 14.0, p.text_secondary))
                .padding(4)
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::CancelNoteEditor),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if !quoted_text.trim().is_empty() {
        col = col.push(
            container(
                text(format!("\"{}\"", quoted_text.trim()))
                    .size(11.5)
                    .color(p.text_secondary),
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface_alt)),
                border: iced::Border {
                    color: p.border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    col = col.push(
        text_input("Type your note or reminder…", draft)
            .id(NOTE_INPUT_ID)
            .size(13)
            .padding([10, 12])
            .style(theme::clean_input_style(p))
            .on_input(Message::NoteEditorChanged)
            .on_submit(Message::SaveNoteEditor),
    );

    let mut footer = row![].spacing(8).align_y(Alignment::Center);
    if can_delete {
        footer = footer.push(
            button(
                row![
                    icon(Icon::Trash, 13.0, p.danger),
                    text("Delete").size(12).color(p.danger),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([7, 12])
            .style(theme::danger_button_style(p))
            .on_press(Message::DeleteAnnotationFromEditor),
        );
    }
    footer = footer.push(space::horizontal());
    footer = footer.push(
        button(text("Cancel").size(12.5))
            .padding([7, 14])
            .style(theme::secondary_button_style(p))
            .on_press(Message::CancelNoteEditor),
    );
    footer = footer.push(
        button(text("Save Note").size(12.5).color(p.accent_text))
            .padding([7, 16])
            .style(theme::primary_button_style(p))
            .on_press(Message::SaveNoteEditor),
    );
    col = col.push(footer);

    let card = container(col)
        .width(440)
        .padding(18)
        .style(theme::floating_pill_style(p));

    backdrop(card, Message::CancelNoteEditor)
}

/// Concise keyboard shortcut reference sheet opened with `?`.
pub fn shortcuts_modal<'a>(p: Palette) -> Element<'a, Message> {
    let entries = [
        ("V", "Select text & edit annotations"),
        ("H", "Highlight (text snap or freehand)"),
        ("U", "Underline text"),
        ("W", "Squiggly underline"),
        ("S", "Strikethrough text"),
        ("N", "Sticky / margin note"),
        ("P", "Freehand pen"),
        ("E", "Eraser"),
        ("T", "Inline text note"),
        ("A", "Shapes (arrow, box, line)"),
        ("Ctrl + S", "Save PDF (atomic write)"),
        ("Ctrl + O", "Open PDF file"),
        ("Ctrl + F", "Find in document"),
        ("Ctrl + Z / Y", "Undo / Redo"),
        ("Ctrl + B", "Toggle sidebar"),
        ("Ctrl + +/-/0", "Zoom in / out / Fit width"),
        ("Esc", "Deselect / close modal"),
    ];

    let mut rows = column![].spacing(6);
    for (key, desc) in entries {
        rows = rows.push(
            row![
                container(text(key).size(11).color(p.text))
                    .padding([3, 7])
                    .width(96)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.surface_alt)),
                        border: iced::Border {
                            color: p.border,
                            width: 1.0,
                            radius: 5.0.into(),
                        },
                        ..Default::default()
                    }),
                text(desc).size(12).color(p.text_secondary),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
    }

    let card = container(
        column![
            row![
                text("Keyboard Shortcuts").size(15).color(p.text),
                space::horizontal(),
                button(icon(Icon::Close, 15.0, p.text_secondary))
                    .padding(4)
                    .style(theme::ghost_button_style(p, false))
                    .on_press(Message::CloseModals),
            ]
            .align_y(Alignment::Center),
            rows,
        ]
        .spacing(14),
    )
    .width(410)
    .padding(20)
    .style(theme::floating_pill_style(p));

    backdrop(card, Message::CloseModals)
}

fn backdrop<'a>(card: container::Container<'a, Message>, on_dismiss: Message) -> Element<'a, Message> {
    mouse_area(
        container(mouse_area(card).on_press(Message::Noop))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.36))),
                ..Default::default()
            }),
    )
    .on_press(on_dismiss)
    .into()
}
