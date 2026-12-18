//! The ☰ menu, the settings window and the help window, driven by `egui_kittest` (no real window).

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ocria_nano_desktop::app_state::EngineStatus;
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::settings::{MAX_FILES_RANGE, PARALLELISM_RANGE, Settings};
use ocria_nano_desktop::ui::{UiAction, UiModel, show};

/// The UI model plus every action `show` returned so far.
type Frame = (UiModel, Vec<UiAction>);

fn ready() -> EngineStatus {
    EngineStatus::Ready {
        version: "2.26.0".into(),
    }
}

fn model(language: Lang) -> UiModel {
    let mut model = UiModel::new(Settings {
        language,
        destination: PathBuf::from("/tmp/out"),
        demo_tour_seen: true,
        ..Settings::default()
    });
    model.state.engine = ready();
    model
}

fn model_with_settings_open(language: Lang) -> UiModel {
    let mut model = model(language);
    model.settings_open = true;
    model
}

/// Renders `show` and, like `OcriaApp`, opens the windows the menu asks for.
fn harness(model: UiModel) -> Harness<'static, Frame> {
    Harness::builder()
        .with_size(egui::vec2(560.0, 640.0))
        .build_ui_state(
            |ui, (model, actions)| {
                for action in show(ui, model) {
                    match action {
                        UiAction::OpenSettings => model.settings_open = true,
                        UiAction::OpenHelp => model.help_open = true,
                        _ => {}
                    }
                    actions.push(action);
                }
            },
            (model, Vec::new()),
        )
}

fn open_menu(h: &mut Harness<'static, Frame>) {
    h.get_by_label("☰").click();
    h.run();
}

fn model_of<'a>(h: &'a Harness<'static, Frame>) -> &'a UiModel {
    &h.state().0
}

fn actions_of<'a>(h: &'a Harness<'static, Frame>) -> &'a [UiAction] {
    &h.state().1
}

fn type_into(h: &mut Harness<'static, Frame>, field: &str, text: &str) {
    let node = h.get_by_label(field);
    node.focus();
    node.type_text(text);
    h.run();
}

/// How many times the settings window asked to save so far.
fn reports(h: &Harness<'static, Frame>) -> usize {
    actions_of(h)
        .iter()
        .filter(|action| **action == UiAction::SettingsChanged)
        .count()
}

/// Moves the focus to the field called `other`, which ends the edit of the field left behind.
fn leave_for(h: &mut Harness<'static, Frame>, other: &str) {
    h.get_by_label(other).focus();
    h.run();
}

/// Presses the mouse button on the middle of `field` and moves right by `by` points.
fn drag_right(h: &mut Harness<'static, Frame>, field: &str, by: f32) -> egui::Pos2 {
    let start = h.get_by_label(field).rect().center();
    h.hover_at(start);
    h.run();
    h.drag_at(start);
    h.run_steps(2);
    let end = start + egui::vec2(by, 0.0);
    h.hover_at(end);
    h.run_steps(2);
    end
}

#[test]
fn the_menu_lists_settings_help_and_the_demo() {
    let mut h = harness(model(Lang::En));
    h.run();
    for entry in ["Settings", "Help", "Show demo"] {
        assert!(h.query_by_label(entry).is_none(), "{entry} shown too early");
    }
    open_menu(&mut h);
    for entry in ["Settings", "Help", "Show demo"] {
        assert!(h.query_by_label(entry).is_some(), "{entry} missing");
    }
}

#[test]
fn the_menu_entry_settings_opens_the_settings_window() {
    let mut h = harness(model(Lang::En));
    h.run();
    assert!(h.query_by_label("Parallel conversions").is_none());
    open_menu(&mut h);
    h.get_by_label("Settings").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::OpenSettings));
    assert!(model_of(&h).settings_open);
    // The menu closed after the click: "Settings" is now the title of the window, and only that.
    h.get_by_label("Settings");
    h.get_by_label("Parallel conversions");
}

