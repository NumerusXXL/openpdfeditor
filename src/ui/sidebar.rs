use std::collections::HashMap;

use iced::widget::{button, column, container, image, row, scrollable, sensor, space, text, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::Message;
use crate::model::{Annotation, AnnotationKind, DocumentState, NotesFilter, SidebarTab, StudyColor};
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

pub fn view<'a>(
    p: Palette,
    doc: &'a DocumentState,
    tab: SidebarTab,
    active_page: usize,
    notes_filter: NotesFilter,
    thumbs: &'a HashMap<u64, image::Handle>,
) -> Element<'a, Message> {
    let tab_bar = row![
        tab_btn(p, Icon::Pages, "Pages", tab == SidebarTab::Pages, Message::SetSidebarTab(SidebarTab::Pages)),
        tab_btn(p, Icon::Note, "Notes", tab == SidebarTab::Notes, Message::SetSidebarTab(SidebarTab::Notes)),
        tab_btn(p, Icon::List, "Outline", tab == SidebarTab::Outline, Message::SetSidebarTab(SidebarTab::Outline)),
    ]
    .spacing(3)
    .padding([8, 8]);

    let body: Element<'a, Message> = match tab {
        SidebarTab::Pages => pages_tab(p, doc, active_page, thumbs),
        SidebarTab::Notes => notes_tab(p, doc, notes_filter),
        SidebarTab::Outline => outline_tab(p, doc),
    };

    container(
        column![
            tab_bar,
            container(space::horizontal())
                .width(Length::Fill)
                .height(1)
                .style(theme::hairline_divider(p)),
            body,
        ]
        .height(Length::Fill),
    )
    .width(248)
    .height(Length::Fill)
    .style(theme::sidebar_style(p))
    .into()
}

fn tab_btn<'a>(
    p: Palette,
    ico: Icon,
    label: &'a str,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(
        row![
            icon(ico, 13.0, theme::icon_color(p, active)),
            text(label).size(11.5),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([5, 8])
    .width(Length::FillPortion(1))
    .style(theme::ghost_button_style(p, active))
    .on_press(msg)
    .into()
}

