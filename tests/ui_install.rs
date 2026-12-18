//! Installing LiteParse from the app: the question of the first launch, the banner and the
//! `cargo install` it starts, driven through `egui_kittest` against a fake `cargo`.

#![cfg(feature = "fake-lit")]

mod support;

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ocria_nano_desktop::app_state::EngineStatus;
use ocria_nano_desktop::engine::search::SearchPlaces;
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::settings::Settings;
use ocria_nano_desktop::ui::OcriaApp;
use support::{fake_cargo_in, fake_lit_in, wait_for_engine, wait_until};
use tempfile::TempDir;

const DIALOG_TITLE: &str = "Install LiteParse?";
const BANNER_BUTTON: &str = "Install LiteParse";
const MODEL_BUTTON: &str = "Install the OCRia-nano model";
const CARGO_ARGS: [&str; 5] = ["install", "liteparse", "--version", "=2.26.0", "--locked"];
/// Closing the window must stop `cargo` at once; the fake one would run for 30 s.
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(2);

/// Everything one scenario needs on disk: a computer without LiteParse, where `cargo` lives in
/// `<dir>/cargo-home/bin` (and `lit` will land), and a settings file location.
struct Scenario {
    dir: TempDir,
    settings_path: PathBuf,
    places: SearchPlaces,
}

impl Scenario {
    /// Without any `cargo`.
    fn without_cargo() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let cargo_home = dir.path().join("cargo-home");
        fs::create_dir_all(cargo_home.join("bin")).expect("create the cargo folder");
        fs::create_dir(dir.path().join("out")).expect("create the destination");
        Self {
            settings_path: dir.path().join("config").join("settings.toml"),
            places: SearchPlaces {
                path: None,
                cargo_home: Some(cargo_home),
                home: None,
            },
            dir,
        }
    }

    /// With a fake `cargo` scripted by `conf`; the `lit` it installs shares that script.
    fn new(conf: &str) -> Self {
        let scenario = Self::without_cargo();
        scenario.put_cargo(conf);
        scenario
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("cargo-home").join("bin")
    }

    fn put_cargo(&self, conf: &str) -> PathBuf {
        fake_cargo_in(&self.bin(), conf)
    }

    /// What the fake `cargo` recorded or left, by file name.
    fn trace(&self, name: &str) -> PathBuf {
        self.bin().join(name)
    }

    fn settings(&self) -> Settings {
        Settings {
            language: Lang::En,
            destination: self.dir.path().join("out"),
            // Not a first launch of the app: the demo tour is over.
            demo_tour_seen: true,
            ..Settings::default()
        }
    }

    fn app(&self) -> Harness<'static, OcriaApp> {
        self.app_with(self.settings())
    }

    fn app_with(&self, settings: Settings) -> Harness<'static, OcriaApp> {
        let app = OcriaApp::with_places(
            egui::Context::default(),
            settings,
            Some(self.settings_path.clone()),
            self.places.clone(),
        );
        Harness::builder()
            .with_size(egui::vec2(560.0, 640.0))
            .build_ui_state(|ui, app: &mut OcriaApp| app.update(ui), app)
    }

    fn saved_settings(&self) -> Settings {
        Settings::load_from(&self.settings_path)
    }

    fn cargo_was_run(&self) -> bool {
        self.trace("cargo_install.args").exists()
    }

    /// The arguments `cargo` received, one per line.
    fn cargo_arguments(&self) -> Vec<String> {
        fs::read_to_string(self.trace("cargo_install.args"))
            .expect("cargo was run")
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// Steps the app until the engine check has reported, then draws the settled screen.
fn settle(app: &mut Harness<'static, OcriaApp>, expected: &EngineStatus) {
    wait_for_engine(app, expected);
    app.run();
}

fn engine_of<'a>(app: &'a Harness<'static, OcriaApp>) -> &'a EngineStatus {
    &app.state().model().state.engine
}

#[test]
fn the_first_launch_asks_and_nothing_runs_until_the_user_says_yes() {
    let scenario = Scenario::new("models=missing\n");
    let mut app = scenario.app();
    settle(&mut app, &EngineStatus::LitMissing);

    assert!(app.query_by_label(DIALOG_TITLE).is_some());
    assert!(app.query_by_label("Not now").is_some());
    // The user has not answered: nothing was run and nothing was remembered.
    assert!(!scenario.cargo_was_run());
    assert!(!scenario.saved_settings().liteparse_install_asked);
    assert_eq!(engine_of(&app), &EngineStatus::LitMissing);
}

#[test]
fn not_now_is_remembered_and_leaves_the_banner_button() {
    let scenario = Scenario::new("models=missing\n");
    let mut app = scenario.app();
    settle(&mut app, &EngineStatus::LitMissing);

    app.get_by_label("Not now").click();
    app.run();

    assert!(app.query_by_label(DIALOG_TITLE).is_none());
    assert!(app.query_by_label(BANNER_BUTTON).is_some());
    assert!(scenario.saved_settings().liteparse_install_asked);
    assert!(!scenario.cargo_was_run());

    // The next launch does not ask again; the banner still offers it.
    let mut next = scenario.app_with(Settings::load_from(&scenario.settings_path));
    next.state_mut().model_mut().settings.demo_tour_seen = true;
    settle(&mut next, &EngineStatus::LitMissing);
    assert!(next.query_by_label(DIALOG_TITLE).is_none());
    assert!(next.query_by_label(BANNER_BUTTON).is_some());
}

#[test]
fn validating_the_dialog_installs_liteparse_and_the_model_banner_follows() {
    let scenario = Scenario::new("models=missing\n");
    let mut app = scenario.app();
    settle(&mut app, &EngineStatus::LitMissing);

    app.get_by_label("Install").click();
    app.run_steps(2);
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);
    app.run();

    assert_eq!(scenario.cargo_arguments(), CARGO_ARGS);
    assert!(scenario.saved_settings().liteparse_install_asked);
    assert!(app.query_by_label(DIALOG_TITLE).is_none());
    assert!(app.query_by_label(MODEL_BUTTON).is_some());
}

