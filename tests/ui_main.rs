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

/// A model whose user already answered the question about installing LiteParse, so that the
/// dialog of the first launch does not cover the screen these tests look at.
fn model(engine: EngineStatus, language: Lang) -> UiModel {
    let mut model = UiModel::new(Settings {
        language,
        destination: PathBuf::from("/tmp/out"),
        liteparse_install_asked: true,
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

const INSTALL_COMMAND: &str = "cargo install liteparse --version =2.26.0 --locked";
const DIALOG_TITLE: &str = "Install LiteParse?";

/// A first launch: LiteParse is missing and the user was not asked yet.
fn first_launch(language: Lang) -> UiModel {
    let mut m = model(EngineStatus::LitMissing, language);
    m.settings.liteparse_install_asked = false;
    m
}

fn actions_of<'a>(harness: &'a Harness<'static, Frame>) -> &'a [UiAction] {
    &harness.state().1
}

#[test]
fn missing_lit_banner_offers_to_install_liteparse() {
    let mut h = harness(model(EngineStatus::LitMissing, Lang::En));
    h.run();
    assert!(h.query_by_label(DIALOG_TITLE).is_none());
    h.get_by_label("Install LiteParse").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::InstallLiteParse));
    assert!(!actions_of(&h).contains(&UiAction::RecheckEngine));
}

#[test]
fn a_lit_that_is_not_liteparse_gets_the_install_button_but_no_first_launch_question() {
    // Installing LiteParse puts a `lit` in cargo's folder, and the first LiteParse that is
    // found wins: this banner needs the same way out as the one for a missing `lit`.
    let mut m = model(EngineStatus::NotLiteParse, Lang::En);
    m.settings.liteparse_install_asked = false;
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label(DIALOG_TITLE).is_none());
    assert!(h.query_by_label("Retry").is_some());
    h.get_by_label("Install LiteParse").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::InstallLiteParse));
    assert!(!actions_of(&h).contains(&UiAction::RecheckEngine));
}

#[test]
fn installing_liteparse_banner_shows_the_last_line_and_a_cancel_button() {
    let mut h = harness(model(
        EngineStatus::InstallingLiteParse {
            last_line: "Compiling liteparse v2.26.0".into(),
        },
        Lang::En,
    ));
    // The spinner repaints forever, so the layout never "settles".
    h.run_steps(3);
    assert!(
        h.query_by_label("Installing LiteParse… this can take several minutes")
            .is_some()
    );
    assert!(h.query_by_label("Compiling liteparse v2.26.0").is_some());
    assert!(h.query_by_label("Install LiteParse").is_none());
    assert!(h.query_by_label("Retry").is_none());
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(actions_of(&h).contains(&UiAction::CancelLiteParseInstall));
}

#[test]
fn failed_liteparse_install_shows_the_message_and_retries_the_install() {
    let mut h = harness(model(
        EngineStatus::LiteParseInstallFailed {
            message: "error: failed to compile `liteparse v2.26.0`".into(),
        },
        Lang::En,
    ));
    h.run();
    assert!(
        h.query_by_label("LiteParse could not be installed")
            .is_some()
    );
    assert!(
        h.query_by_label("error: failed to compile `liteparse v2.26.0`")
            .is_some()
    );
    h.get_by_label("Retry").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::InstallLiteParse));
}

#[test]
fn missing_cargo_says_that_rust_is_required_and_retries_the_install() {
    let mut h = harness(model(EngineStatus::CargoMissing, Lang::En));
    h.run();
    assert!(
        h.query_by_label("Rust is required to install LiteParse")
            .is_some()
    );
    assert!(h.query_by_label("https://rustup.rs").is_some());
    assert!(h.query_by_label(DROP_TITLE_EN).is_none());
    h.get_by_label("Retry").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::InstallLiteParse));
}

#[test]
fn the_new_banners_are_translated() {
    for (engine, texts) in [
        (
            EngineStatus::LitMissing,
            &["Installer LiteParse", "Réessayer"][..],
        ),
        (
            EngineStatus::NotLiteParse,
            &["Installer LiteParse", "Réessayer"][..],
        ),
        (
            EngineStatus::CargoMissing,
            &["Rust est nécessaire pour installer LiteParse", "Réessayer"][..],
        ),
        (
            EngineStatus::LiteParseInstallFailed {
                message: "boom".into(),
            },
            &["LiteParse n'a pas pu être installé", "Réessayer"][..],
        ),
    ] {
        let mut h = harness(model(engine.clone(), Lang::Fr));
        h.run();
        for text in texts {
            assert!(h.query_by_label(text).is_some(), "{engine:?}: {text:?}");
        }
    }
    let mut h = harness(model(
        EngineStatus::InstallingLiteParse {
            last_line: String::new(),
        },
        Lang::Fr,
    ));
    h.run_steps(3);
    assert!(
        h.query_by_label("Installation de LiteParse… cela peut prendre plusieurs minutes")
            .is_some()
    );
    assert!(h.query_by_label("Annuler").is_some());
}

