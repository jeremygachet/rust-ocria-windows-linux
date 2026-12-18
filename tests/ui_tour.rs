//! The demo tour overlay and the first-launch behaviour, driven by `egui_kittest` (no real window).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ocria_nano_desktop::app_state::EngineStatus;
use ocria_nano_desktop::engine::search::SearchPlaces;
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::settings::Settings;
use ocria_nano_desktop::tour::{Tour, TourEvent, TourOutcome};
use ocria_nano_desktop::ui::{OcriaApp, UiAction, UiModel, show};
use tempfile::TempDir;

/// The UI model plus every action `show` returned so far.
type Frame = (UiModel, Vec<UiAction>);

const DROP_ZONE_STEP: &str = "Drop your PDFs here, or click to browse.";
const FORMAT_STEP: &str = "Choose Markdown, Text or JSON.";
const MENU_STEP: &str = "Settings, help and this tour live here.";
const TOUR_TEXTS: [&str; 4] = [
    DROP_ZONE_STEP,
    FORMAT_STEP,
    "Pick the folder where results are written.",
    MENU_STEP,
];

fn settings(language: Lang) -> Settings {
    Settings {
        language,
        destination: PathBuf::from("/tmp/out"),
        // A `lit` that cannot exist keeps the engine check away from the real `PATH`.
        lit_path: Some(PathBuf::from("/nonexistent/lit")),
        ..Settings::default()
    }
}

/// A model with the engine ready and a tour at its first step.
fn touring_model(language: Lang) -> UiModel {
    let mut model = UiModel::new(settings(language));
    model.state.engine = EngineStatus::Ready {
        version: "2.26.0".into(),
    };
    model.tour = Some((Tour::default(), Instant::now()));
    model
}

/// Renders `show` and, like `OcriaApp`, feeds the tour buttons back into the tour.
fn harness(model: UiModel) -> Harness<'static, Frame> {
    Harness::builder()
        .with_size(egui::vec2(560.0, 640.0))
        .build_ui_state(
            |ui, (model, actions)| {
                for action in show(ui, model) {
                    if let UiAction::Tour(event) = action
                        && let Some((tour, _)) = &mut model.tour
                        && tour.handle(event) == TourOutcome::Finished
                    {
                        model.tour = None;
                    }
                    actions.push(action);
                }
            },
            (model, Vec::new()),
        )
}

/// Clicks the callout button `label` and lets the next frames draw the result.
///
/// The last tour step animates the simulated batch, so a fixed number of frames is used rather
/// than waiting for the UI to settle.
fn press<S>(harness: &mut Harness<'static, S>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

fn press_next_three_times(harness: &mut Harness<'static, Frame>) {
    for _ in 0..3 {
        press(harness, "Next");
    }
}

#[test]
fn a_fresh_tour_shows_the_first_step_and_its_counter() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    assert!(h.query_by_label(DROP_ZONE_STEP).is_some());
    assert!(h.query_by_label("1 / 4").is_some());
    assert!(h.query_by_label(FORMAT_STEP).is_none());
}

#[test]
fn back_is_disabled_on_the_first_step_only() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    assert!(h.get_by_label("Back").accesskit_node().is_disabled());
    press(&mut h, "Next");
    assert!(h.query_by_label(FORMAT_STEP).is_some());
    assert!(!h.get_by_label("Back").accesskit_node().is_disabled());
}

#[test]
fn next_three_times_reaches_the_last_step_with_a_finish_button() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    press_next_three_times(&mut h);
    assert!(h.query_by_label(MENU_STEP).is_some());
    assert!(h.query_by_label("4 / 4").is_some());
    assert!(h.query_by_label("Finish").is_some());
    assert!(h.query_by_label("Next").is_none());
}

#[test]
fn back_returns_to_the_previous_step() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    press(&mut h, "Next");
    press(&mut h, "Back");
    assert!(h.query_by_label(DROP_ZONE_STEP).is_some());
    assert!(h.query_by_label("1 / 4").is_some());
}

#[test]
fn finish_closes_the_overlay() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    press_next_three_times(&mut h);
    press(&mut h, "Finish");
    assert!(h.state().1.contains(&UiAction::Tour(TourEvent::Next)));
    assert!(h.state().0.tour.is_none());
    h.run();
    for text in TOUR_TEXTS {
        assert!(h.query_by_label(text).is_none(), "{text:?} is still shown");
    }
}

#[test]
fn the_last_step_lists_the_simulated_batch() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    press_next_three_times(&mut h);
    for name in ["report.pdf", "invoice.pdf", "scan.pdf"] {
        assert!(h.query_by_label(name).is_some(), "missing {name}");
    }
}

#[test]
fn the_callout_stays_on_screen_and_off_the_widget_it_points_at() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(560.0, 640.0));
    for step in 0..4 {
        let highlights = h.state().0.highlights;
        let target = [
            highlights.drop_zone,
            highlights.format,
            highlights.destination,
            highlights.menu,
        ][step]
            .expect("the target of the step was drawn");
        for label in [TOUR_TEXTS[step], "Skip", "Back"] {
            let rect = h.get_by_label(label).rect();
            assert!(
                screen.contains_rect(rect),
                "step {step}: {label:?} {rect:?}"
            );
            assert!(!rect.intersects(target), "step {step}: {label:?} {rect:?}");
        }
        if step < 3 {
            press(&mut h, "Next");
        }
    }
}

#[test]
fn skip_reports_a_skip_event() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    press(&mut h, "Skip");
    assert!(h.state().1.contains(&UiAction::Tour(TourEvent::Skip)));
    assert!(h.state().0.tour.is_none());
}

