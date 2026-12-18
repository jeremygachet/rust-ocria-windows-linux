//! The settings window: every editable setting of the spec, plus the engine status.
//!
//! Edits go straight into `model.settings`, so the screen follows at once. A text that is not
//! valid (yet) stays in a draft instead, is flagged in red, and is only stored once it is valid.
//! Each change that reaches `settings` is reported as [`UiAction::SettingsChanged`], which
//! [`OcriaApp`](super::OcriaApp) turns into a save, the new parallelism and a new engine check.

use std::ops::RangeInclusive;

use egui::{ComboBox, Context, DragValue, Grid, Label, RichText, TextEdit, Ui};

use super::dialog::show_dialog;
use super::engine_banner;
use super::{ITEM_SPACING, UiAction, UiModel};
use crate::app_state::EngineStatus;
use crate::i18n::{Lang, Msg, lit_found, t};
use crate::settings::{
    MAX_FILES_RANGE, PARALLELISM_RANGE, Settings, is_valid_ocr_language, is_valid_target_pages,
};

/// What the user typed in the text fields whose content is not valid, so not stored.
///
/// `None` means the field shows the stored setting.
#[derive(Debug, Default)]
pub(super) struct SettingsDraft {
    ocr_language: Option<String>,
    target_pages: Option<String>,
}

/// Draws the settings window while `model.settings_open` is set and returns the actions of the
/// settings that changed this frame.
pub fn show_settings(ctx: &Context, model: &mut UiModel) -> Vec<UiAction> {
    let mut actions = Vec::new();
    if !model.settings_open {
        // Whatever was left half typed is dropped with the window.
        model.settings_draft = SettingsDraft::default();
        return actions;
    }
    let lang = model.settings.language;
    let UiModel {
        settings,
        settings_draft,
        settings_open,
        state,
        ..
    } = model;
    show_dialog(
        ctx,
        "settings-window",
        t(lang, Msg::SettingsTitle),
        lang,
        settings_open,
        |ui| {
            if show_fields(ui, settings, settings_draft, &mut actions) {
                actions.push(UiAction::SettingsChanged);
            }
            ui.add_space(ITEM_SPACING);
            ui.separator();
            show_engine(ui, lang, &state.engine, &mut actions);
        },
    );
    actions
}

/// The editable settings. Returns whether one of them changed.
fn show_fields(
    ui: &mut Ui,
    settings: &mut Settings,
    draft: &mut SettingsDraft,
    actions: &mut Vec<UiAction>,
) -> bool {
    let lang = settings.language;
    let mut changed = false;
    Grid::new("settings-fields")
        .num_columns(2)
        .spacing([ITEM_SPACING, ITEM_SPACING])
        .show(ui, |ui| {
            changed |= count_row(
                ui,
                t(lang, Msg::SetParallelism),
                &mut settings.parallelism,
                PARALLELISM_RANGE,
            );
            changed |= count_row(
                ui,
                t(lang, Msg::SetMaxFiles),
                &mut settings.max_files,
                MAX_FILES_RANGE,
            );
            changed |= validated_row(
                ui,
                lang,
                Row {
                    label: Msg::SetOcrLanguage,
                    hint: None,
                    is_valid: is_valid_ocr_language,
                },
                &mut settings.ocr_language,
                &mut draft.ocr_language,
            );
            changed |= validated_row(
                ui,
                lang,
                Row {
                    label: Msg::SetTargetPages,
                    hint: Some(Msg::SetTargetPagesHint),
                    is_valid: is_valid_target_pages,
                },
                &mut settings.target_pages,
                &mut draft.target_pages,
            );
            changed |= password_row(ui, lang, &mut settings.password);
            changed |= lit_path_row(ui, settings, actions);
            changed |= language_row(ui, &mut settings.language);
        });
    changed
}

/// A whole number within `range`, dragged or typed. Returns whether it changed.
fn count_row(ui: &mut Ui, label: &str, value: &mut usize, range: RangeInclusive<usize>) -> bool {
    let name = ui.label(label);
    let field = ui
        .add(DragValue::new(value).range(range))
        .labelled_by(name.id);
    ui.end_row();
    field.changed()
}

