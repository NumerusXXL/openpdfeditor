#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use iced::{Font, Size};
use openpdfeditor::app::App;

fn main() -> iced::Result {
    let initial_path: Option<PathBuf> = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.exists());

    iced::application(
        move || App::boot(initial_path.clone()),
        App::update,
        App::view,
    )
    .title(App::title)
    .theme(App::theme)
    .subscription(App::subscription)
    .window_size(Size::new(1320.0, 860.0))
    .centered()
    .antialiasing(true)
    .default_font(Font::with_name("Fira Sans"))
    .run()
}