#[test]
fn the_menu_entry_help_opens_the_help_window() {
    let mut h = harness(model(Lang::En));
    h.run();
    assert!(h.query_by_label("How it works").is_none());
    open_menu(&mut h);
    h.get_by_label("Help").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::OpenHelp));
    assert!(model_of(&h).help_open);
    assert!(h.query_by_label("How it works").is_some());
}

#[test]
fn the_menu_entry_demo_starts_the_tour() {
    let mut h = harness(model(Lang::En));
    h.run();
    open_menu(&mut h);
    h.get_by_label("Show demo").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::StartTour));
    assert!(!model_of(&h).settings_open && !model_of(&h).help_open);
}

#[test]
fn the_menu_button_no_longer_opens_the_settings_by_itself() {
    let mut h = harness(model(Lang::En));
    h.run();
    open_menu(&mut h);
    assert!(actions_of(&h).is_empty());
    assert!(!model_of(&h).settings_open);
}

#[test]
fn the_menu_is_in_french_when_the_language_is_french() {
    let mut h = harness(model(Lang::Fr));
    h.run();
    open_menu(&mut h);
    for entry in ["Réglages", "Aide", "Visite guidée"] {
        assert!(h.query_by_label(entry).is_some(), "{entry} missing");
    }
    assert!(h.query_by_label("Settings").is_none());
}

#[test]
fn an_invalid_page_list_is_flagged_and_not_stored() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    assert!(h.query_by_label("Invalid value").is_none());
    type_into(&mut h, "Pages to convert", "1-");
    assert!(h.query_by_label("Invalid value").is_some());
    assert_eq!(model_of(&h).settings.target_pages, "");
    assert!(!actions_of(&h).contains(&UiAction::SettingsChanged));
}

#[test]
fn a_valid_page_list_follows_the_typing_and_is_reported_when_the_field_is_left() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-5");
    type_into(&mut h, "Pages to convert", ",10");
    // The setting follows every keystroke, but nothing is written yet.
    assert_eq!(model_of(&h).settings.target_pages, "1-5,10");
    assert!(h.query_by_label("Invalid value").is_none());
    assert_eq!(reports(&h), 0);

    leave_for(&mut h, "PDF password");
    assert_eq!(reports(&h), 1);
    h.run_steps(3);
    assert_eq!(reports(&h), 1, "the edit is reported once");
}

#[test]
fn pressing_enter_reports_a_typed_value() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-5");
    assert_eq!(reports(&h), 0);

    h.key_press(egui::Key::Enter);
    h.run();

    assert_eq!(model_of(&h).settings.target_pages, "1-5");
    assert_eq!(reports(&h), 1);
}

#[test]
fn leaving_a_field_after_a_valid_value_and_an_invalid_ending_reports_the_valid_value() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-5");
    type_into(&mut h, "Pages to convert", ",");
    assert!(h.query_by_label("Invalid value").is_some());
    assert_eq!(reports(&h), 0);

    leave_for(&mut h, "PDF password");

    // The last valid text is what stays stored, so that is what gets saved.
    assert_eq!(model_of(&h).settings.target_pages, "1-5");
    assert_eq!(reports(&h), 1);
    assert!(h.query_by_label("Invalid value").is_some());
}

#[test]
fn an_invalid_entry_is_never_reported_even_when_the_field_is_left() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-");
    leave_for(&mut h, "PDF password");
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(reports(&h), 0);
    assert_eq!(model_of(&h).settings.target_pages, "");
}

#[test]
fn leaving_a_field_that_was_not_edited_reports_nothing() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Pages to convert").focus();
    h.run();
    leave_for(&mut h, "PDF password");
    leave_for(&mut h, "OCR language");
    assert_eq!(reports(&h), 0);
}

