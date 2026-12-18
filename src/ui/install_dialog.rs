//! The question of the first launch: may the app install LiteParse with `cargo install`?
//!
//! Nothing runs before the user clicks "Install": the dialog only reports an answer once given.
//! Either answer settles the question for good (see `OcriaApp`), so the dialog shows up on the
//! first launch only; the banner keeps an "Install LiteParse" button for later.

use egui::{Context, Frame, Id, Key, Label, Modal, Modifiers, RichText};

use super::{ITEM_SPACING, UiAction, UiModel};
use crate::app_state::EngineStatus;
use crate::engine::install::install_command_line;
use crate::i18n::{Msg, t};

/// Wide enough for the command to stay on one line.
const DIALOG_WIDTH: f32 = 460.0;

/// What is left of the window around the dialog, so that it never overflows a narrow window.
const WINDOW_MARGIN: f32 = 48.0;

/// Whether the question is to be asked now: LiteParse is missing, it was not asked yet, and the
/// demo tour is not open (the two are never stacked).
fn is_to_ask(model: &UiModel) -> bool {
    model.tour.is_none()
        && model.state.engine == EngineStatus::LitMissing
        && !model.settings.liteparse_install_asked
}

/// Draws the question while it is to be asked and returns the answer, once given.
///
/// Escape counts as "not now". A click beside the dialog decides nothing.
pub(super) fn show_install_dialog(ctx: &Context, model: &UiModel) -> Vec<UiAction> {
    let mut actions = Vec::new();
    if !is_to_ask(model) {
        return actions;
    }
    let lang = model.settings.language;
    let modal = Modal::new(Id::unique("liteparse-install-dialog")).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH.min(ctx.content_rect().width() - WINDOW_MARGIN));
        ui.heading(t(lang, Msg::InstallLiteParseTitle));
        ui.add_space(ITEM_SPACING);
        ui.label(t(lang, Msg::InstallLiteParseIntro));
        ui.add_space(ITEM_SPACING / 2.0);
        // The exact command that runs, so that the user can read it (and copy it).
        Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(
                RichText::new(install_command_line()).monospace(),
            ));
        });
        ui.add_space(ITEM_SPACING / 2.0);
        ui.label(t(lang, Msg::InstallLiteParseNeeds));
        ui.add_space(ITEM_SPACING / 2.0);
        ui.label(t(lang, Msg::InstallLiteParseNothingElse));
        ui.add_space(ITEM_SPACING);
        ui.horizontal(|ui| {
            if ui.button(t(lang, Msg::InstallLiteParseConfirm)).clicked() {
                actions.push(UiAction::InstallLiteParse);
            }
            if ui.button(t(lang, Msg::InstallLiteParseLater)).clicked() {
                actions.push(UiAction::SkipLiteParseInstall);
            }
        });
    });
    let escape = modal.is_top_modal
        && !modal.any_popup_open
        && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    if escape {
        actions.push(UiAction::SkipLiteParseInstall);
    }
    actions
}
