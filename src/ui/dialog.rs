//! The frame shared by the settings and the help windows: a resizable window that scrolls when
//! the screen is too small, with a cross in its title bar and a Close button under its content.

use egui::{Context, Id, Ui, Window};

use crate::i18n::{Lang, Msg, t};

const DEFAULT_WIDTH: f32 = 440.0;

/// Draws a window while `*open` is set and clears it when the user closes the window.
///
/// `id` keeps the window's position and size when its title changes with the language.
pub(super) fn show_dialog(
    ctx: &Context,
    id: &str,
    title: &str,
    lang: Lang,
    open: &mut bool,
    body: impl FnOnce(&mut Ui),
) {
    let mut window_open = *open;
    let mut close_clicked = false;
    Window::new(title)
        .id(Id::unique(id))
        .open(&mut window_open)
        .default_width(DEFAULT_WIDTH)
        .collapsible(false)
        .resizable(true)
        .vscroll(true)
        .show(ctx, |ui| {
            body(ui);
            ui.separator();
            close_clicked = ui.button(t(lang, Msg::Close)).clicked();
        });
    *open = window_open && !close_clicked;
}