#[test]
fn a_value_typed_right_before_closing_the_window_is_reported() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-5");
    assert_eq!(reports(&h), 0);

    h.get_by_label("Close").click();
    h.run();

    assert!(!model_of(&h).settings_open);
    assert_eq!(model_of(&h).settings.target_pages, "1-5");
    assert_eq!(reports(&h), 1);
}

#[test]
fn dragging_a_count_is_reported_when_the_mouse_button_is_released() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();

    let end = drag_right(&mut h, "Parallel conversions", 30.0);

    // The number follows the mouse, but nothing is written while the button is down.
    assert!(model_of(&h).settings.parallelism > 2);
    assert_eq!(reports(&h), 0);

    h.drop_at(end);
    h.run_steps(2);
    assert_eq!(reports(&h), 1);
    h.run_steps(3);
    assert_eq!(reports(&h), 1, "the edit is reported once");
}

#[test]
fn a_typed_count_is_reported_when_the_field_is_left() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Parallel conversions").click();
    h.run();
    h.get_by_label("Parallel conversions").type_text("5");
    h.run();
    assert_eq!(model_of(&h).settings.parallelism, 5);
    assert_eq!(reports(&h), 0);

    h.key_press(egui::Key::Enter);
    h.run();

    assert_eq!(model_of(&h).settings.parallelism, 5);
    assert_eq!(reports(&h), 1);
}

#[test]
fn clicking_into_a_count_and_out_again_reports_nothing() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Maximum PDFs at once").click();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(model_of(&h).settings.max_files, 10);
    assert_eq!(reports(&h), 0);
}

#[test]
fn finishing_an_invalid_page_list_stores_it_and_clears_the_warning() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-");
    assert!(h.query_by_label("Invalid value").is_some());
    type_into(&mut h, "Pages to convert", "5");
    assert_eq!(model_of(&h).settings.target_pages, "1-5");
    assert!(h.query_by_label("Invalid value").is_none());
}

#[test]
fn an_invalid_ocr_language_is_flagged_and_not_stored() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "OCR language", "FRA");
    assert!(h.query_by_label("Invalid value").is_some());
    assert_eq!(model_of(&h).settings.ocr_language, "eng");
}

#[test]
fn a_valid_ocr_language_is_stored() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("OCR language")
        .set_text_value_accesskit("fra+eng");
    h.run();
    assert_eq!(model_of(&h).settings.ocr_language, "fra+eng");
    assert!(h.query_by_label("Invalid value").is_none());
    assert!(actions_of(&h).contains(&UiAction::SettingsChanged));
}

#[test]
fn an_emptied_ocr_language_is_flagged_and_keeps_the_last_valid_one() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("OCR language").set_text_value_accesskit("");
    h.run();
    assert!(h.query_by_label("Invalid value").is_some());
    assert_eq!(model_of(&h).settings.ocr_language, "eng");
}

#[test]
fn closing_the_window_drops_an_unfinished_entry() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "Pages to convert", "1-");
    assert!(h.query_by_label("Invalid value").is_some());
    h.get_by_label("Close").click();
    h.run();
    assert!(!model_of(&h).settings_open);
    h.state_mut().0.settings_open = true;
    h.run();
    assert!(h.query_by_label("Invalid value").is_none());
}

#[test]
fn the_password_is_kept_in_the_settings_and_hidden_on_screen() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    type_into(&mut h, "PDF password", "s3cret");
    assert_eq!(model_of(&h).settings.password, "s3cret");
    assert_eq!(reports(&h), 0);
    leave_for(&mut h, "OCR language");
    assert_eq!(reports(&h), 1);
    assert!(h.query_by_value("s3cret").is_none());
    assert!(h.query_by_label_contains("s3cret").is_none());
}