fn pages_tab<'a>(
    p: Palette,
    doc: &'a DocumentState,
    active_page: usize,
    thumbs: &'a HashMap<u64, image::Handle>,
) -> Element<'a, Message> {
    let quick_actions = row![
        tooltip(
            button(
                row![
                    icon(Icon::Plus, 13.0, p.accent),
                    text("Note Page").size(11.5).color(p.text),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([5, 9])
            .width(Length::FillPortion(1))
            .style(theme::secondary_button_style(p))
            .on_press(Message::ToggleInsertPageModal),
            "Insert blank, lined, grid, or dotted study page",
            tooltip::Position::Bottom,
        ),
        tooltip(
            button(
                row![
                    icon(Icon::Merge, 13.0, p.text_secondary),
                    text("Merge").size(11.5).color(p.text),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([5, 9])
            .width(Length::FillPortion(1))
            .style(theme::secondary_button_style(p))
            .on_press(Message::MergePdfDialog),
            "Append another PDF after current page",
            tooltip::Position::Bottom,
        ),
    ]
    .spacing(6)
    .padding([8, 10]);

    let mut list = column![].spacing(10).padding([6, 12]);
    let page_count = doc.pages.len();

    for (idx, page) in doc.pages.iter().enumerate() {
        let metrics = page.metrics();
        let aspect = (metrics.display_height_pt() / metrics.display_width_pt().max(1.0)).clamp(0.45, 1.9);
        let tw = 148.0_f32;
        let th = (tw * aspect).clamp(68.0, 220.0);
        let is_active = idx == active_page;
        let annot_count = doc.annotations_for_page(idx).count();

        let preview: Element<'a, Message> = if let Some(handle) = thumbs.get(&page.id) {
            image(handle.clone())
                .width(tw)
                .height(th)
                .content_fit(iced::ContentFit::Contain)
                .into()
        } else {
            container(text(format!("{}", idx + 1)).size(16).color(p.text_muted))
                .width(tw)
                .height(th)
                .center_x(tw)
                .center_y(th)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::WHITE)),
                    ..Default::default()
                })
                .into()
        };

        let thumb_card = sensor(
            button(
                container(preview)
                    .padding(2)
                    .style(theme::paper_frame_style(p, is_active)),
            )
            .padding(0)
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::JumpToPage(idx)),
        )
        .key(page.id)
        .on_show(move |_| Message::ThumbVisible(idx));

        let mut actions = row![
            text(format!("{}", idx + 1)).size(11.5).color(if is_active {
                p.accent
            } else {
                p.text_secondary
            }),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        if annot_count > 0 {
            actions = actions.push(
                container(text(format!("{annot_count}")).size(10).color(p.accent))
                    .padding([1, 5])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.accent_soft)),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            );
        }

        actions = actions.push(space::horizontal());
        actions = actions.push(
            button(icon(Icon::Rotate, 12.0, p.text_muted))
                .padding(3)
                .style(theme::ghost_button_style(p, false))
                .on_press(Message::RotatePage(idx)),
        );
        if idx > 0 {
            actions = actions.push(
                button(icon(Icon::Up, 12.0, p.text_muted))
                    .padding(3)
                    .style(theme::ghost_button_style(p, false))
                    .on_press(Message::MovePage {
                        from: idx,
                        to: idx - 1,
                    }),
            );
        }
        if idx + 1 < page_count {
            actions = actions.push(
                button(icon(Icon::Down, 12.0, p.text_muted))
                    .padding(3)
                    .style(theme::ghost_button_style(p, false))
                    .on_press(Message::MovePage {
                        from: idx,
                        to: idx + 1,
                    }),
            );
        }
        if page_count > 1 {
            actions = actions.push(
                button(icon(Icon::Trash, 12.0, p.danger))
                    .padding(3)
                    .style(theme::danger_button_style(p))
                    .on_press(Message::DeletePage(idx)),
            );
        }

        list = list.push(
            column![thumb_card, actions.width(tw + 6.0)]
                .spacing(4)
                .align_x(Alignment::Center)
                .width(Length::Fill),
        );
    }

    let extract_footer = container(
        button(
            row![
                icon(Icon::Export, 13.0, p.text_secondary),
                text(format!("Extract Page {}", active_page + 1))
                    .size(11.5)
                    .color(p.text_secondary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .style(theme::secondary_button_style(p))
        .on_press(Message::ExtractActivePageDialog),
    )
    .padding([8, 10]);

    column![
        quick_actions,
        scrollable(list).height(Length::Fill),
        container(space::horizontal())
            .width(Length::Fill)
            .height(1)
            .style(theme::hairline_divider(p)),
        extract_footer,
    ]
    .height(Length::Fill)
    .into()
}

fn notes_tab<'a>(
    p: Palette,
    doc: &'a DocumentState,
    filter: NotesFilter,
) -> Element<'a, Message> {
    let filter_row = row![
        filter_chip(p, "All", filter == NotesFilter::All, Message::SetNotesFilter(NotesFilter::All)),
        filter_chip(p, "Markup", filter == NotesFilter::Highlights, Message::SetNotesFilter(NotesFilter::Highlights)),
        filter_chip(p, "Notes", filter == NotesFilter::NotesOnly, Message::SetNotesFilter(NotesFilter::NotesOnly)),
    ]
    .spacing(4)
    .padding([8, 10]);

    let mut color_dots = row![].spacing(6).padding([0, 10]).align_y(Alignment::Center);
    color_dots = color_dots.push(text("Color:").size(10.5).color(p.text_muted));
    for sc in StudyColor::ALL {
        let selected = filter == NotesFilter::Color(sc);
        color_dots = color_dots.push(
            button(space::horizontal().width(12).height(12))
                .padding(0)
                .width(15)
                .height(15)
                .style(theme::swatch_button_style(sc.rgb().to_iced(), p.text, selected))
                .on_press(Message::SetNotesFilter(if selected {
                    NotesFilter::All
                } else {
                    NotesFilter::Color(sc)
                })),
        );
    }

    let mut matching: Vec<&Annotation> = doc
        .annotations
        .iter()
        .filter(|a| match filter {
            NotesFilter::All => true,
            NotesFilter::Highlights => a.is_text_markup(),
            NotesFilter::NotesOnly => {
                matches!(a.kind, AnnotationKind::StickyNote { .. } | AnnotationKind::FreeText { .. })
                    || !a.display_note_text().is_empty()
            }
            NotesFilter::Color(sc) => StudyColor::from_rgb(a.color) == Some(sc),
        })
        .collect();
    matching.sort_by_key(|a| a.page_index);

    let mut list = column![].spacing(8).padding([8, 10]);
    if matching.is_empty() {
        list = list.push(
            container(
                column![
                    icon(Icon::Highlight, 20.0, p.text_muted),
                    text("No study notes yet").size(12.5).color(p.text_secondary),
                    text("Highlight sentences, underline definitions, or drop sticky notes to build your exam review list.")
                        .size(11.5)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([32, 12]),
        );
    } else {
        for ann in matching {
            let accent_bar = ann.color.to_iced();
            let id = ann.id.clone();
            let del_id = ann.id.clone();
            let page_idx = ann.page_index;

            let mut card_col = column![
                row![
                    text(format!("Page {}  ·  {}", page_idx + 1, ann.kind_label()))
                        .size(10.5)
                        .color(p.text_muted),
                    space::horizontal(),
                    button(icon(Icon::Trash, 11.5, p.text_muted))
                        .padding(2)
                        .style(theme::danger_button_style(p))
                        .on_press(Message::DeleteAnnotationById(del_id)),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(4);

            if !ann.quoted_text.trim().is_empty() {
                let snippet = truncate_str(ann.quoted_text.trim(), 120);
                card_col = card_col.push(text(format!("\"{snippet}\"")).size(11.5).color(p.text));
            }
            let note_text = ann.display_note_text();
            if !note_text.is_empty() {
                card_col = card_col.push(
                    text(truncate_str(note_text, 140))
                        .size(11.5)
                        .color(p.text_secondary),
                );
            } else if ann.quoted_text.trim().is_empty() {
                card_col = card_col.push(
                    text(format!("{} annotation", ann.kind_label()))
                        .size(11.5)
                        .color(p.text_secondary),
                );
            }

            let card = button(
                row![
                    container(space::horizontal())
                        .width(3)
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(accent_bar)),
                            border: Border {
                                radius: 2.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    container(card_col).padding([7, 9]).width(Length::Fill),
                ]
                .height(Length::Shrink),
            )
            .padding(0)
            .width(Length::Fill)
            .style(theme::secondary_button_style(p))
            .on_press(Message::SelectAnnotationAndJump { id, page_index: page_idx });

            list = list.push(card);
        }
    }

    let export_footer = container(
        button(
            row![
                icon(Icon::Export, 13.0, p.text_secondary),
                text("Export Notes (.md)").size(11.5).color(p.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .style(theme::secondary_button_style(p))
        .on_press(Message::ExportNotesMarkdownDialog),
    )
    .padding([8, 10]);

    column![
        filter_row,
        color_dots,
        container(space::horizontal()).height(6),
        scrollable(list).height(Length::Fill),
        container(space::horizontal())
            .width(Length::Fill)
            .height(1)
            .style(theme::hairline_divider(p)),
        export_footer,
    ]
    .height(Length::Fill)
    .into()
}

fn outline_tab<'a>(p: Palette, doc: &'a DocumentState) -> Element<'a, Message> {
    let mut list = column![].spacing(3).padding([10, 8]);
    if doc.outline.is_empty() {
        list = list.push(
            container(
                column![
                    icon(Icon::List, 20.0, p.text_muted),
                    text("No table of contents").size(12.5).color(p.text_secondary),
                    text("This PDF does not include embedded bookmarks.")
                        .size(11.5)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([32, 12]),
        );
    } else {
        for item in &doc.outline {
            let indent = (item.level.min(4) as f32) * 14.0;
            let page_label = item
                .page_index
                .map(|i| format!("{}", i + 1))
                .unwrap_or_default();
            let mut btn = button(
                row![
                    space::horizontal().width(indent),
                    text(&item.title).size(12).color(if item.level == 0 {
                        p.text
                    } else {
                        p.text_secondary
                    }),
                    space::horizontal(),
                    text(page_label).size(11).color(p.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(theme::ghost_button_style(p, false));
            if let Some(pi) = item.page_index {
                btn = btn.on_press(Message::JumpToPage(pi));
            }
            list = list.push(btn);
        }
    }

    scrollable(list).height(Length::Fill).into()
}

fn filter_chip<'a>(
    p: Palette,
    label: &'a str,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(text(label).size(11))
        .padding([4, 9])
        .style(theme::ghost_button_style(p, active))
        .on_press(msg)
        .into()
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{out}…")
    } else {
        out
    }
}
