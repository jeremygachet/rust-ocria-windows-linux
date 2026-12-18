//! Rendering tests of the main window, driven by `egui_kittest` (no real window).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::DroppedFile;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ocria_nano_desktop::app_state::{EngineStatus, IgnoredNotice, JobRow, JobState};
use ocria_nano_desktop::engine::ConversionError;
use ocria_nano_desktop::format::OutputFormat;
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::queue::{JobError, JobId};
use ocria_nano_desktop::settings::Settings;
use ocria_nano_desktop::theme::Palette;
use ocria_nano_desktop::tour::{Tour, TourEvent};
use ocria_nano_desktop::ui::{UiAction, UiModel, show};

/// The UI model plus every action `show` returned so far.
type Frame = (UiModel, Vec<UiAction>);

const DROP_TITLE_EN: &str = "Drop PDFs here or click to browse";

fn ready() -> EngineStatus {
    EngineStatus::Ready {
        version: "2.26.0".into(),
    }
}

fn model(engine: EngineStatus, language: Lang) -> UiModel {
    let mut model = UiModel::new(Settings {
        language,
        destination: PathBuf::from("/tmp/out"),
        ..Settings::default()
    });
    model.state.engine = engine;
    model
}

fn harness(model: UiModel) -> Harness<'static, Frame> {
    Harness::builder()
        .with_size(egui::vec2(560.0, 640.0))
        .build_ui_state(
            |ui, (model, actions)| actions.extend(show(ui, model)),
            (model, Vec::new()),
        )
}

fn row(id: u64, name: &str, state: JobState) -> JobRow {
    JobRow {
        id: JobId(id),
        input: PathBuf::from(format!("/in/{name}")),
        state,
    }
}

fn done(output: &str) -> JobState {
    JobState::Done {
        output: PathBuf::from(output),
    }
}

/// A dropped file that only knows its path.
#[derive(Debug)]
struct Dropped(PathBuf);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("not readable in tests".into())
    }
}

fn drop_file(harness: &mut Harness<'static, Frame>, path: &str) {
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(Dropped(PathBuf::from(path))));
}

#[test]
fn main_screen_shows_core_widgets_in_english() {
    let mut h = harness(model(ready(), Lang::En));
    h.run();
    for label in [DROP_TITLE_EN, "Markdown", "Destination", "☰"] {
        assert!(h.query_by_label(label).is_some(), "missing label {label:?}");
    }
}

#[test]
fn main_screen_in_french() {
    let mut h = harness(model(ready(), Lang::Fr));
    h.run();
    assert!(
        h.query_by_label("Déposez vos PDF ici ou cliquez pour les choisir")
            .is_some()
    );
    assert!(h.query_by_label(DROP_TITLE_EN).is_none());
}

#[test]
fn drop_zone_shows_the_file_limit() {
    let mut m = model(ready(), Lang::En);
    m.settings.max_files = 7;
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("up to 7 files at once").is_some());
}

#[test]
fn engine_banner_replaces_drop_zone_when_model_missing() {
    let mut h = harness(model(EngineStatus::ModelMissing, Lang::En));
    h.run();
    assert!(h.query_by_label(DROP_TITLE_EN).is_none());
    h.get_by_label("Install the OCRia-nano model").click();
    h.run();
    assert!(h.state().1.contains(&UiAction::InstallModel));
}

#[test]
fn missing_lit_banner_explains_the_install_and_offers_a_retry() {
    let mut h = harness(model(EngineStatus::LitMissing, Lang::En));
    h.run();
    assert!(
        h.query_by_label("LiteParse (`lit`) was not found")
            .is_some()
    );
    assert!(h.query_by_label(DROP_TITLE_EN).is_none());
    h.get_by_label("Retry").click();
    h.run();
    assert!(h.state().1.contains(&UiAction::RecheckEngine));
}

#[test]
fn incomplete_model_banner_offers_the_install() {
    let mut h = harness(model(EngineStatus::ModelIncomplete, Lang::En));
    h.run();
    h.get_by_label("Install the OCRia-nano model").click();
    h.run();
    assert!(h.state().1.contains(&UiAction::InstallModel));
}

