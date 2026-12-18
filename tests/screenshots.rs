//! Opt-in generator of the screenshots of the main window under `docs/images`.
//!
//! It draws the real window with `egui_kittest` and renders it with wgpu, so it needs a GPU or a
//! software Vulkan driver (lavapipe: `apt-get install mesa-vulkan-drivers`). It is ignored by a
//! plain `cargo test` and compiled only with the `screenshots` feature:
//!
//! ```text
//! cargo test --features screenshots --test screenshots -- --ignored
//! ```
//!
//! `OCRIA_SCREENSHOT_DIR` writes the images to another folder than `docs/images`.

#![cfg(feature = "screenshots")]

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use egui::{Theme, UiBuilder};
use egui_kittest::Harness;
use ocria_nano_desktop::app_state::{EngineStatus, JobRow, JobState};
use ocria_nano_desktop::engine::ConversionError;
use ocria_nano_desktop::i18n::Lang;
use ocria_nano_desktop::queue::{JobError, JobId};
use ocria_nano_desktop::settings::Settings;
use ocria_nano_desktop::theme::{self, ThemeChoice};
use ocria_nano_desktop::ui::{UiAction, UiModel, show};

/// Size of the window in points, as in the app's smallest comfortable layout.
const WINDOW: egui::Vec2 = egui::vec2(560.0, 400.0);
/// Twice the pixels, so that the text stays sharp when the page scales the image.
const PIXELS_PER_POINT: f32 = 2.0;

/// One image: the language and theme it shows, and its file name.
struct Shot {
    lang: Lang,
    theme: ThemeChoice,
    file: &'static str,
}

const SHOTS: [Shot; 4] = [
    Shot {
        lang: Lang::En,
        theme: ThemeChoice::Light,
        file: "main-window.png",
    },
    Shot {
        lang: Lang::Fr,
        theme: ThemeChoice::Light,
        file: "main-window.fr.png",
    },
    Shot {
        lang: Lang::En,
        theme: ThemeChoice::Dark,
        file: "main-window.dark.png",
    },
    Shot {
        lang: Lang::Fr,
        theme: ThemeChoice::Dark,
        file: "main-window.dark.fr.png",
    },
];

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

/// The window of the documentation: a ready engine and a list with every kind of row.
fn model(shot: &Shot) -> UiModel {
    let mut model = UiModel::new(Settings {
        language: shot.lang,
        theme: shot.theme,
        destination: PathBuf::from("/home/me/Documents"),
        demo_tour_seen: true,
        ..Settings::default()
    });
    model.state.engine = EngineStatus::Ready {
        version: "2.26.0".into(),
    };
    model.state.jobs = vec![
        row(1, "Quarterly report.pdf", done("/out/Quarterly report.md")),
        row(2, "Invoice 2026-114.pdf", done("/out/Invoice 2026-114.md")),
        row(
            3,
            "Damaged file.pdf",
            JobState::Failed {
                error: JobError::Conversion(ConversionError::Failed {
                    code: Some(1),
                    stderr_tail: "The PDF is damaged".into(),
                }),
            },
        ),
        row(
            4,
            "Scanned contract.pdf",
            JobState::Converting {
                output: PathBuf::from("/out/Scanned contract.md"),
            },
        ),
        row(5, "Meeting notes.pdf", JobState::Waiting),
    ];
    model
}

/// Draws and renders the window of `shot`.
fn render(shot: &Shot) -> (u32, u32, Vec<u8>) {
    let theme = match shot.theme {
        ThemeChoice::Light => Theme::Light,
        ThemeChoice::Dark | ThemeChoice::System => Theme::Dark,
    };
    let choice = shot.theme;
    let mut harness = Harness::builder()
        .with_size(WINDOW)
        .with_pixels_per_point(PIXELS_PER_POINT)
        .with_theme(theme)
        .with_context_setup(move |ctx| theme::apply(ctx, choice))
        .wgpu()
        .build_ui_state(
            |ui, model: &mut UiModel| {
                // The harness leaves a margin around what it draws; the app has the whole window.
                let mut window = ui.new_child(UiBuilder::new().max_rect(ui.ctx().content_rect()));
                let _: Vec<UiAction> = show(&mut window, model);
            },
            model(shot),
        );
    // The spinner of the running row keeps repainting, so the harness never settles.
    harness.run_steps(4);
    let image = harness
        .render()
        .expect("render the window (is a Vulkan driver such as lavapipe installed?)");
    (image.width(), image.height(), image.into_raw())
}

/// Writes an opaque RGBA image as an RGB PNG.
fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    let (pixels, _) = rgba.as_chunks::<4>();
    let rgb: Vec<u8> = pixels
        .iter()
        .flat_map(|&[red, green, blue, _]| [red, green, blue])
        .collect();
    let file = BufWriter::new(File::create(path).expect("create the image file"));
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&rgb))
        .expect("write the PNG");
}

/// Where the images go: `OCRIA_SCREENSHOT_DIR`, else `docs/images` of the repository.
fn output_dir() -> PathBuf {
    std::env::var_os("OCRIA_SCREENSHOT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/images"))
}

#[test]
#[ignore = "needs a GPU or lavapipe and rewrites docs/images; see the module documentation"]
fn regenerate_the_main_window_screenshots() {
    let dir = output_dir();
    fs::create_dir_all(&dir).expect("create the output folder");
    for shot in &SHOTS {
        let (width, height, rgba) = render(shot);
        write_png(&dir.join(shot.file), width, height, &rgba);
    }
}
