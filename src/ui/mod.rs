//! The main window: [`show`] draws the screen from a [`UiModel`] and returns [`UiAction`]s,
//! and [`OcriaApp`] wires those actions to the queue, the engine checks and the settings file.
//!
//! Drawing never has side effects, so it is tested without a window. Everything slow (engine
//! detection, the model download, native file dialogs, conversions) runs on background threads
//! that report through channels and wake the UI with `request_repaint`.

mod app;
mod dialog;
mod drop_zone;
mod engine_banner;
mod help;
mod install_dialog;
mod job_list;
mod menu;
mod settings_panel;
mod tour_overlay;

use std::path::{Path, PathBuf};
use std::time::Instant;

use egui::{Align, ComboBox, Layout, Rect, ScrollArea, Ui};

use crate::app_state::AppState;
use crate::format::OutputFormat;
use crate::i18n::{Lang, Msg, ignored_summary, t};
use crate::settings::Settings;
use crate::tour::{Tour, TourEvent, TourStep};

pub use app::OcriaApp;

const SECTION_SPACING: f32 = 10.0;
const ITEM_SPACING: f32 = 12.0;

/// What the user asked for during a frame. `show` only reports it; [`OcriaApp`] does the work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiAction {
    /// Files dropped on the window.
    AddFiles(Vec<PathBuf>),
    /// Open the file picker.
    BrowseFiles,
    /// Open the folder picker for the destination.
    ChooseDestination,
    /// The user chose another output format.
    SetFormat(OutputFormat),
    /// Remove the finished rows.
    ClearFinished,
    /// Show the folder that holds this output file.
    RevealOutput(PathBuf),
    /// Run `lit models pull ocria-nano`.
    InstallModel,
    /// Run `cargo install liteparse …`: the user validated it, in the dialog of the first
    /// launch or with the banner button.
    InstallLiteParse,
    /// The user answered "not now" to the question about installing LiteParse.
    SkipLiteParseInstall,
    /// Stop the running `cargo install`.
    CancelLiteParseInstall,
    /// Detect `lit` and the model again.
    RecheckEngine,
    /// Open the file picker for the LiteParse executable.
    ChooseLitPath,
    /// Open the settings window.
    OpenSettings,
    /// Open the help window.
    OpenHelp,
    /// Start the demo tour.
    StartTour,
    /// A button of the demo tour callout.
    Tour(TourEvent),
    /// A setting was edited in the settings window.
    SettingsChanged,
}

/// Where the demo tour finds the widgets it points at, as drawn during the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Highlights {
    /// The drop zone (absent while the engine banner replaces it).
    pub drop_zone: Option<Rect>,
    /// The format drop-down.
    pub format: Option<Rect>,
    /// The destination button.
    pub destination: Option<Rect>,
    /// The ☰ button.
    pub menu: Option<Rect>,
}

/// Everything `show` draws from.
#[derive(Debug, Default)]
pub struct UiModel {
    /// Jobs, notice and engine status.
    pub state: AppState,
    /// The user settings.
    pub settings: Settings,
    /// The settings window is open.
    pub settings_open: bool,
    /// The help window is open.
    pub help_open: bool,
    /// The running demo tour and the moment it started.
    pub tour: Option<(Tour, Instant)>,
    /// Rectangles recorded by the last `show`.
    pub highlights: Highlights,
    /// Settings typed in the settings window that are not valid, so not stored (yet).
    settings_draft: settings_panel::SettingsDraft,
}

impl UiModel {
    /// A model with an empty job list, an engine still being checked and nothing open.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }
}

/// Draws the main screen into `ui` and returns what the user did.
///
/// Records where the tour targets were drawn in `model.highlights`. Changes nothing else in the
/// model but what the user edits in the settings window and closes it with: the caller applies the
/// returned actions.
pub fn show(ui: &mut Ui, model: &mut UiModel) -> Vec<UiAction> {
    let mut actions = Vec::new();
    model.highlights = Highlights::default();
    egui::CentralPanel::default_margins().show(ui, |ui| {
        show_header(ui, model, &mut actions);
        ui.add_space(SECTION_SPACING);
        show_options(ui, model, &mut actions);
        ui.add_space(SECTION_SPACING);
        show_intake(ui, model, &mut actions);
        show_notice(ui, model);
        ui.add_space(SECTION_SPACING);
        show_jobs(ui, model, &mut actions);
    });
    actions.extend(settings_panel::show_settings(ui.ctx(), model));
    help::show_help(ui.ctx(), model);
    actions.extend(install_dialog::show_install_dialog(ui.ctx(), model));
    // Drawn last, once the tour targets of this frame are known.
    actions.extend(tour_overlay::show_tour(ui.ctx(), model));
    actions
}

/// Title and ☰ button.
fn show_header(ui: &mut Ui, model: &mut UiModel, actions: &mut Vec<UiAction>) {
    ui.horizontal(|ui| {
        ui.heading(t(model.settings.language, Msg::AppTitle));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            actions.extend(menu::show_menu(ui, model));
        });
    });
}

