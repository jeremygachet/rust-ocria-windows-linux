//! The light and the dark theme in the main window and in the settings, driven by `egui_kittest`
//! (no real window).

use std::path::PathBuf;
use std::time::Instant;

use egui::{Color32, Rect, Shape, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ocria_nano_desktop::app_state::{EngineStatus, IgnoredNotice, JobRow, JobState};
use ocria_nano_desktop::engine::ConversionError;
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::queue::{JobError, JobId};
use ocria_nano_desktop::settings::Settings;
use ocria_nano_desktop::theme::{self, Palette, ThemeChoice, contrast_ratio};
use ocria_nano_desktop::tour::{Tour, TourEvent};
use ocria_nano_desktop::ui::{UiAction, UiModel, show};

/// The UI model plus every action `show` returned so far.
type Frame = (UiModel, Vec<UiAction>);

/// WCAG AA for normal text.
const TEXT_RATIO: f32 = 4.5;
/// WCAG AA for graphics, such as the arrow of the drop zone.
const GRAPHIC_RATIO: f32 = 3.0;

fn ready() -> EngineStatus {
    EngineStatus::Ready {
        version: "2.26.0".into(),
    }
}

fn model(theme: ThemeChoice, language: Lang) -> UiModel {
    let mut model = UiModel::new(Settings {
        language,
        theme,
        destination: PathBuf::from("/tmp/out"),
        demo_tour_seen: true,
        ..Settings::default()
    });
    model.state.engine = ready();
    model
}

/// Renders `show` like `OcriaApp` does under `theme`: the visuals of the app are installed and
/// the windows the menu asks for are opened.
fn harness(model: UiModel, theme: Theme) -> Harness<'static, Frame> {
    Harness::builder()
        .with_size(egui::vec2(560.0, 640.0))
        .with_theme(theme)
        .with_context_setup(|ctx| theme::apply(ctx, ThemeChoice::System))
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

/// `shape` and what it holds, groups flattened.
fn flatten<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| flatten(shape, out)),
        other => out.push(other),
    }
}

/// Every plain shape painted in the last frame, groups flattened, in paint order.
fn shapes<'a>(h: &'a Harness<'static, Frame>) -> Vec<&'a Shape> {
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

/// Whether `text` was painted in the last frame and lies within the area that shows it: a text
/// scrolled out of its window is painted but clipped away.
fn is_visible(h: &Harness<'static, Frame>, text: &str) -> bool {
    h.output().shapes.iter().any(|clipped| {
        let mut flat = Vec::new();
        flatten(&clipped.shape, &mut flat);
        flat.into_iter().any(|shape| {
            matches!(shape, Shape::Text(painted) if painted.galley.text() == text
                && clipped.clip_rect.contains_rect(
                    painted.galley.rect.translate(painted.pos.to_vec2())))
        })
    })
}

/// The fill of every rectangle painted in the last frame.
fn rect_fills(h: &Harness<'static, Frame>) -> Vec<Color32> {
    shapes(h)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) => Some(rect.fill),
            _ => None,
        })
        .collect()
}

/// A text painted on the screen.
#[derive(Debug)]
struct TextRun {
    text: String,
    color: Color32,
    rect: Rect,
}

/// The texts painted in the last frame, with the colour they end up in.
fn text_runs(h: &Harness<'static, Frame>) -> Vec<TextRun> {
    shapes(h)
        .into_iter()
        .filter_map(|shape| {
            let Shape::Text(text) = shape else {
                return None;
            };
            let from_galley = text
                .galley
                .job
                .sections
                .first()
                .map_or(Color32::PLACEHOLDER, |section| section.format.color);
            let color =
                text.override_text_color
                    .unwrap_or(if from_galley == Color32::PLACEHOLDER {
                        text.fallback_color
                    } else {
                        from_galley
                    });
            Some(TextRun {
                text: text.galley.text().to_owned(),
                color,
                rect: text.galley.rect.translate(text.pos.to_vec2()),
            })
        })
        .collect()
}

/// `color` as it looks over the opaque `background`.
fn over(color: Color32, background: Color32) -> Color32 {
    let keep = u16::from(255 - color.a());
    let blend =
        |front: u8, back: u8| (u16::from(front) + u16::from(back) * keep / 255).min(255) as u8;
    Color32::from_rgb(
        blend(color.r(), background.r()),
        blend(color.g(), background.g()),
        blend(color.b(), background.b()),
    )
}

/// Asserts that every text painted since the first one at or after `from` reads on what it sits
/// on: the fill of the drop zone inside the zone, the panel everywhere else.
fn assert_legible(h: &Harness<'static, Frame>, palette: Palette, from: usize, scenario: &str) {
    let zone = h.state().0.highlights.drop_zone;
    let runs = text_runs(h);
    assert!(runs.len() > from, "{scenario}: nothing was drawn");
    for run in &runs[from..] {
        let background = match zone {
            Some(zone) if zone.intersects(run.rect) => palette.drop_fill,
            _ => palette.panel,
        };
        let ratio = contrast_ratio(over(run.color, background), background);
        // The arrow of the drop zone is a glyph, but it is a graphic, not a text to read.
        let needed = if run.text == "⬆" {
            GRAPHIC_RATIO
        } else {
            TEXT_RATIO
        };
        assert!(
            ratio >= needed,
            "{scenario}: {:?} in {:?} is {ratio:.2}:1 on {background:?}",
            run.text,
            run.color
        );
    }
}