#[test]
fn a_first_launch_without_liteparse_asks_before_anything_runs() {
    let mut h = harness(first_launch(Lang::En));
    h.run();
    for text in [
        DIALOG_TITLE,
        INSTALL_COMMAND,
        "Install",
        "Not now",
        "Nothing else on this computer is changed.",
    ] {
        assert!(
            h.query_all_by_label_contains(text).next().is_some(),
            "missing {text:?}"
        );
    }
    // Showing the question runs nothing: only a click does.
    assert!(actions_of(&h).is_empty(), "{:?}", actions_of(&h));
}

#[test]
fn the_dialog_names_what_the_command_needs_in_both_languages() {
    // Both hosts in one phrase: the banner under the dialog links to a github.com page, so the
    // bare host name would match it and prove nothing about the dialog.
    for (language, words) in [
        (
            Lang::En,
            [
                "crates.io and github.com",
                "cargo",
                "CMake",
                "Microsoft C++ Build Tools",
            ],
        ),
        (
            Lang::Fr,
            [
                "crates.io et github.com",
                "cargo",
                "CMake",
                "Microsoft C++ Build Tools",
            ],
        ),
    ] {
        let mut h = harness(first_launch(language));
        h.run();
        for word in words {
            assert!(
                h.query_all_by_label_contains(word).next().is_some(),
                "{language:?}: {word}"
            );
        }
    }
}

#[test]
fn the_dialog_is_in_french_for_a_french_user() {
    let mut h = harness(first_launch(Lang::Fr));
    h.run();
    for text in [
        "Installer LiteParse\u{a0}?",
        "Installer",
        "Pas maintenant",
        INSTALL_COMMAND,
    ] {
        assert!(
            h.query_all_by_label_contains(text).next().is_some(),
            "missing {text:?}"
        );
    }
    assert!(h.query_by_label(DIALOG_TITLE).is_none());
}

#[test]
fn validating_the_dialog_asks_to_install() {
    let mut h = harness(first_launch(Lang::En));
    h.run();
    h.get_by_label("Install").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::InstallLiteParse));
    assert!(!actions_of(&h).contains(&UiAction::SkipLiteParseInstall));
}

#[test]
fn not_now_declines_without_installing() {
    let mut h = harness(first_launch(Lang::En));
    h.run();
    h.get_by_label("Not now").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::SkipLiteParseInstall));
    assert!(!actions_of(&h).contains(&UiAction::InstallLiteParse));
}

#[test]
fn escape_declines_too() {
    let mut h = harness(first_launch(Lang::En));
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(actions_of(&h).contains(&UiAction::SkipLiteParseInstall));
    assert!(!actions_of(&h).contains(&UiAction::InstallLiteParse));
}

#[test]
fn a_click_outside_the_dialog_decides_nothing() {
    let mut h = harness(first_launch(Lang::En));
    h.run();
    click_at(&mut h, egui::pos2(20.0, 620.0));
    assert!(actions_of(&h).is_empty(), "{:?}", actions_of(&h));
    assert!(h.query_by_label(DIALOG_TITLE).is_some());
}

#[test]
fn the_screen_below_the_dialog_does_not_react() {
    let mut h = harness(first_launch(Lang::En));
    h.run();
    // The banner button is right under the dialog's backdrop: a real click must not reach it.
    let retry = h.get_by_label("Retry").rect().center();
    click_at(&mut h, retry);
    assert!(actions_of(&h).is_empty(), "{:?}", actions_of(&h));
}

#[test]
fn the_dialog_is_not_shown_again_once_answered() {
    let mut m = first_launch(Lang::En);
    m.settings.liteparse_install_asked = true;
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label(DIALOG_TITLE).is_none());
    assert!(h.query_by_label("Not now").is_none());
}

#[test]
fn the_dialog_waits_until_the_tour_is_closed() {
    let mut m = first_launch(Lang::En);
    m.tour = Some((Tour::default(), Instant::now()));
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label(DIALOG_TITLE).is_none());
    assert!(h.query_by_label("Not now").is_none());

    h.state_mut().0.tour = None;
    h.run();
    assert!(h.query_by_label(DIALOG_TITLE).is_some());
}

#[test]
fn the_dialog_only_asks_while_lit_is_missing() {
    for engine in [
        EngineStatus::Checking,
        EngineStatus::NotLiteParse,
        EngineStatus::ModelMissing,
        EngineStatus::ModelIncomplete,
        EngineStatus::CargoMissing,
        EngineStatus::LiteParseInstallFailed {
            message: "boom".into(),
        },
        ready(),
    ] {
        let mut m = first_launch(Lang::En);
        m.state.engine = engine.clone();
        let mut h = harness(m);
        h.run_steps(3);
        assert!(h.query_by_label(DIALOG_TITLE).is_none(), "{engine:?}");
    }
}

/// A real pointer click (not an accessibility action) at `pos`.
fn click_at(harness: &mut Harness<'static, Frame>, pos: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run_steps(3);
}
