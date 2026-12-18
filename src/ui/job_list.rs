//! The list of conversions: one row per job, or the simulated batch shown by the demo tour.

use std::path::Path;
use std::time::Duration;

use egui::{Align, CollapsingHeader, Label, Layout, Response, RichText, Ui, vec2};

use super::UiAction;
use crate::app_state::{JobRow, JobState};
use crate::engine::ConversionError;
use crate::i18n::{Lang, Msg, t};
use crate::queue::JobError;
use crate::theme::Palette;
use crate::tour::{SIM_FILES, SimState, simulated_states};

/// Width of the column holding the state of a row.
const STATE_COLUMN_WIDTH: f32 = 170.0;
/// How often the simulated batch redraws to move on in time.
const SIMULATION_REPAINT: Duration = Duration::from_millis(100);

/// What a row shows, whether it stands for a real job or for a simulated one.
enum RowView<'a> {
    Waiting,
    Converting,
    Done {
        output: &'a Path,
        /// Whether the open-folder button is offered (not for simulated rows).
        can_reveal: bool,
    },
    Failed(&'a JobError),
}

/// Draws one row per job and returns what the user clicked.
pub fn show(ui: &mut Ui, lang: Lang, jobs: &[JobRow]) -> Vec<UiAction> {
    let mut actions = Vec::new();
    for job in jobs {
        let view = match &job.state {
            JobState::Waiting => RowView::Waiting,
            JobState::Converting { .. } => RowView::Converting,
            JobState::Done { output } => RowView::Done {
                output,
                can_reveal: true,
            },
            JobState::Failed { error } => RowView::Failed(error),
        };
        let name = file_name(&job.input);
        let action = ui
            .push_id(job.id, |ui| show_row(ui, lang, &name, &view))
            .inner;
        actions.extend(action);
    }
    actions
}

/// Draws the three sample rows of the demo tour as they look `elapsed` after the tour started.
pub fn show_simulated(ui: &mut Ui, lang: Lang, elapsed: Duration) {
    for (name, state) in SIM_FILES.into_iter().zip(simulated_states(elapsed)) {
        let output = Path::new(name).with_extension("md");
        let view = match state {
            SimState::Waiting => RowView::Waiting,
            SimState::Converting => RowView::Converting,
            SimState::Done => RowView::Done {
                output: &output,
                can_reveal: false,
            },
        };
        ui.push_id(name, |ui| show_row(ui, lang, name, &view));
    }
    ui.ctx().request_repaint_after(SIMULATION_REPAINT);
}

/// One row: state, file name and, once finished, the output file with its open-folder button.
fn show_row(ui: &mut Ui, lang: Lang, name: &str, view: &RowView<'_>) -> Option<UiAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let RowView::Done { output, can_reveal } = view {
                if *can_reveal && reveal_button(ui, lang).clicked() {
                    action = Some(UiAction::RevealOutput(output.to_path_buf()));
                }
                ui.label(RichText::new(file_name(output)).weak());
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.allocate_ui_with_layout(
                    vec2(STATE_COLUMN_WIDTH, ui.spacing().interact_size.y),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        // The cell only takes the room of its content unless told otherwise,
                        // which would start the file names at different places.
                        ui.set_min_width(STATE_COLUMN_WIDTH);
                        show_state(ui, lang, view);
                    },
                );
                ui.add(Label::new(name).truncate());
            });
        });
    });
    if let RowView::Failed(error) = view {
        CollapsingHeader::new(t(lang, Msg::ShowDetails)).show(ui, |ui| show_error(ui, lang, error));
    }
    action
}

/// The icon-only button that opens the folder of an output file.
fn reveal_button(ui: &mut Ui, lang: Lang) -> Response {
    let name = t(lang, Msg::OpenFolder);
    ui.small_button("📂")
        .accessible_name(name)
        .on_hover_text(name)
}

/// The state column: an icon (or spinner) and the state name.
fn show_state(ui: &mut Ui, lang: Lang, view: &RowView<'_>) {
    match view {
        RowView::Waiting => {
            ui.label(format!("⏳ {}", t(lang, Msg::StateWaiting)));
        }
        RowView::Converting => {
            ui.spinner();
            ui.label(t(lang, Msg::StateConverting));
        }
        RowView::Done { .. } => {
            let success = Palette::for_dark_mode(ui.visuals().dark_mode).success;
            ui.label(RichText::new(format!("✔ {}", t(lang, Msg::StateDone))).color(success));
        }
        RowView::Failed(_) => {
            let text = format!("✖ {}", t(lang, Msg::StateFailed));
            ui.label(RichText::new(text).color(ui.visuals().error_fg_color));
        }
    }
}

/// The body of the details section: the translated reason, then the raw output of `lit`.
fn show_error(ui: &mut Ui, lang: Lang, error: &JobError) {
    let (reason, raw) = describe(error);
    ui.label(t(lang, reason));
    if let Some(raw) = raw {
        ui.strong(t(lang, Msg::ErrorDetailsHeading));
        ui.add(Label::new(RichText::new(raw).monospace().small()).selectable(true));
    }
}

/// The translatable reason of a failure, plus the untranslated text `lit` or the OS gave, if any.
fn describe(error: &JobError) -> (Msg, Option<&str>) {
    match error {
        JobError::DestinationMissing => (Msg::ErrDestinationMissing, None),
        JobError::Conversion(ConversionError::Spawn(message)) => {
            (Msg::ErrSpawn, non_empty(message))
        }
        JobError::Conversion(ConversionError::LitUnavailable) => (Msg::ErrLitUnavailable, None),
        JobError::Conversion(ConversionError::Failed { stderr_tail, .. }) => {
            (Msg::ErrExit, non_empty(stderr_tail))
        }
        JobError::Conversion(ConversionError::MissingOutput) => (Msg::ErrMissingOutput, None),
        // The queue turns a cancellation into its own event, so this is not expected to be shown.
        JobError::Conversion(ConversionError::Cancelled) => (Msg::ErrExit, None),
    }
}

fn non_empty(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

/// The last component of `path`, for display.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_and_exit_errors_carry_their_raw_text() {
        let spawn = JobError::Conversion(ConversionError::Spawn("no such file".into()));
        assert_eq!(describe(&spawn), (Msg::ErrSpawn, Some("no such file")));
        let failed = JobError::Conversion(ConversionError::Failed {
            code: Some(2),
            stderr_tail: "line 1\nline 2".into(),
        });
        assert_eq!(describe(&failed), (Msg::ErrExit, Some("line 1\nline 2")));
    }

    #[test]
    fn errors_without_raw_text_show_only_the_reason() {
        assert_eq!(
            describe(&JobError::DestinationMissing),
            (Msg::ErrDestinationMissing, None)
        );
        assert_eq!(
            describe(&JobError::Conversion(ConversionError::MissingOutput)),
            (Msg::ErrMissingOutput, None)
        );
        let silent = JobError::Conversion(ConversionError::Failed {
            code: Some(1),
            stderr_tail: String::new(),
        });
        assert_eq!(describe(&silent), (Msg::ErrExit, None));
    }

    #[test]
    fn an_unavailable_engine_has_its_own_translated_reason() {
        let unavailable = JobError::Conversion(ConversionError::LitUnavailable);
        assert_eq!(describe(&unavailable), (Msg::ErrLitUnavailable, None));
    }

    #[test]
    fn file_name_is_the_last_component() {
        assert_eq!(
            file_name(Path::new("/in/Relevé été (copie).pdf")),
            "Relevé été (copie).pdf"
        );
        assert_eq!(file_name(Path::new("/")), "/");
    }
}
