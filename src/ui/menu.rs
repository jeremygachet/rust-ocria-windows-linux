//! The ☰ button of the header and the popup menu it opens.

use egui::Ui;

use super::{UiAction, UiModel};
use crate::i18n::{Msg, t};

/// The entries of the menu, in the order they are shown, with what each one asks for.
const ENTRIES: [(Msg, UiAction); 3] = [
    (Msg::MenuSettings, UiAction::OpenSettings),
    (Msg::MenuHelp, UiAction::OpenHelp),
    (Msg::MenuDemo, UiAction::StartTour),
];

/// Draws the ☰ button and, while it is open, its popup menu; returns the entry that was clicked.
///
/// Records where the button was drawn in `model.highlights.menu`, for the demo tour.
pub fn show_menu(ui: &mut Ui, model: &mut UiModel) -> Option<UiAction> {
    let lang = model.settings.language;
    let mut chosen = None;
    let button = ui.menu_button("☰", |ui| {
        for (label, action) in ENTRIES {
            if ui.button(t(lang, label)).clicked() {
                chosen = Some(action);
            }
        }
    });
    model.highlights.menu = Some(button.response.rect);
    chosen
}
