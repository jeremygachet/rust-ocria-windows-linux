//! The settings window: every editable setting of the spec, plus the engine status.
//!
//! Edits go straight into `model.settings`, so the screen follows at once. A text that is not
//! valid (yet) stays in a draft instead, is flagged in red, and is only stored once it is valid.
//!
//! The change is reported as [`UiAction::SettingsChanged`] once the edit is over, not on every
//! frame of a drag or every keystroke: when the mouse button is released, the field loses the
//! focus or Enter is pressed. [`OcriaApp`](super::OcriaApp) turns the report into a save, the new
//! parallelism and a new engine check.

use std::ops::RangeInclusive;

use egui::{ComboBox, Context, DragValue, Grid, Label, Response, RichText, TextEdit, Ui};

use super::dialog::show_dialog;
use super::engine_banner;
use super::{ITEM_SPACING, UiAction, UiModel};
use crate::app_state::EngineStatus;
use crate::i18n::{Lang, Msg, lit_found, t};
use crate::settings::{
    MAX_FILES_RANGE, PARALLELISM_RANGE, Settings, is_valid_ocr_language, is_valid_target_pages,
};
use crate::theme::ThemeChoice;

/// What the settings window remembers between frames.
#[derive(Debug, Default)]
pub(super) struct SettingsDraft {
    /// What the user typed in the text fields whose content is not valid, so not stored.
    ///
    /// `None` means the field shows the stored setting.
    ocr_language: Option<String>,
    target_pages: Option<String>,
    /// A setting changed and the edit that changed it is not over, so it is not reported yet.
    unsaved: bool,
}

/// What happened to the widget of one setting during a frame.
#[derive(Clone, Copy, Debug, Default)]
struct Edit {
    /// The stored setting changed.
    changed: bool,
    /// The user is done with the widget: the edit is over and may be reported.
    finished: bool,
}

impl Edit {
    /// A widget that edits over several frames (dragging, typing). `changed` tells whether the
    /// setting changed during this frame.
    ///
    /// A change made without the mouse or the keyboard on the widget (a screen reader setting the
    /// value) has no end to wait for: it counts as finished at once.
    fn of_field(response: &Response, changed: bool) -> Self {
        let in_progress = response.dragged() || response.has_focus();
        Self {
            changed,
            finished: response.lost_focus() || response.drag_stopped() || (changed && !in_progress),
        }
    }

    /// A widget that changes in one go (checkbox, drop-down).
    fn once(changed: bool) -> Self {
        Self {
            changed,
            finished: changed,
        }
    }
}