#[test]
fn installing_banner_shows_the_last_progress_line_and_no_button() {
    let mut h = harness(model(
        EngineStatus::Installing {
            last_line: "Downloading rec.onnx".into(),
        },
        Lang::En,
    ));
    // The spinner repaints forever, so the layout never "settles".
    h.run_steps(3);
    assert!(h.query_by_label("Installing OCRia-nano…").is_some());
    assert!(h.query_by_label("Downloading rec.onnx").is_some());
    assert!(h.query_by_label("Install the OCRia-nano model").is_none());
    assert!(h.query_by_label("Retry").is_none());
}

#[test]
fn failed_install_shows_the_message_and_retries_the_install() {
    let mut h = harness(model(
        EngineStatus::InstallFailed {
            message: "error: network unreachable".into(),
        },
        Lang::En,
    ));
    h.run();
    assert!(h.query_by_label("Installation failed").is_some());
    assert!(h.query_by_label("error: network unreachable").is_some());
    h.get_by_label("Retry").click();
    h.run();
    assert!(h.state().1.contains(&UiAction::InstallModel));
}

#[test]
fn checking_banner_replaces_the_drop_zone() {
    let mut h = harness(model(EngineStatus::Checking, Lang::En));
    h.run_steps(3);
    assert!(h.query_by_label("Checking LiteParse…").is_some());
    assert!(h.query_by_label(DROP_TITLE_EN).is_none());
}

#[test]
fn failed_row_shows_details() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(
        1,
        "broken.pdf",
        JobState::Failed {
            error: JobError::Conversion(ConversionError::Failed {
                code: Some(2),
                stderr_tail: "boom".into(),
            }),
        },
    ));
    let mut h = harness(m);
    h.run();
    assert!(
        h.query_by_label("boom").is_none(),
        "details start collapsed"
    );
    h.get_by_label("Details").click();
    h.run();
    assert!(h.query_by_label("boom").is_some());
    assert!(h.query_by_label("Details from LiteParse").is_some());
}

#[test]
fn missing_destination_failure_has_no_stderr_section() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(
        1,
        "a.pdf",
        JobState::Failed {
            error: JobError::DestinationMissing,
        },
    ));
    let mut h = harness(m);
    h.run();
    h.get_by_label("Details").click();
    h.run();
    assert!(
        h.query_by_label("The destination folder does not exist.")
            .is_some()
    );
    assert!(h.query_by_label("Details from LiteParse").is_none());
}

#[test]
fn a_failure_without_lit_is_explained_in_the_user_language() {
    for (language, reason) in [
        (
            Lang::En,
            "LiteParse is not available. Check the engine status in the settings.",
        ),
        (
            Lang::Fr,
            "LiteParse n'est pas disponible. Vérifiez l'état du moteur dans les réglages.",
        ),
    ] {
        let mut m = model(ready(), language);
        m.state.jobs.push(row(
            1,
            "a.pdf",
            JobState::Failed {
                error: JobError::Conversion(ConversionError::LitUnavailable),
            },
        ));
        let mut h = harness(m);
        h.run();
        h.get_by_label(if language == Lang::En {
            "Details"
        } else {
            "Détails"
        })
        .click();
        h.run();
        assert!(h.query_by_label(reason).is_some(), "{language:?}");
        // Nothing untranslated is left to show under the reason.
        assert!(h.query_by_label("Details from LiteParse").is_none());
        assert!(h.query_by_label("Détails fournis par LiteParse").is_none());
    }
}

#[test]
fn clear_finished_only_when_something_finished() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(1, "a.pdf", JobState::Waiting));
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("Clear finished").is_none());

    h.state_mut()
        .0
        .state
        .jobs
        .push(row(2, "b.pdf", done("/out/b.md")));
    h.run();
    h.get_by_label("Clear finished").click();
    h.run();
    assert!(h.state().1.contains(&UiAction::ClearFinished));
}

#[test]
fn rows_show_their_file_name_and_state() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(1, "waiting.pdf", JobState::Waiting));
    m.state.jobs.push(row(2, "done.pdf", done("/out/done.md")));
    let mut h = harness(m);
    h.run();
    for label in ["waiting.pdf", "⏳ Waiting", "done.pdf", "✔ Done", "done.md"] {
        assert!(h.query_by_label(label).is_some(), "missing label {label:?}");
    }
}

