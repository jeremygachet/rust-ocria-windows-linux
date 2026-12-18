//! Thin eframe bootstrap. The real main window is wired in a later task.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

const WINDOW_TITLE: &str = "OCRia-nano";

/// Placeholder application: an empty window.
struct EmptyApp;

impl eframe::App for EmptyApp {
    fn ui(&mut self, _ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {}
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title(WINDOW_TITLE),
        ..Default::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(|_cc| Ok(Box::new(EmptyApp))),
    )
}
