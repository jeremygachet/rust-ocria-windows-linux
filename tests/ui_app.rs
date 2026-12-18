//! The whole application (UI, queue, engine checks, settings file) driven through `egui_kittest`
//! against the fake `lit` executable.

#![cfg(feature = "fake-lit")]

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use egui::DroppedFile;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ocria_nano_desktop::app_state::{EngineStatus, JobState};
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::settings::Settings;
use ocria_nano_desktop::ui::{OcriaApp, UiAction};
use support::fake_lit_in;
use tempfile::TempDir;

/// Generous upper bound for anything that should happen "soon" on a loaded machine.
const PATIENCE: Duration = Duration::from_secs(30);
const DROP_TITLE: &str = "Drop PDFs here or click to browse";
const INSTALL_BUTTON: &str = "Install the OCRia-nano model";
/// Closing the window must stop `lit` at once; the fake one would run for 30 s.
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(2);

/// Everything one scenario needs on disk.
struct Scenario {
    dir: TempDir,
    destination: PathBuf,
    settings_path: PathBuf,
    lit: PathBuf,
}

impl Scenario {
    /// A fake `lit` configured by `conf`, an empty destination and a settings file location.
    fn new(conf: &str) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let lit_dir = dir.path().join("bin");
        fs::create_dir(&lit_dir).expect("create the lit folder");
        let destination = dir.path().join("out");
        fs::create_dir(&destination).expect("create the destination");
        let lit = fake_lit_in(&lit_dir, conf);
        Self {
            settings_path: dir.path().join("config").join("settings.toml"),
            dir,
            destination,
            lit,
        }
    }

    fn settings(&self) -> Settings {
        Settings {
            language: Lang::En,
            destination: self.destination.clone(),
            lit_path: Some(self.lit.clone()),
            // A first launch opens the demo tour, which ignores drops; these scenarios are about
            // an app that was already used.
            demo_tour_seen: true,
            ..Settings::default()
        }
    }

    fn app(&self) -> Harness<'static, OcriaApp> {
        let app = OcriaApp::with_settings(
            egui::Context::default(),
            self.settings(),
            Some(self.settings_path.clone()),
        );
        Harness::builder()
            .with_size(egui::vec2(560.0, 640.0))
            .build_ui_state(|ui, app: &mut OcriaApp| app.update(ui), app)
    }

    /// A PDF stand-in whose content steers what the fake `lit` does.
    fn pdf(&self, name: &str, content: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, content).expect("write the pdf");
        path
    }
}

/// Steps the app until `done` holds, so that the background threads get the time to answer.
fn wait_until(
    harness: &mut Harness<'static, OcriaApp>,
    what: &str,
    done: impl Fn(&OcriaApp) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        harness.step();
        if done(harness.state()) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}; engine: {:?}",
            harness.state().model().state.engine
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn wait_for_engine(harness: &mut Harness<'static, OcriaApp>, expected: &EngineStatus) {
    wait_until(harness, &format!("{expected:?}"), |app| {
        app.model().state.engine == *expected
    });
}

fn ready() -> EngineStatus {
    EngineStatus::Ready {
        version: "2.26.0".into(),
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

fn drop_file(harness: &mut Harness<'static, OcriaApp>, path: &Path) {
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(Dropped(path.to_path_buf())));
}

#[test]
fn the_drop_zone_appears_once_the_engine_is_ready() {
    let scenario = Scenario::new("models=installed");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());
    app.run();
    assert!(app.query_by_label(DROP_TITLE).is_some());
}

#[test]
fn a_dropped_pdf_is_converted_into_the_destination() {
    let scenario = Scenario::new("models=installed");
    let pdf = scenario.pdf("Relevé été 2026 (copie).pdf", "OK");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());

    drop_file(&mut app, &pdf);
    wait_until(&mut app, "the conversion to end", |app| {
        matches!(
            app.model().state.jobs.as_slice(),
            [row] if matches!(row.state, JobState::Done { .. })
        )
    });

    let output = scenario.destination.join("Relevé été 2026 (copie).md");
    let written = fs::read_to_string(&output).expect("the output file exists");
    let first_argument = written
        .lines()
        .next()
        .expect("the fake lit lists its arguments");
    assert_eq!(
        Path::new(first_argument),
        fs::canonicalize(&pdf).expect("canonicalize")
    );
    assert!(written.contains("ocria-nano"));
    assert_eq!(
        app.state().model().state.jobs[0].state,
        JobState::Done { output }
    );
}

#[test]
fn files_are_ignored_while_the_engine_is_not_ready() {
    let scenario = Scenario::new("help=llvm");
    let pdf = scenario.pdf("early.pdf", "OK");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &EngineStatus::NotLiteParse);

    drop_file(&mut app, &pdf);
    app.step();
    assert!(app.state().model().state.jobs.is_empty());
    assert_eq!(app.state().model().state.notice, None);
}

#[test]
fn a_missing_model_is_installed_from_the_banner() {
    let scenario = Scenario::new("models=missing");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);
    app.run();
    assert!(app.query_by_label(DROP_TITLE).is_none());

    app.get_by_label(INSTALL_BUTTON).click();
    app.run_steps(2);
    assert!(matches!(
        app.state().model().state.engine,
        EngineStatus::Installing { .. }
    ));
    wait_for_engine(&mut app, &ready());
    app.run();
    assert!(app.query_by_label(DROP_TITLE).is_some());
}