#[test]
fn file_names_line_up_whatever_the_state_of_the_row() {
    for language in [Lang::En, Lang::Fr] {
        let mut m = model(ready(), language);
        let busy = JobState::Converting {
            output: PathBuf::from("/out/busy.md"),
        };
        let failed = JobState::Failed {
            error: JobError::DestinationMissing,
        };
        m.state.jobs.push(row(1, "waiting.pdf", JobState::Waiting));
        m.state.jobs.push(row(2, "busy.pdf", busy));
        m.state.jobs.push(row(3, "done.pdf", done("/out/done.md")));
        m.state.jobs.push(row(4, "failed.pdf", failed));
        let mut h = harness(m);
        h.run_steps(3);

        let starts: Vec<f32> = ["waiting.pdf", "busy.pdf", "done.pdf", "failed.pdf"]
            .into_iter()
            .map(|name| h.get_by_label(name).rect().min.x)
            .collect();
        assert!(
            starts.iter().all(|x| (x - starts[0]).abs() < 0.5),
            "{language:?}: the names start at {starts:?}"
        );
    }
}

#[test]
fn converting_row_shows_a_spinner_state() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(
        1,
        "busy.pdf",
        JobState::Converting {
            output: PathBuf::from("/out/busy.md"),
        },
    ));
    let mut h = harness(m);
    h.run_steps(3);
    assert!(h.query_by_label("busy.pdf").is_some());
    assert!(h.query_by_label("Converting…").is_some());
}

#[test]
fn done_row_opens_the_output_folder() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(1, "a.pdf", done("/out/a.md")));
    let mut h = harness(m);
    h.run();
    h.get_by_label("Open folder").click();
    h.run();
    assert!(
        h.state()
            .1
            .contains(&UiAction::RevealOutput(PathBuf::from("/out/a.md")))
    );
}

#[test]
fn ignored_notice_is_shown_below_the_drop_zone() {
    let mut m = model(ready(), Lang::En);
    m.state.notice = Some(IgnoredNotice {
        not_pdf: 2,
        duplicates: 0,
        over_limit: 1,
    });
    let mut h = harness(m);
    h.run();
    assert!(
        h.query_by_label("3 files ignored: 2 not PDF, 1 over the limit")
            .is_some()
    );
}

#[test]
fn clicking_any_part_of_the_drop_zone_asks_to_browse() {
    // The arrow, the title and the hint are drawn on top of the zone: none may swallow the click.
    for label in ["⬆", DROP_TITLE_EN, "up to 10 files at once"] {
        let mut h = harness(model(ready(), Lang::En));
        h.run();
        h.get_by_label(label).click();
        h.run();
        assert!(
            h.state().1.contains(&UiAction::BrowseFiles),
            "clicking {label:?} did not ask to browse"
        );
    }
}

#[test]
fn clicking_the_destination_asks_to_choose_a_folder() {
    let mut h = harness(model(ready(), Lang::En));
    h.run();
    h.get_by_label_contains("📁").click();
    h.run();
    assert!(h.state().1.contains(&UiAction::ChooseDestination));
}

#[test]
fn picking_another_format_emits_set_format() {
    let mut h = harness(model(ready(), Lang::En));
    h.run();
    h.get_by_label("Markdown").click();
    h.run();
    h.get_by_label("JSON").click();
    h.run();
    assert!(
        h.state()
            .1
            .contains(&UiAction::SetFormat(OutputFormat::Json))
    );
}

#[test]
fn format_names_follow_the_language() {
    let mut m = model(ready(), Lang::Fr);
    m.settings.output_format = OutputFormat::Text;
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("Texte").is_some());
}

#[test]
fn dropped_files_become_an_add_files_action() {
    let mut h = harness(model(ready(), Lang::En));
    h.run();
    drop_file(&mut h, "/in/a.pdf");
    drop_file(&mut h, "/in/b.pdf");
    h.run();
    assert!(h.state().1.contains(&UiAction::AddFiles(vec![
        PathBuf::from("/in/a.pdf"),
        PathBuf::from("/in/b.pdf"),
    ])));
}