/// Format drop-down and destination button.
fn show_options(ui: &mut Ui, model: &mut UiModel, actions: &mut Vec<UiAction>) {
    let lang = model.settings.language;
    ui.horizontal(|ui| {
        ui.label(t(lang, Msg::FormatLabel));
        let mut format = model.settings.output_format;
        let combo = ComboBox::from_id_salt("output-format")
            .selected_text(format_name(lang, format))
            .show_ui(ui, |ui| {
                for choice in OutputFormat::ALL {
                    ui.selectable_value(&mut format, choice, format_name(lang, choice));
                }
            });
        // The drop-down is named after the format it shows: that is its visible text.
        let combo = combo.response.accessible_name(format_name(lang, format));
        model.highlights.format = Some(combo.rect);
        if format != model.settings.output_format {
            actions.push(UiAction::SetFormat(format));
        }

        ui.add_space(ITEM_SPACING);
        ui.label(t(lang, Msg::DestinationLabel));
        let destination = &model.settings.destination;
        let button = ui
            .button(format!("📁 {}", short_path(destination)))
            .on_hover_text(destination.display().to_string());
        model.highlights.destination = Some(button.rect);
        if button.clicked() {
            actions.push(UiAction::ChooseDestination);
        }
    });
}

/// The drop zone, or the engine banner while PDFs cannot be converted, plus the dropped files.
fn show_intake(ui: &mut Ui, model: &mut UiModel, actions: &mut Vec<UiAction>) {
    let lang = model.settings.language;
    let touring = model.tour.is_some();
    // The tour points at the drop zone even when the engine is not ready.
    if model.state.can_convert() || touring {
        let hovering = !touring && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let zone = drop_zone::show(ui, lang, model.settings.max_files, hovering, !touring);
        model.highlights.drop_zone = Some(zone.rect);
        if zone.clicked {
            actions.push(UiAction::BrowseFiles);
        }
    } else {
        actions.extend(engine_banner::show(ui, lang, &model.state.engine));
    }

    if !touring {
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            actions.push(UiAction::AddFiles(dropped));
        }
    }
}

/// How many files the last drop refused, and why.
fn show_notice(ui: &mut Ui, model: &UiModel) {
    if let Some(notice) = model.state.notice {
        let text = ignored_summary(
            model.settings.language,
            notice.not_pdf,
            notice.duplicates,
            notice.over_limit,
        );
        ui.label(egui::RichText::new(text).small().weak());
    }
}

/// The job rows, or the simulated batch on the last step of the demo tour.
fn show_jobs(ui: &mut Ui, model: &UiModel, actions: &mut Vec<UiAction>) {
    let lang = model.settings.language;
    if let Some((tour, started)) = &model.tour
        && tour.step() == TourStep::Menu
    {
        scrolling_list(ui, |ui| {
            job_list::show_simulated(ui, lang, started.elapsed());
        });
        return;
    }
    if model.state.has_finished() {
        // `horizontal` caps the height of the row: a bare right-to-left layout would take it all.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.link(t(lang, Msg::ClearFinished)).clicked() {
                    actions.push(UiAction::ClearFinished);
                }
            });
        });
    }
    scrolling_list(ui, |ui| {
        actions.extend(job_list::show(ui, lang, &model.state.jobs));
    });
}

fn scrolling_list(ui: &mut Ui, add_rows: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .id_salt("jobs")
        .auto_shrink([false, true])
        .show(ui, add_rows);
}

/// The translated name of an output format.
fn format_name(lang: Lang, format: OutputFormat) -> &'static str {
    t(
        lang,
        match format {
            OutputFormat::Markdown => Msg::FormatMarkdown,
            OutputFormat::Text => Msg::FormatText,
            OutputFormat::Json => Msg::FormatJson,
        },
    )
}

/// A folder for a button label: `…/Documents`, or the whole path when it is already short.
fn short_path(path: &Path) -> String {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if parent.parent().is_some() => {
            format!("…{}{}", std::path::MAIN_SEPARATOR, name.to_string_lossy())
        }
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_paths_keep_only_their_last_folder() {
        assert_eq!(
            short_path(Path::new("/home/me/Documents")),
            format!("…{}Documents", std::path::MAIN_SEPARATOR)
        );
    }

    #[test]
    fn short_paths_are_shown_whole() {
        assert_eq!(short_path(Path::new("/out")), "/out");
        assert_eq!(short_path(Path::new("/")), "/");
    }

    #[test]
    fn format_names_come_from_the_catalogue() {
        assert_eq!(format_name(Lang::En, OutputFormat::Text), "Text");
        assert_eq!(format_name(Lang::Fr, OutputFormat::Text), "Texte");
        assert_eq!(format_name(Lang::Fr, OutputFormat::Json), "JSON");
    }
}