#[test]
fn the_counts_are_clamped_to_their_ranges() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Parallel conversions")
        .set_value_accesskit(99.0);
    h.get_by_label("Maximum PDFs at once")
        .set_value_accesskit(99_999.0);
    h.run();
    assert_eq!(model_of(&h).settings.parallelism, *PARALLELISM_RANGE.end());
    assert_eq!(model_of(&h).settings.max_files, *MAX_FILES_RANGE.end());

    h.get_by_label("Parallel conversions")
        .set_value_accesskit(0.0);
    h.get_by_label("Maximum PDFs at once")
        .set_value_accesskit(0.0);
    h.run();
    assert_eq!(
        model_of(&h).settings.parallelism,
        *PARALLELISM_RANGE.start()
    );
    assert_eq!(model_of(&h).settings.max_files, *MAX_FILES_RANGE.start());
    assert!(actions_of(&h).contains(&UiAction::SettingsChanged));
}

#[test]
fn changing_the_parallelism_is_reported_once() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Parallel conversions")
        .set_value_accesskit(3.0);
    h.run();
    assert_eq!(model_of(&h).settings.parallelism, 3);
    let reports = actions_of(&h)
        .iter()
        .filter(|action| **action == UiAction::SettingsChanged)
        .count();
    assert_eq!(reports, 1);
}

#[test]
fn an_untouched_settings_window_reports_nothing() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.run_steps(3);
    assert!(actions_of(&h).is_empty(), "{:?}", actions_of(&h));
}

#[test]
fn switching_to_french_relabels_the_window_and_the_menu() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Language").click();
    h.run();
    h.get_by_label("Français").click();
    // The grid of the window lays itself out again with the longer French labels.
    h.run_steps(8);
    assert_eq!(model_of(&h).settings.language, Lang::Fr);
    assert!(actions_of(&h).contains(&UiAction::SettingsChanged));
    // The window follows on the next frame: its title and its labels are French.
    assert!(h.query_by_label("Conversions en parallèle").is_some());
    assert!(h.query_by_label("Parallel conversions").is_none());
    open_menu(&mut h);
    // "Réglages" is both the window title and the menu entry.
    assert_eq!(h.query_all_by_label("Réglages").count(), 2);
    assert!(h.query_by_label("Aide").is_some());
    assert!(h.query_by_label("Visite guidée").is_some());
    assert!(h.query_by_label("Help").is_none());
}

#[test]
fn the_language_picker_shows_the_current_language_by_its_own_name() {
    let mut h = harness(model_with_settings_open(Lang::Fr));
    h.run();
    assert_eq!(
        h.get_by_label("Langue").value().as_deref(),
        Some("Français")
    );
}

#[test]
fn the_default_lit_path_is_automatic() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    assert!(h.query_by_label("Automatic (PATH)").is_some());
    assert!(h.query_by_label("Browse…").is_some());
}

#[test]
fn unticking_automatic_asks_for_a_file() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Automatic (PATH)").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::ChooseLitPath));
    // Nothing is chosen yet: the setting is unchanged.
    assert_eq!(model_of(&h).settings.lit_path, None);
}

#[test]
fn browse_asks_for_a_file() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Browse…").click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::ChooseLitPath));
}

#[test]
fn a_chosen_lit_path_is_shown_and_ticking_automatic_forgets_it() {
    let mut m = model_with_settings_open(Lang::En);
    m.settings.lit_path = Some(PathBuf::from("/opt/liteparse/lit"));
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("/opt/liteparse/lit").is_some());
    h.get_by_label("Automatic (PATH)").click();
    h.run();
    assert_eq!(model_of(&h).settings.lit_path, None);
    assert!(actions_of(&h).contains(&UiAction::SettingsChanged));
    assert!(h.query_by_label("/opt/liteparse/lit").is_none());
}

#[test]
fn a_ready_engine_is_described_in_the_settings() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    assert!(
        h.query_by_label("LiteParse found (version 2.26.0)")
            .is_some()
    );
    assert!(h.query_by_label("OCRia-nano model installed").is_some());
    assert!(h.query_by_label("Install the OCRia-nano model").is_none());
}