#[test]
fn a_failed_install_can_be_retried() {
    let scenario = Scenario::new("models=missing\npull=fail");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);

    app.get_by_label(INSTALL_BUTTON).click();
    app.run_steps(2);
    wait_until(&mut app, "the install to fail", |app| {
        matches!(
            &app.model().state.engine,
            EngineStatus::InstallFailed { message } if message.contains("network unreachable")
        )
    });
    app.run();
    assert!(app.query_by_label("Installation failed").is_some());

    // The network is back.
    fs::write(
        scenario.lit.with_file_name("fake_lit.conf"),
        "models=missing",
    )
    .expect("conf");
    app.get_by_label("Retry").click();
    app.run_steps(2);
    wait_for_engine(&mut app, &ready());
}

#[test]
fn the_chosen_format_is_saved() {
    let scenario = Scenario::new("models=installed");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());
    app.run();

    app.get_by_label("Markdown").click();
    app.run();
    app.get_by_label("JSON").click();
    app.run();

    let saved = fs::read_to_string(&scenario.settings_path).expect("the settings were saved");
    assert!(saved.contains("output_format = \"json\""), "{saved}");
}

#[test]
fn the_ignored_notice_schedules_its_own_removal() {
    let scenario = Scenario::new("models=installed");
    let note = scenario.pdf("note.txt", "not a PDF");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());

    drop_file(&mut app, &note);
    wait_until(&mut app, "the notice to appear", |app| {
        app.model().state.notice.is_some()
    });
    app.run();

    // Without this repaint the notice would stay on screen until the user moves the mouse.
    let delay = app.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(delay < Duration::from_secs(60), "next repaint in {delay:?}");
}

#[test]
fn a_new_lit_path_triggers_a_new_detection() {
    let scenario = Scenario::new("models=installed");
    let other = Scenario::new("models=missing");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());

    app.state_mut().model_mut().settings.lit_path = Some(other.lit.clone());
    app.state_mut().dispatch(UiAction::SettingsChanged);
    assert_eq!(app.state().model().state.engine, EngineStatus::Checking);
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);
}

#[test]
fn a_setting_edited_in_the_settings_window_is_saved() {
    let scenario = Scenario::new("models=installed");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());
    app.run();

    app.get_by_label("☰").click();
    app.run();
    app.get_by_label("Settings").click();
    app.run();
    app.get_by_label("Parallel conversions")
        .set_value_accesskit(4.0);
    app.run();

    assert_eq!(app.state().model().settings.parallelism, 4);
    let saved = fs::read_to_string(&scenario.settings_path).expect("the settings were saved");
    assert!(saved.contains("parallelism = 4"), "{saved}");
}

#[test]
fn a_count_dragged_in_the_settings_window_is_written_once_the_mouse_is_released() {
    let scenario = Scenario::new("models=installed");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());
    app.run();
    app.get_by_label("☰").click();
    app.run();
    app.get_by_label("Settings").click();
    app.run();

    let start = app.get_by_label("Parallel conversions").rect().center();
    app.hover_at(start);
    app.run();
    app.drag_at(start);
    app.run_steps(2);
    let end = start + egui::vec2(30.0, 0.0);
    app.hover_at(end);
    app.run_steps(2);

    // The number follows the mouse, but the file is not rewritten on every frame of the drag.
    let dragged = app.state().model().settings.parallelism;
    assert!(dragged > 2, "{dragged}");
    assert!(
        !scenario.settings_path.exists(),
        "written while the mouse button is still down"
    );

    app.drop_at(end);
    app.run_steps(2);
    let saved = fs::read_to_string(&scenario.settings_path).expect("the settings were saved");
    assert!(
        saved.contains(&format!("parallelism = {dragged}")),
        "{saved}"
    );
}

#[test]
fn unchanged_lit_path_keeps_the_engine_status() {
    let scenario = Scenario::new("models=installed");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());

    app.state_mut().dispatch(UiAction::SettingsChanged);
    assert_eq!(app.state().model().state.engine, ready());
    let saved = fs::read_to_string(&scenario.settings_path).expect("the settings were saved");
    assert!(saved.contains("parallelism = 2"), "{saved}");
}

#[test]
fn closing_the_app_stops_a_running_conversion() {
    let scenario = Scenario::new("models=installed");
    let pdf = scenario.pdf("slow.pdf", "SLEEP");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &ready());

    drop_file(&mut app, &pdf);
    wait_until(&mut app, "the conversion to start", |app| {
        matches!(
            app.model().state.jobs.as_slice(),
            [row] if matches!(row.state, JobState::Converting { .. })
        )
    });

    let started = Instant::now();
    app.state_mut().shutdown();
    assert!(
        started.elapsed() < SHUTDOWN_DEADLINE,
        "shutdown took {:?}",
        started.elapsed()
    );
    let leftovers: Vec<_> = fs::read_dir(&scenario.destination)
        .expect("read the destination")
        .collect();
    assert!(
        leftovers.is_empty(),
        "partial output left behind: {leftovers:?}"
    );
}

#[test]
fn closing_the_app_stops_a_running_model_download() {
    let scenario = Scenario::new("models=missing\npull=sleep");
    let mut app = scenario.app();
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);

    app.get_by_label(INSTALL_BUTTON).click();
    app.run_steps(2);
    // The last progress line means that `lit models pull` is running, in the middle of its wait.
    wait_for_engine(
        &mut app,
        &EngineStatus::Installing {
            last_line: "Installing ONNX Runtime".into(),
        },
    );

    let started = Instant::now();
    app.state_mut().shutdown();
    assert!(
        started.elapsed() < SHUTDOWN_DEADLINE,
        "shutdown took {:?}",
        started.elapsed()
    );
    let conf = fs::read_to_string(scenario.lit.with_file_name("fake_lit.conf")).expect("conf");
    assert!(
        !conf.contains("models=installed"),
        "the download was not stopped: {conf}"
    );
}