fn row(id: u64, name: &str, state: JobState) -> JobRow {
    JobRow {
        id: JobId(id),
        input: PathBuf::from(format!("/in/{name}")),
        state,
    }
}

/// One job in every state, one of them failed with details.
fn with_every_kind_of_job(mut model: UiModel) -> UiModel {
    model.state.jobs = vec![
        row(
            1,
            "done.pdf",
            JobState::Done {
                output: PathBuf::from("/out/done.md"),
            },
        ),
        row(
            2,
            "broken.pdf",
            JobState::Failed {
                error: JobError::Conversion(ConversionError::Failed {
                    code: Some(1),
                    stderr_tail: "Cannot parse the file".into(),
                }),
            },
        ),
        row(
            3,
            "running.pdf",
            JobState::Converting {
                output: PathBuf::from("/out/running.md"),
            },
        ),
        row(4, "queued.pdf", JobState::Waiting),
    ];
    model.state.notice = Some(IgnoredNotice {
        not_pdf: 1,
        duplicates: 1,
        over_limit: 1,
    });
    model
}

#[test]
fn the_light_theme_paints_a_light_blue_drop_zone_on_a_white_panel() {
    let mut h = harness(model(ThemeChoice::Light, Lang::En), Theme::Light);
    h.run();
    let fills = rect_fills(&h);
    assert!(
        fills.contains(&Color32::WHITE),
        "no white panel in {fills:?}"
    );
    assert!(
        fills.contains(&Palette::LIGHT.drop_fill),
        "no light blue zone in {fills:?}"
    );
    assert!(!fills.contains(&Palette::DARK.drop_fill));
}

#[test]
fn the_dark_theme_keeps_its_panel_and_paints_a_zone_of_its_own() {
    let mut h = harness(model(ThemeChoice::Dark, Lang::En), Theme::Dark);
    h.run();
    let fills = rect_fills(&h);
    assert!(fills.contains(&Palette::DARK.panel), "{fills:?}");
    assert!(fills.contains(&Palette::DARK.drop_fill), "{fills:?}");
    // Neither the white panel nor the light blue of the light theme.
    assert!(!fills.contains(&Color32::WHITE));
    assert!(!fills.contains(&Palette::LIGHT.drop_fill));
}

#[test]
fn the_zone_turns_to_its_stronger_blue_while_a_file_hovers_the_window() {
    let mut h = harness(model(ThemeChoice::Light, Lang::En), Theme::Light);
    h.run();
    h.input_mut().hovered_files.push(egui::HoveredFile {
        path: Some(PathBuf::from("/in/a.pdf")),
        mime: String::new(),
    });
    h.run_steps(3);
    let fills = rect_fills(&h);
    assert!(
        fills.contains(&Palette::LIGHT.drop_fill_active),
        "{fills:?}"
    );
    assert!(!fills.contains(&Palette::LIGHT.drop_fill), "{fills:?}");
}

#[test]
fn the_light_main_window_is_legible() {
    let mut h = harness(
        with_every_kind_of_job(model(ThemeChoice::Light, Lang::En)),
        Theme::Light,
    );
    // A running job shows a spinner, which keeps repainting.
    h.run_steps(3);
    assert_legible(&h, Palette::LIGHT, 0, "main window");
}

#[test]
fn the_light_engine_banners_are_legible() {
    for engine in [
        EngineStatus::LitMissing,
        EngineStatus::NotLiteParse,
        EngineStatus::ModelMissing,
        EngineStatus::ModelIncomplete,
        EngineStatus::Installing {
            last_line: "Downloading 42 %".into(),
        },
        EngineStatus::InstallFailed {
            message: "network unreachable".into(),
        },
    ] {
        let mut m = model(ThemeChoice::Light, Lang::En);
        m.state.engine = engine.clone();
        let mut h = harness(m, Theme::Light);
        h.run_steps(3);
        assert_legible(&h, Palette::LIGHT, 0, &format!("{engine:?}"));
    }
}