#[test]
fn the_callout_is_translated() {
    let mut h = harness(touring_model(Lang::Fr));
    h.run();
    assert!(
        h.query_by_label("Déposez vos PDF ici, ou cliquez pour les choisir.")
            .is_some()
    );
    for label in ["Précédent", "Suivant", "Passer"] {
        assert!(h.query_by_label(label).is_some(), "missing {label:?}");
    }
    assert!(h.query_by_label(DROP_ZONE_STEP).is_none());
}

#[test]
fn nothing_of_the_tour_shows_once_it_was_seen() {
    let mut model = touring_model(Lang::En);
    model.tour = None;
    model.settings.demo_tour_seen = true;
    let mut h = harness(model);
    h.run();
    for text in TOUR_TEXTS.into_iter().chain(["1 / 4", "Skip", "Next"]) {
        assert!(h.query_by_label(text).is_none(), "{text:?} is shown");
    }
}

#[test]
fn the_overlay_blocks_the_widgets_below_it() {
    // Without a tour, the destination button works...
    let mut model = touring_model(Lang::En);
    model.tour = None;
    let mut h = harness(model);
    h.run();
    click_destination(&mut h);
    assert!(h.state().1.contains(&UiAction::ChooseDestination));

    // ...and with the tour open, the dimmed layer takes the click.
    let mut h = harness(touring_model(Lang::En));
    h.run();
    click_destination(&mut h);
    assert!(!h.state().1.contains(&UiAction::ChooseDestination));
}

#[test]
fn the_callout_stays_usable_after_a_click_on_the_dimmed_layer() {
    let mut h = harness(touring_model(Lang::En));
    h.run();
    // The bottom of the window is dimmed and far from the callout.
    click_at(&mut h, egui::pos2(280.0, 620.0));
    press(&mut h, "Next");
    assert!(h.query_by_label(FORMAT_STEP).is_some());
}

/// A real pointer click (not an accessibility action) on the destination button.
fn click_destination(harness: &mut Harness<'static, Frame>) {
    let Some(target) = harness.state().0.highlights.destination else {
        panic!("the destination button was not drawn");
    };
    click_at(harness, target.center());
}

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

/// An app on a temporary settings file, as `OcriaApp::new` would build it from `settings`, but
/// that never looks for the `lit` of this computer.
fn app(settings: Settings, dir: &TempDir) -> Harness<'static, OcriaApp> {
    let app = OcriaApp::with_places(
        egui::Context::default(),
        settings,
        Some(dir.path().join("settings.toml")),
        SearchPlaces::default(),
    );
    let mut harness = Harness::builder()
        .with_size(egui::vec2(560.0, 640.0))
        .build_ui_state(|ui, app: &mut OcriaApp| app.update(ui), app);
    wait_for_the_engine_check(&mut harness);
    harness
}

/// Steps the app until the background engine check has reported, so no spinner keeps repainting.
///
/// The check runs on a thread whose speed depends on the machine (a slow `PATH` lookup on
/// Windows), so tests that wait for the UI to settle must not race it.
fn wait_for_the_engine_check(harness: &mut Harness<'static, OcriaApp>) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while harness.state().model().state.engine == EngineStatus::Checking {
        assert!(Instant::now() < deadline, "the engine check never finished");
        std::thread::sleep(Duration::from_millis(10));
        harness.step();
    }
}

fn saved_settings(dir: &TempDir) -> Settings {
    Settings::load_from(&dir.path().join("settings.toml"))
}

#[test]
fn the_tour_starts_on_the_first_launch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = app(settings(Lang::En), &dir);
    h.run();
    assert!(h.state().model().tour.is_some());
    assert!(h.query_by_label(DROP_ZONE_STEP).is_some());
    assert!(h.query_by_label("1 / 4").is_some());
}

#[test]
fn the_tour_does_not_start_once_it_was_seen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let seen = Settings {
        demo_tour_seen: true,
        ..settings(Lang::En)
    };
    let mut h = app(seen, &dir);
    h.run();
    assert!(h.state().model().tour.is_none());
    assert!(h.query_by_label("1 / 4").is_none());
}

#[test]
fn finishing_the_tour_marks_it_as_seen_and_saves_the_settings() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = app(settings(Lang::En), &dir);
    h.run();
    for _ in 0..3 {
        press(&mut h, "Next");
    }
    assert!(!saved_settings(&dir).demo_tour_seen);
    press(&mut h, "Finish");
    assert!(h.state().model().tour.is_none());
    assert!(h.state().model().settings.demo_tour_seen);
    assert!(saved_settings(&dir).demo_tour_seen);
}

#[test]
fn skipping_the_tour_marks_it_as_seen_and_saves_the_settings() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = app(settings(Lang::En), &dir);
    h.run();
    press(&mut h, "Skip");
    assert!(h.state().model().tour.is_none());
    assert!(saved_settings(&dir).demo_tour_seen);
}

#[test]
fn start_tour_replays_it_from_the_first_step() {
    let dir = tempfile::tempdir().expect("tempdir");
    let seen = Settings {
        demo_tour_seen: true,
        ..settings(Lang::En)
    };
    let mut h = app(seen, &dir);
    h.run();
    h.state_mut().dispatch(UiAction::StartTour);
    h.run();
    assert!(h.query_by_label(DROP_ZONE_STEP).is_some());
    assert!(h.query_by_label("1 / 4").is_some());
    // Replaying keeps the tour marked as seen.
    assert!(h.state().model().settings.demo_tour_seen);
}