/// A text setting that is only stored while it is valid.
struct Row {
    label: Msg,
    /// A line of help under the field.
    hint: Option<Msg>,
    is_valid: fn(&str) -> bool,
}

/// A text field for `value`. Returns whether `value` changed.
///
/// While the text is not valid it lives in `draft`, in red, with the "Invalid value" mark; the
/// last valid `value` is kept.
fn validated_row(
    ui: &mut Ui,
    lang: Lang,
    row: Row,
    value: &mut String,
    draft: &mut Option<String>,
) -> bool {
    let name = ui.label(t(lang, row.label));
    let mut changed = false;
    ui.vertical(|ui| {
        let error_color = ui.visuals().error_fg_color;
        let mut text = draft.clone().unwrap_or_else(|| value.clone());
        let mut field = TextEdit::singleline(&mut text);
        if draft.is_some() {
            field = field.text_color(error_color);
        }
        if ui.add(field).labelled_by(name.id).changed() {
            if (row.is_valid)(&text) {
                changed = *value != text;
                *value = text;
                *draft = None;
            } else {
                *draft = Some(text);
            }
        }
        if draft.is_some() {
            ui.colored_label(error_color, t(lang, Msg::InvalidValue));
        }
        if let Some(hint) = row.hint {
            ui.add(Label::new(RichText::new(t(lang, hint)).small().weak()));
        }
    });
    ui.end_row();
    changed
}

/// The PDF password, hidden while typed. Returns whether it changed.
fn password_row(ui: &mut Ui, lang: Lang, password: &mut String) -> bool {
    let name = ui.label(t(lang, Msg::SetPassword));
    let mut changed = false;
    ui.vertical(|ui| {
        let field = TextEdit::singleline(password).password(true);
        changed = ui.add(field).labelled_by(name.id).changed();
        ui.add(Label::new(
            RichText::new(t(lang, Msg::SetPasswordHint)).small().weak(),
        ));
    });
    ui.end_row();
    changed
}

/// Automatic `lit` lookup, or the executable chosen with the file picker. Returns whether the
/// setting changed (choosing a file is an action: the answer arrives later).
fn lit_path_row(ui: &mut Ui, settings: &mut Settings, actions: &mut Vec<UiAction>) -> bool {
    let lang = settings.language;
    ui.label(t(lang, Msg::SetLitPath));
    let mut changed = false;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let mut automatic = settings.lit_path.is_none();
            if ui
                .checkbox(&mut automatic, t(lang, Msg::SetLitPathAuto))
                .changed()
            {
                if automatic {
                    settings.lit_path = None;
                    changed = true;
                } else {
                    // There is no manual setting without a file: ask for one.
                    actions.push(UiAction::ChooseLitPath);
                }
            }
            if ui.button(t(lang, Msg::Browse)).clicked() {
                actions.push(UiAction::ChooseLitPath);
            }
        });
        if let Some(path) = &settings.lit_path {
            ui.add(Label::new(
                RichText::new(path.display().to_string())
                    .monospace()
                    .small(),
            ));
        }
    });
    ui.end_row();
    changed
}

/// The user interface language, each choice written in its own language. Returns whether it changed.
fn language_row(ui: &mut Ui, language: &mut Lang) -> bool {
    let name = ui.label(t(*language, Msg::SetLanguage));
    let mut choice = *language;
    let combo = ComboBox::from_id_salt("language")
        .selected_text(choice.native_name())
        .show_ui(ui, |ui| {
            for lang in Lang::ALL {
                ui.selectable_value(&mut choice, lang, lang.native_name());
            }
        });
    combo.response.labelled_by(name.id);
    ui.end_row();
    let changed = choice != *language;
    *language = choice;
    changed
}

/// The status line of `lit` and of the model, with the install button when the model is not ready.
fn show_engine(ui: &mut Ui, lang: Lang, engine: &EngineStatus, actions: &mut Vec<UiAction>) {
    ui.strong(t(lang, Msg::EngineStatus));
    match engine {
        EngineStatus::Ready { version } => {
            ui.label(lit_found(lang, version));
            ui.label(t(lang, Msg::ModelInstalled));
        }
        // Everything else says what is wrong and offers the way out, as on the main screen.
        other => actions.extend(engine_banner::show(ui, lang, other)),
    }
}
