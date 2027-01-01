use iced::widget::{button, container, row, space, text, tooltip};
use iced::{Alignment, Color, Element, Length};

use crate::app::Message;
use crate::model::{InkColor, ShapeKind, StudyColor, Tool, ToolSettings};
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

/// Slim contextual bar below the top toolbar showing only controls relevant to the active tool
/// or currently selected annotation.
pub fn view<'a>(
    p: Palette,
    settings: &ToolSettings,
    has_selection: bool,
    selected_kind_label: Option<&'a str>,
    status_hint: Option<&'a str>,
) -> Element<'a, Message> {
    let mut items = row![].spacing(8).align_y(Alignment::Center);

    let sep = || {
        container(space::horizontal())
            .width(1)
            .height(16)
            .style(theme::hairline_divider(p))
    };

    // Active tool label chip
    items = items.push(
        text(settings.active_tool.label())
            .size(11.5)
            .color(p.text_muted),
    );
    items = items.push(sep());

    match settings.active_tool {
        Tool::Highlight | Tool::Underline | Tool::Squiggly | Tool::StrikeOut | Tool::StickyNote => {
            let mut swatches = row![].spacing(5).align_y(Alignment::Center);
            for swatch in StudyColor::ALL {
                let selected = swatch == settings.study_color;
                let fill = if settings.active_tool == Tool::Highlight {
                    swatch.rgb().to_iced()
                } else {
                    swatch.stroke_rgb().to_iced()
                };
                swatches = swatches.push(tooltip(
                    button(space::horizontal().width(16).height(16))
                        .padding(0)
                        .width(20)
                        .height(20)
                        .style(theme::swatch_button_style(fill, p.text, selected))
                        .on_press(Message::SetStudyColor(swatch)),
                    swatch.label(),
                    tooltip::Position::Bottom,
                ));
            }
            items = items.push(swatches);

            if settings.active_tool == Tool::Highlight {
                items = items.push(sep());
                let fh = settings.freehand_highlight;
                items = items.push(
                    button(text(if fh { "Freehand Marker" } else { "Text Snap" }).size(11.5))
                        .padding([3, 9])
                        .style(theme::ghost_button_style(p, fh))
                        .on_press(Message::ToggleFreehandHighlight),
                );
                if fh {
                    items = items.push(stroke_picker(p, settings.stroke_width, &[10.0, 14.0, 20.0]));
                }
            }
        }
        Tool::Pen | Tool::Shape | Tool::Text => {
            let mut swatches = row![].spacing(5).align_y(Alignment::Center);
            for swatch in InkColor::ALL {
                let selected = swatch == settings.ink_color;
                swatches = swatches.push(tooltip(
                    button(space::horizontal().width(16).height(16))
                        .padding(0)
                        .width(20)
                        .height(20)
                        .style(theme::swatch_button_style(
                            swatch.rgb().to_iced(),
                            p.accent,
                            selected,
                        ))
                        .on_press(Message::SetInkColor(swatch)),
                    swatch.label(),
                    tooltip::Position::Bottom,
                ));
            }
            items = items.push(swatches);
            items = items.push(sep());

            if settings.active_tool == Tool::Shape {
                let mut kind_row = row![].spacing(3).align_y(Alignment::Center);
                for kind in ShapeKind::ALL {
                    let active = kind == settings.shape_kind;
                    let ico = match kind {
                        ShapeKind::Arrow => Icon::Arrow,
                        ShapeKind::Rect => Icon::Rect,
                        ShapeKind::Line => Icon::Line,
                    };
                    kind_row = kind_row.push(
                        button(
                            row![
                                icon(ico, 13.5, theme::icon_color(p, active)),
                                text(kind.label()).size(11.5),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .padding([3, 8])
                        .style(theme::ghost_button_style(p, active))
                        .on_press(Message::SetShapeKind(kind)),
                    );
                }
                items = items.push(kind_row);
                items = items.push(sep());
            }

            if settings.active_tool == Tool::Text {
                let mut sizes = row![].spacing(3).align_y(Alignment::Center);
                for sz in [11.0_f32, 13.0, 16.0, 20.0] {
                    let active = (settings.text_size - sz).abs() < 0.5;
                    sizes = sizes.push(
                        button(text(format!("{}pt", sz as i32)).size(11.5))
                            .padding([3, 7])
                            .style(theme::ghost_button_style(p, active))
                            .on_press(Message::SetTextSize(sz)),
                    );
                }
                items = items.push(sizes);
            } else {
                items = items.push(stroke_picker(p, settings.stroke_width, &[1.5, 2.2, 3.5, 5.0]));
            }
        }
        Tool::Eraser => {
            items = items.push(
                text("Click or drag across any highlight, underline, note, or ink stroke to erase")
                    .size(11.5)
                    .color(p.text_secondary),
            );
        }
        Tool::Select => {
            items = items.push(
                text("Drag across text to select, copy, or quick-highlight · Click annotations to edit")
                    .size(11.5)
                    .color(p.text_secondary),
            );
        }
    }

    items = items.push(space::horizontal());

    if let Some(hint) = status_hint {
        items = items.push(text(hint).size(11.5).color(p.accent));
    }

    if has_selection {
        if let Some(lbl) = selected_kind_label {
            items = items.push(text(format!("Selected: {lbl}")).size(11.5).color(p.text_muted));
        }
        items = items.push(
            button(
                row![
                    icon(Icon::Note, 13.0, p.text_secondary),
                    text("Comment").size(11.5).color(p.text_secondary),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([3, 8])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::EditSelectedComment),
        );
        items = items.push(
            button(
                row![
                    icon(Icon::Trash, 13.0, p.danger),
                    text("Delete").size(11.5).color(p.danger),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([3, 8])
            .style(theme::danger_button_style(p))
            .on_press(Message::DeleteSelectedAnnotation),
        );
    }

    container(items.padding([0, 14]).height(34))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(p.surface_alt)),
            border: iced::Border {
                color: p.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn stroke_picker<'a>(p: Palette, current: f32, options: &[f32]) -> Element<'a, Message> {
    let mut r = row![].spacing(4).align_y(Alignment::Center);
    for &w in options {
        let active = (current - w).abs() < 0.35;
        let dot_sz = (w * 0.7).clamp(4.0, 12.0);
        r = r.push(
            button(
                container(
                    container(space::horizontal())
                        .width(dot_sz)
                        .height(dot_sz)
                        .style(move |_| container::Style {
                            background: Some(iced::Background::Color(if active {
                                p.accent
                            } else {
                                Color {
                                    a: 0.75,
                                    ..p.text_secondary
                                }
                            })),
                            border: iced::Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                )
                .width(18)
                .height(16)
                .center_x(18)
                .center_y(16),
            )
            .padding(2)
            .style(theme::ghost_button_style(p, active))
            .on_press(Message::SetStrokeWidth(w)),
        );
    }
    r.into()
}
