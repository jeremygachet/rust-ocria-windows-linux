//! Thin eframe bootstrap: opens the window and hands it to [`OcriaApp`].
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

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
        event_loop_builder: Some(Box::new(prefer_x11)),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(|cc| Ok(Box::new(OcriaApp::new(cc)))),
    )
}

/// Makes the window use X11 (XWayland on a Wayland session) when an X server is reachable.
///
/// winit 0.30 reports dropped files on its X11 backend only, not on its Wayland one, so a
/// native Wayland window would ignore files dragged from the file manager. Without `DISPLAY`
/// winit keeps its own choice and the app still opens (click-to-browse keeps working).
#[cfg(target_os = "linux")]
fn prefer_x11(builder: &mut eframe::EventLoopBuilder<eframe::UserEvent>) {
    use winit::platform::x11::EventLoopBuilderExtX11;

    if is_set(std::env::var_os("DISPLAY").as_deref()) {
        builder.with_x11();
    }
}

/// Windows and macOS have native drag and drop: nothing to choose.
#[cfg(not(target_os = "linux"))]
fn prefer_x11(_: &mut eframe::EventLoopBuilder<eframe::UserEvent>) {}

/// Whether an environment variable holds a value (winit treats an empty one as unset too).
#[cfg(target_os = "linux")]
fn is_set(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|v| !v.is_empty())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::is_set;
    use std::ffi::OsStr;

    #[test]
    fn an_empty_or_missing_variable_is_not_set() {
        assert!(!is_set(None));
        assert!(!is_set(Some(OsStr::new(""))));
        assert!(is_set(Some(OsStr::new(":0"))));
    }
}