#[test]
fn the_light_settings_and_help_windows_are_legible() {
    let mut settings = model(ThemeChoice::Light, Lang::En);
    settings.settings_open = true;
    settings.state.engine = EngineStatus::ModelMissing;
    settings.settings.lit_path = Some(PathBuf::from("/opt/lit"));
    let mut h = harness(settings, Theme::Light);
    h.run();
    // An invalid entry shows its warning in the colour of errors.
    h.get_by_label("OCR language").focus();
    h.get_by_label("OCR language").type_text("FRA");
    h.run();
    assert!(h.query_by_label("Invalid value").is_some());
    assert_legible(&h, Palette::LIGHT, 0, "settings window");

    let mut help = model(ThemeChoice::Light, Lang::En);
    help.help_open = true;
    let mut h = harness(help, Theme::Light);
    h.run();
    // "How it works" is open at first. Each other section is read on its own: what does not fit
    // in the window is scrolled out of sight, and so is not painted.
    assert!(h.query_by_label_contains("no document is sent").is_some());
    assert_legible(&h, Palette::LIGHT, 0, "help, how it works");
    h.get_by_label("How it works").click();
    h.run();
    for (section, sample) in [
        ("Settings explained", "Parallel conversions"),
        ("Troubleshooting", "cargo install liteparse"),
    ] {
        h.get_by_label(section).click();
        h.run();
        assert!(h.query_by_label_contains(sample).is_some(), "{section}");
        assert_legible(&h, Palette::LIGHT, 0, section);
        h.get_by_label(section).click();
        h.run();
    }
}

#[test]
fn the_light_tour_callout_is_legible() {
    let mut m = model(ThemeChoice::Light, Lang::En);
    // On the second step: the Back button of the first one is disabled, and disabled controls
    // are exempt from the contrast rules.
    let mut tour = Tour::default();
    tour.handle(TourEvent::Next);
    m.tour = Some((tour, Instant::now()));
    let mut h = harness(m, Theme::Light);
    h.run();
    // The dimmed layer is drawn after the screen and before the callout, which is what is read.
    let dim = Color32::from_black_alpha(153);
    let all = shapes(&h);
    let first_dim = all
        .iter()
        .position(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == dim))
        .expect("the tour dims the screen");
    let texts_before_dim = all[..first_dim]
        .iter()
        .filter(|shape| matches!(shape, Shape::Text(_)))
        .count();
    assert_legible(&h, Palette::LIGHT, texts_before_dim, "tour callout");
}

#[test]
fn the_dark_drop_zone_is_legible() {
    let mut h = harness(model(ThemeChoice::Dark, Lang::En), Theme::Dark);
    h.run();
    let zone = h.state().0.highlights.drop_zone.expect("the zone is drawn");
    let in_zone: Vec<_> = text_runs(&h)
        .into_iter()
        .filter(|run| zone.intersects(run.rect))
        .collect();
    assert!(in_zone.len() >= 2, "{in_zone:?}");
    for run in in_zone {
        let ratio = contrast_ratio(run.color, Palette::DARK.drop_fill);
        assert!(ratio >= TEXT_RATIO, "{:?} is {ratio:.2}:1", run.text);
    }
}

#[test]
fn the_appearance_control_is_in_the_settings_in_english_and_french() {
    let mut english = model(ThemeChoice::Light, Lang::En);
    english.settings_open = true;
    let mut h = harness(english, Theme::Light);
    h.run();
    assert_eq!(
        h.get_by_label("Appearance").value().as_deref(),
        Some("Light")
    );
    assert!(
        h.query_by_label_contains("System follows the operating system")
            .is_some()
    );

    let mut french = model(ThemeChoice::Dark, Lang::Fr);
    french.settings_open = true;
    let mut h = harness(french, Theme::Dark);
    h.run();
    assert_eq!(
        h.get_by_label("Apparence").value().as_deref(),
        Some("Sombre")
    );
    assert!(h.query_by_label("Appearance").is_none());
}

#[test]
fn choosing_another_theme_stores_it_and_reports_the_change() {
    for (label, expected) in [("Dark", ThemeChoice::Dark), ("System", ThemeChoice::System)] {
        let mut m = model(ThemeChoice::Light, Lang::En);
        m.settings_open = true;
        let mut h = harness(m, Theme::Light);
        h.run();
        h.get_by_label("Appearance").click();
        h.run();
        h.get_by_label(label).click();
        h.run_steps(8);
        assert_eq!(h.state().0.settings.theme, expected);
        assert!(h.state().1.contains(&UiAction::SettingsChanged), "{label}");
    }
}

#[test]
fn the_settings_window_shows_its_close_button_without_scrolling() {
    // The Appearance row made the window taller than egui's default height: its Close button
    // slid out of sight under the scroll area.
    for (lang, close) in [(Lang::En, "Close"), (Lang::Fr, "Fermer")] {
        let mut m = model(ThemeChoice::Light, lang);
        m.settings_open = true;
        let mut h = harness(m, Theme::Light);
        h.run();
        assert!(is_visible(&h, close), "{lang:?}");
    }
}

#[test]
fn keeping_the_same_theme_reports_nothing() {
    let mut m = model(ThemeChoice::Light, Lang::En);
    m.settings_open = true;
    let mut h = harness(m, Theme::Light);
    h.run();
    h.get_by_label("Appearance").click();
    h.run();
    h.get_by_label("Light").click();
    h.run_steps(4);
    assert_eq!(h.state().0.settings.theme, ThemeChoice::Light);
    assert!(!h.state().1.contains(&UiAction::SettingsChanged));
}
