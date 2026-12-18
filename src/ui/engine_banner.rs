//! The message that replaces the drop zone while LiteParse or its model is not usable.

use egui::{Frame, Label, RichText, Ui};

use super::UiAction;
use crate::app_state::EngineStatus;
use crate::i18n::{Lang, Msg, t};

/// Where the user finds how to install LiteParse.
const LITEPARSE_URL: &str = "https://github.com/run-llama/liteparse";

/// Where the user installs Rust, which provides `cargo`.
const RUSTUP_URL: &str = "https://rustup.rs";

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
                action = install_liteparse_or_retry(ui, lang);
            }
            EngineStatus::InstallingLiteParse { last_line } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.strong(t(lang, Msg::InstallingLiteParse));
                });
                if !last_line.is_empty() {
                    ui.add(Label::new(RichText::new(last_line).monospace().small()));
                }
                if ui.button(t(lang, Msg::CancelInstall)).clicked() {
                    action = Some(UiAction::CancelLiteParseInstall);
                }
            }
            EngineStatus::LiteParseInstallFailed { message } => {
                ui.strong(t(lang, Msg::LiteParseInstallFailed));
                ui.add(Label::new(RichText::new(message).monospace().small()));
                if ui.button(t(lang, Msg::Retry)).clicked() {
                    action = Some(UiAction::InstallLiteParse);
                }
            }
            EngineStatus::CargoMissing => {
                ui.strong(t(lang, Msg::CargoMissingTitle));
                ui.label(t(lang, Msg::CargoMissingBody));
                ui.hyperlink(RUSTUP_URL);
                // The user already validated the installation: trying again goes on with it.
                if ui.button(t(lang, Msg::Retry)).clicked() {
                    action = Some(UiAction::InstallLiteParse);
                }
            }
            EngineStatus::NotLiteParse => {
                ui.label(t(lang, Msg::LitNotLiteParse));
                ui.hyperlink(LITEPARSE_URL);
                // Installing LiteParse cures this too: the detection keeps the first LiteParse
                // among the programs it finds, and cargo's `bin` folder is one of the places.
                action = install_liteparse_or_retry(ui, lang);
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

/// The two ways out of a banner whose cause installing LiteParse can cure: install it, or
/// check again (the user may have fixed the cause meanwhile).
fn install_liteparse_or_retry(ui: &mut Ui, lang: Lang) -> Option<UiAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        if ui.button(t(lang, Msg::InstallLiteParse)).clicked() {
            action = Some(UiAction::InstallLiteParse);
        }
        if ui.button(t(lang, Msg::Retry)).clicked() {
            action = Some(UiAction::RecheckEngine);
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