/// Whether the last frame filled the drop zone with its "active" colour: its highlight.
///
/// The idle zone has a fill of its own since the themes, so any fill no longer means "highlighted".
/// The harness draws in egui's dark mode, hence the dark palette.
fn drop_zone_highlighted(harness: &Harness<'static, Frame>) -> bool {
    let zone = harness
        .state()
        .0
        .highlights
        .drop_zone
        .expect("the drop zone is drawn");
    harness.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Rect(rect)
                if rect.rect == zone && rect.fill == Palette::DARK.drop_fill_active
        )
    })
}

fn hover_a_file(harness: &mut Harness<'static, Frame>) {
    harness.input_mut().hovered_files.push(egui::HoveredFile {
        path: Some(PathBuf::from("/in/a.pdf")),
        mime: String::new(),
    });
}

#[test]
fn a_file_dragged_over_the_window_highlights_the_drop_zone() {
    let mut h = harness(model(ready(), Lang::En));
    h.run();
    assert!(!drop_zone_highlighted(&h));

    // egui keeps repainting while a file hovers, so the layout never "settles".
    hover_a_file(&mut h);
    h.run_steps(3);
    assert!(drop_zone_highlighted(&h));

    // The file leaves the window.
    h.input_mut().hovered_files.clear();
    h.run();
    assert!(!drop_zone_highlighted(&h));
}

#[test]
fn no_highlight_for_a_hovering_file_while_the_tour_is_open() {
    let mut m = model(ready(), Lang::En);
    m.tour = Some((Tour::default(), Instant::now()));
    let mut h = harness(m);
    h.run();
    hover_a_file(&mut h);
    h.run_steps(3);
    assert!(!drop_zone_highlighted(&h));
}

#[test]
fn drops_are_ignored_while_the_tour_is_open() {
    let mut m = model(ready(), Lang::En);
    m.tour = Some((Tour::default(), Instant::now()));
    let mut h = harness(m);
    h.run();
    drop_file(&mut h, "/in/a.pdf");
    h.run();
    assert!(
        !h.state()
            .1
            .iter()
            .any(|action| matches!(action, UiAction::AddFiles(_)))
    );
}

#[test]
fn the_drop_zone_stays_visible_during_the_tour_even_without_lit() {
    let mut m = model(EngineStatus::LitMissing, Lang::En);
    m.tour = Some((Tour::default(), Instant::now()));
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label(DROP_TITLE_EN).is_some());
    h.get_by_label(DROP_TITLE_EN).click();
    h.run();
    assert!(!h.state().1.contains(&UiAction::BrowseFiles));
}

#[test]
fn highlights_cover_the_four_tour_targets() {
    let mut h = harness(model(ready(), Lang::En));
    h.run();
    let highlights = h.state().0.highlights;
    for (name, rect) in [
        ("drop zone", highlights.drop_zone),
        ("format", highlights.format),
        ("destination", highlights.destination),
        ("menu", highlights.menu),
    ] {
        let rect = rect.unwrap_or_else(|| panic!("no highlight rect for the {name}"));
        assert!(
            rect.width() > 0.0 && rect.height() > 0.0,
            "{name}: {rect:?}"
        );
    }
}

#[test]
fn no_drop_zone_highlight_while_the_banner_is_shown() {
    let mut h = harness(model(EngineStatus::ModelMissing, Lang::En));
    h.run();
    assert_eq!(h.state().0.highlights.drop_zone, None);
    assert!(h.state().0.highlights.menu.is_some());
}

#[test]
fn simulated_rows_replace_real_ones_on_the_last_tour_step() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(1, "real.pdf", JobState::Waiting));
    let mut tour = Tour::default();
    for _ in 0..3 {
        tour.handle(TourEvent::Next);
    }
    // Started "now": the simulation is in its first second, the first two files converting.
    m.tour = Some((tour, Instant::now() - Duration::from_millis(100)));
    let mut h = harness(m);
    h.run_steps(3);
    for name in ["report.pdf", "invoice.pdf", "scan.pdf"] {
        assert!(h.query_by_label(name).is_some(), "missing {name}");
    }
    assert!(h.query_by_label("real.pdf").is_none());
}

#[test]
fn real_rows_stay_visible_on_the_early_tour_steps() {
    let mut m = model(ready(), Lang::En);
    m.state.jobs.push(row(1, "real.pdf", JobState::Waiting));
    m.tour = Some((Tour::default(), Instant::now()));
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("real.pdf").is_some());
    assert!(h.query_by_label("report.pdf").is_none());
}