impl std::ops::BitOrAssign for Edit {
    fn bitor_assign(&mut self, other: Self) {
        self.changed |= other.changed;
        self.finished |= other.finished;
    }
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

/// The editable settings. Returns whether the changes made so far are to be reported now.
fn show_fields(
    ui: &mut Ui,
    settings: &mut Settings,
    draft: &mut SettingsDraft,
    actions: &mut Vec<UiAction>,
) -> bool {
    let lang = settings.language;
    let mut edit = Edit::default();
    Grid::new("settings-fields")
        .num_columns(2)
        .spacing([ITEM_SPACING, ITEM_SPACING])
        .show(ui, |ui| {
            edit |= count_row(
                ui,
                t(lang, Msg::SetParallelism),
                &mut settings.parallelism,
                PARALLELISM_RANGE,
            );
            edit |= count_row(
                ui,
                t(lang, Msg::SetMaxFiles),
                &mut settings.max_files,
                MAX_FILES_RANGE,
            );
            edit |= validated_row(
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
            edit |= validated_row(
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
            edit |= password_row(ui, lang, &mut settings.password);
            edit |= lit_path_row(ui, settings, actions);
            edit |= language_row(ui, &mut settings.language);
            edit |= appearance_row(ui, lang, &mut settings.theme);
        });
    draft.unsaved |= edit.changed;
    let report = edit.finished && draft.unsaved;
    if report {
        draft.unsaved = false;
    }
    report
}

/// A whole number within `range`, dragged or typed.
fn count_row(ui: &mut Ui, label: &str, value: &mut usize, range: RangeInclusive<usize>) -> Edit {
    let name = ui.label(label);
    let field = ui
        .add(DragValue::new(value).range(range))
        .labelled_by(name.id);
    ui.end_row();
    Edit::of_field(&field, field.changed())
}

/// A text setting that is only stored while it is valid.
struct Row {
    label: Msg,
    /// A line of help under the field.
    hint: Option<Msg>,
    is_valid: fn(&str) -> bool,
}

/// A text field for `value`.
///
/// While the text is not valid it lives in `draft`, in red, with the "Invalid value" mark; the
/// last valid `value` is kept.
fn validated_row(
    ui: &mut Ui,
    lang: Lang,
    row: Row,
    value: &mut String,
    draft: &mut Option<String>,
) -> Edit {
    let name = ui.label(t(lang, row.label));
    let mut edit = Edit::default();
    ui.vertical(|ui| {
        let error_color = ui.visuals().error_fg_color;
        let mut text = draft.clone().unwrap_or_else(|| value.clone());
        let mut field = TextEdit::singleline(&mut text);
        if draft.is_some() {
            field = field.text_color(error_color);
        }
        let response = ui.add(field).labelled_by(name.id);
        let mut changed = false;
        if response.changed() {
            if (row.is_valid)(&text) {
                changed = *value != text;
                *value = text;
                *draft = None;
            } else {
                *draft = Some(text);
            }
        }
        edit = Edit::of_field(&response, changed);
        if draft.is_some() {
            ui.colored_label(error_color, t(lang, Msg::InvalidValue));
        }
        if let Some(hint) = row.hint {
            ui.add(Label::new(RichText::new(t(lang, hint)).small().weak()));
        }
    });
    ui.end_row();
    edit
}

/// The PDF password, hidden while typed.
fn password_row(ui: &mut Ui, lang: Lang, password: &mut String) -> Edit {
    let name = ui.label(t(lang, Msg::SetPassword));
    let mut edit = Edit::default();
    ui.vertical(|ui| {
        let field = TextEdit::singleline(password).password(true);
        let response = ui.add(field).labelled_by(name.id);
        edit = Edit::of_field(&response, response.changed());
        ui.add(Label::new(
            RichText::new(t(lang, Msg::SetPasswordHint)).small().weak(),
        ));
    });
    ui.end_row();
    edit
}

/// Automatic `lit` lookup, or the executable chosen with the file picker. Choosing a file is an
/// action: the answer arrives later.
fn lit_path_row(ui: &mut Ui, settings: &mut Settings, actions: &mut Vec<UiAction>) -> Edit {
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
    Edit::once(changed)
}

/// The user interface language, each choice written in its own language.
fn language_row(ui: &mut Ui, language: &mut Lang) -> Edit {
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
    Edit::once(changed)
}

/// The colours of the window: light, dark or the system's, applied as soon as one is picked.
fn appearance_row(ui: &mut Ui, lang: Lang, theme: &mut ThemeChoice) -> Edit {
    let name = ui.label(t(lang, Msg::SetAppearance));
    let mut choice = *theme;
    ui.vertical(|ui| {
        let combo = ComboBox::from_id_salt("appearance")
            .selected_text(theme_name(lang, choice))
            .show_ui(ui, |ui| {
                for option in ThemeChoice::ALL {
                    ui.selectable_value(&mut choice, option, theme_name(lang, option));
                }
            });
        combo.response.labelled_by(name.id);
        ui.add(Label::new(
            RichText::new(t(lang, Msg::SetAppearanceHint))
                .small()
                .weak(),
        ));
    });
    ui.end_row();
    let changed = choice != *theme;
    *theme = choice;
    Edit::once(changed)
}

/// The translated name of a theme choice.
fn theme_name(lang: Lang, choice: ThemeChoice) -> &'static str {
    t(
        lang,
        match choice {
            ThemeChoice::Light => Msg::ThemeLight,
            ThemeChoice::Dark => Msg::ThemeDark,
            ThemeChoice::System => Msg::ThemeSystem,
        },
    )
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