#[test]
fn a_missing_model_can_be_installed_from_the_settings() {
    let mut m = model_with_settings_open(Lang::En);
    m.state.engine = EngineStatus::ModelMissing;
    let mut h = harness(m);
    h.run();
    // The main screen shows the same banner below the window, which covers it. The window is the
    // one drawn last.
    assert_eq!(
        h.query_all_by_label("The OCRia-nano model is not installed")
            .count(),
        2
    );
    assert_eq!(
        h.query_all_by_label("Install the OCRia-nano model").count(),
        2
    );
    h.query_all_by_label("Install the OCRia-nano model")
        .last()
        .expect("the install button")
        .click();
    h.run();
    assert!(actions_of(&h).contains(&UiAction::InstallModel));
}

#[test]
fn a_missing_lit_is_reported_in_the_settings() {
    let mut m = model_with_settings_open(Lang::En);
    m.state.engine = EngineStatus::LitMissing;
    // Already answered: the dialog of the first launch would cover the window under test.
    m.settings.liteparse_install_asked = true;
    let mut h = harness(m);
    h.run();
    assert_eq!(
        h.query_all_by_label("LiteParse (`lit`) was not found")
            .count(),
        2
    );
}

#[test]
fn the_settings_window_closes_with_its_button() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    h.get_by_label("Close").click();
    h.run();
    assert!(!model_of(&h).settings_open);
    assert!(h.query_by_label("Parallel conversions").is_none());
}

#[test]
fn the_destination_stays_on_the_main_screen_only() {
    let mut h = harness(model_with_settings_open(Lang::En));
    h.run();
    assert_eq!(h.query_all_by_label("Destination").count(), 1);
}

#[test]
fn the_help_window_has_one_section_per_topic() {
    let mut m = model(Lang::En);
    m.help_open = true;
    let mut h = harness(m);
    h.run();
    for title in [
        "How it works",
        "Installing LiteParse and the model",
        "Output formats",
        "Settings explained",
        "Troubleshooting",
    ] {
        assert!(h.query_by_label(title).is_some(), "missing section {title}");
    }
    assert!(h.query_by_label("Read the full user guide").is_some());
}

#[test]
fn the_help_sections_open_and_close() {
    let mut m = model(Lang::En);
    m.help_open = true;
    let mut h = harness(m);
    h.run();
    let first_line = "Markdown: structured text with headings and tables. This is the default.";
    assert!(h.query_by_label_contains(first_line).is_none());
    h.get_by_label("Output formats").click();
    h.run();
    assert!(h.query_by_label_contains(first_line).is_some());
    h.get_by_label("Output formats").click();
    h.run();
    assert!(h.query_by_label_contains(first_line).is_none());
}

#[test]
fn the_help_window_is_in_french_when_the_language_is_french() {
    let mut m = model(Lang::Fr);
    m.help_open = true;
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("Fonctionnement").is_some());
    assert!(
        h.query_by_label("Lire le guide d'utilisation complet")
            .is_some()
    );
    assert!(h.query_by_label("How it works").is_none());
}

#[test]
fn the_help_window_closes_with_its_button() {
    let mut m = model(Lang::En);
    m.help_open = true;
    let mut h = harness(m);
    h.run();
    h.get_by_label("Close").click();
    h.run();
    assert!(!model_of(&h).help_open);
    assert!(h.query_by_label("How it works").is_none());
}

#[test]
fn closed_windows_draw_nothing() {
    let mut h = harness(model(Lang::En));
    h.run();
    assert!(h.query_by_label("Parallel conversions").is_none());
    assert!(h.query_by_label("How it works").is_none());
}

#[test]
fn the_settings_window_stays_usable_next_to_the_help_window() {
    let mut m = model_with_settings_open(Lang::En);
    m.help_open = true;
    let mut h = harness(m);
    h.run();
    assert!(h.query_by_label("Parallel conversions").is_some());
    assert!(h.query_by_label("How it works").is_some());
}
