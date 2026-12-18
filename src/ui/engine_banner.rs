//! The message that replaces the drop zone while LiteParse or its model is not usable.

use egui::{Frame, Label, RichText, Ui};

use super::UiAction;
use crate::app_state::EngineStatus;
use crate::i18n::{Lang, Msg, t};

/// Where the user finds how to install LiteParse.
const LITEPARSE_URL: &str = "https://github.com/run-llama/liteparse";

/// Draws the banner for `engine` and returns the action of its button, if clicked.
///
/// `Ready` has nothing to say: the caller shows the drop zone instead.
pub fn show(ui: &mut Ui, lang: Lang, engine: &EngineStatus) -> Option<UiAction> {
    let mut action = None;
    Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        match engine {
            EngineStatus::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t(lang, Msg::EngineChecking));
                });
            }
            EngineStatus::LitMissing => {
                ui.strong(t(lang, Msg::LitMissingTitle));
                ui.label(t(lang, Msg::LitMissingBody));
                ui.hyperlink(LITEPARSE_URL);
                if ui.button(t(lang, Msg::Retry)).clicked() {
                    action = Some(UiAction::RecheckEngine);
                }
            }
            EngineStatus::NotLiteParse => {
                ui.label(t(lang, Msg::LitNotLiteParse));
                ui.hyperlink(LITEPARSE_URL);
                if ui.button(t(lang, Msg::Retry)).clicked() {
                    action = Some(UiAction::RecheckEngine);
                }
            }
            EngineStatus::ModelMissing => {
                ui.strong(t(lang, Msg::ModelMissingTitle));
                ui.label(t(lang, Msg::ModelMissingBody));
                action = install_button(ui, lang, Msg::InstallModel);
            }
            EngineStatus::ModelIncomplete => {
                ui.label(t(lang, Msg::ModelIncomplete));
                action = install_button(ui, lang, Msg::InstallModel);
            }
            EngineStatus::Installing { last_line } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.strong(t(lang, Msg::Installing));
                });
                if !last_line.is_empty() {
                    ui.add(Label::new(RichText::new(last_line).monospace().small()));
                }
            }
            EngineStatus::InstallFailed { message } => {
                ui.strong(t(lang, Msg::InstallFailed));
                ui.add(Label::new(RichText::new(message).monospace().small()));
                action = install_button(ui, lang, Msg::Retry);
            }
            EngineStatus::Ready { .. } => {}
        }
    });
    action
}

/// A button that starts the model installation.
fn install_button(ui: &mut Ui, lang: Lang, label: Msg) -> Option<UiAction> {
    ui.button(t(lang, label))
        .clicked()
        .then_some(UiAction::InstallModel)
}