#[test]
fn after_not_now_the_banner_button_installs_without_asking_again() {
    let scenario = Scenario::new("models=installed\n");
    let mut app = scenario.app();
    settle(&mut app, &EngineStatus::LitMissing);
    app.get_by_label("Not now").click();
    app.run();

    app.get_by_label(BANNER_BUTTON).click();
    app.run_steps(2);
    wait_for_engine(
        &mut app,
        &EngineStatus::Ready {
            version: "2.26.0".into(),
        },
    );
    app.run();

    assert_eq!(scenario.cargo_arguments(), CARGO_ARGS);
    assert!(app.query_by_label(DIALOG_TITLE).is_none());
    assert!(
        app.query_by_label("Drop PDFs here or click to browse")
            .is_some()
    );
}

#[test]
fn a_lit_that_is_not_liteparse_is_replaced_from_the_banner_without_a_question() {
    let scenario = Scenario::new("models=missing\n");
    // LLVM's test runner, set as the executable: the one the app finds first.
    let llvm_dir = scenario.dir.path().join("llvm");
    fs::create_dir(&llvm_dir).expect("create the LLVM folder");
    let llvm = fake_lit_in(&llvm_dir, "help=llvm\n");
    let mut app = scenario.app_with(Settings {
        lit_path: Some(llvm),
        ..scenario.settings()
    });
    settle(&mut app, &EngineStatus::NotLiteParse);

    // The question of the first launch is for a computer without any `lit`.
    assert!(app.query_by_label(DIALOG_TITLE).is_none());
    assert!(!scenario.cargo_was_run());

    app.get_by_label(BANNER_BUTTON).click();
    app.run_steps(2);
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);
    app.run();

    assert_eq!(scenario.cargo_arguments(), CARGO_ARGS);
    assert!(app.query_by_label(MODEL_BUTTON).is_some());
}

#[test]
fn the_question_waits_for_the_demo_tour() {
    let scenario = Scenario::new("models=missing\n");
    let mut app = scenario.app_with(Settings {
        demo_tour_seen: false,
        ..scenario.settings()
    });
    settle(&mut app, &EngineStatus::LitMissing);

    assert!(app.query_by_label(DIALOG_TITLE).is_none());
    assert!(app.query_by_label("1 / 4").is_some());

    app.get_by_label("Skip").click();
    app.run();

    assert!(app.query_by_label("1 / 4").is_none());
    assert!(app.query_by_label(DIALOG_TITLE).is_some());
    assert!(!scenario.cargo_was_run());
}

