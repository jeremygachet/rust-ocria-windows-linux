//! Thin eframe bootstrap: opens the window and hands it to [`OcriaApp`].
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::ViewportBuilder;
use ocria_nano_desktop::i18n::{Lang, Msg, t};
use ocria_nano_desktop::ui::OcriaApp;

const WINDOW_SIZE: [f32; 2] = [560.0, 640.0];
const MIN_WINDOW_SIZE: [f32; 2] = [420.0, 480.0];

fn main() -> eframe::Result {
    env_logger::init();
    // The product name is the same in every language.
    let title = t(Lang::En, Msg::AppTitle);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(|cc| Ok(Box::new(OcriaApp::new(cc)))),
    )
}
