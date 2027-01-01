use iced::widget::{button, container, row, text, text_input};
use iced::{Alignment, Element};

use crate::app::Message;
use crate::theme::{self, Palette};
use crate::ui::icons::{icon, Icon};

pub const SEARCH_INPUT_ID: &str = "ope-search-input";

pub fn view<'a>(
    p: Palette,
    query: &'a str,
    hit_count: usize,
    active_hit: usize,
) -> Element<'a, Message> {
    let counter = if query.trim().is_empty() {
        String::new()
    } else if hit_count == 0 {
        String::from("0 / 0")
    } else {
        format!("{} / {}", active_hit + 1, hit_count)
    };

    let bar = row![
        icon(Icon::Search, 14.0, p.text_muted),
        text_input("Find in PDF…", query)
            .id(SEARCH_INPUT_ID)
            .size(12.5)
            .padding([5, 8])
            .width(190)
            .style(theme::clean_input_style(p))
            .on_input(Message::SearchQueryChanged)
            .on_submit(Message::SearchNext),
        text(counter).size(11.5).color(p.text_muted),
        button(icon(Icon::Up, 14.0, p.text_secondary))
            .padding([4, 5])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::SearchPrev),
        button(icon(Icon::Down, 14.0, p.text_secondary))
            .padding([4, 5])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::SearchNext),
        button(icon(Icon::Close, 14.0, p.text_secondary))
            .padding([4, 5])
            .style(theme::ghost_button_style(p, false))
            .on_press(Message::CloseSearch),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(bar)
        .padding([6, 10])
        .style(theme::floating_pill_style(p))
        .into()
}