#[test]
fn a_failed_install_shows_what_cargo_said_and_can_be_retried() {
    let scenario = Scenario::new("install=fail\nmodels=missing\n");
    let mut app = scenario.app_with(Settings {
        liteparse_install_asked: true,
        ..scenario.settings()
    });
    settle(&mut app, &EngineStatus::LitMissing);

    app.get_by_label(BANNER_BUTTON).click();
    app.run_steps(2);
    wait_until(&mut app, "the install to fail", |app| {
        matches!(
            &app.model().state.engine,
            EngineStatus::LiteParseInstallFailed { message }
                if message.contains("error: failed to compile")
        )
    });
    app.run();
    assert!(
        app.query_by_label("LiteParse could not be installed")
            .is_some()
    );
    // The whole tail of cargo is one label: its last line is the error.
    assert!(
        app.query_all_by_label_contains("error: failed to compile `liteparse v2.26.0`")
            .next()
            .is_some()
    );

    // The problem is fixed: the same button tries again.
    scenario.put_cargo("models=missing\n");
    app.get_by_label("Retry").click();
    app.run_steps(2);
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);
}

#[test]
fn without_cargo_the_banner_says_that_rust_is_required_and_retry_goes_on() {
    let scenario = Scenario::without_cargo();
    let mut app = scenario.app_with(Settings {
        liteparse_install_asked: true,
        ..scenario.settings()
    });
    settle(&mut app, &EngineStatus::LitMissing);

    app.get_by_label(BANNER_BUTTON).click();
    app.run_steps(2);
    wait_for_engine(&mut app, &EngineStatus::CargoMissing);
    app.run();
    assert!(
        app.query_by_label("Rust is required to install LiteParse")
            .is_some()
    );
    assert!(app.query_by_label("https://rustup.rs").is_some());

    // Rust gets installed meanwhile: its `cargo` is found where rustup puts it.
    scenario.put_cargo("models=missing\n");
    app.get_by_label("Retry").click();
    app.run_steps(2);
    wait_for_engine(&mut app, &EngineStatus::ModelMissing);
    assert_eq!(scenario.cargo_arguments(), CARGO_ARGS);
}

/// Starts the install of a `cargo` that hangs, and waits until its grandchild runs.
fn start_a_hanging_install(scenario: &Scenario, app: &mut Harness<'static, OcriaApp>) {
    settle(app, &EngineStatus::LitMissing);
    app.get_by_label(BANNER_BUTTON).click();
    app.run_steps(2);
    // The last progress line means that cargo runs, and the grandchild leaves its mark.
    wait_for_engine(
        app,
        &EngineStatus::InstallingLiteParse {
            last_line: "Compiling liteparse v2.26.0".into(),
        },
    );
    let started = scenario.trace("cargo_install.started");
    let give_up = Instant::now() + Duration::from_secs(20);
    while !started.exists() && Instant::now() < give_up {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(started.exists(), "the grandchild never ran");
}

#[test]
fn the_banner_shows_the_progress_and_cancel_kills_cargo_and_its_children() {
    let scenario = Scenario::new("install=sleep\n");
    let mut app = scenario.app_with(Settings {
        liteparse_install_asked: true,
        ..scenario.settings()
    });
    start_a_hanging_install(&scenario, &mut app);
    app.run_steps(3);
    assert!(
        app.query_by_label("Installing LiteParse… this can take several minutes")
            .is_some()
    );
    assert!(app.query_by_label("Compiling liteparse v2.26.0").is_some());

    app.get_by_label("Cancel").click();
    app.run_steps(2);
    // The check that follows a cancellation finds nothing: LiteParse is not installed.
    wait_for_engine(&mut app, &EngineStatus::LitMissing);
    thread::sleep(Duration::from_millis(4_500));

    assert!(
        !scenario.trace("cargo_install.late").exists(),
        "a child of cargo survived the cancellation"
    );
    assert!(
        !scenario
            .trace(&format!("lit{}", std::env::consts::EXE_SUFFIX))
            .exists()
    );
}

#[test]
fn closing_the_app_stops_a_running_installation() {
    let scenario = Scenario::new("install=sleep\n");
    let mut app = scenario.app_with(Settings {
        liteparse_install_asked: true,
        ..scenario.settings()
    });
    start_a_hanging_install(&scenario, &mut app);

    let started = Instant::now();
    app.state_mut().shutdown();
    assert!(
        started.elapsed() < SHUTDOWN_DEADLINE,
        "shutdown took {:?}",
        started.elapsed()
    );
    thread::sleep(Duration::from_millis(4_500));
    assert!(
        !scenario.trace("cargo_install.late").exists(),
        "a child of cargo survived the shutdown"
    );
}
