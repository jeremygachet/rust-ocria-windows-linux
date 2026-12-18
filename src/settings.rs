//! Persisted, validated user settings.
//!
//! Settings live in a TOML file in the OS config directory. Loading never
//! fails: a missing, unreadable or corrupt file yields defaults, an invalid
//! field falls back to its own default without discarding the other fields,
//! and out-of-range values are clamped. The PDF password is kept in memory only.

use std::io::ErrorKind;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use directories::{BaseDirs, UserDirs};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::format::OutputFormat;
use crate::i18n::{Lang, detect_lang};
use crate::theme::ThemeChoice;

const APP_DIR_NAME: &str = "ocria-nano-desktop";
const SETTINGS_FILE_NAME: &str = "settings.toml";
const DEFAULT_OCR_LANGUAGE: &str = "eng";

/// Allowed number of parallel conversions.
pub const PARALLELISM_RANGE: RangeInclusive<usize> = 1..=16;
/// Allowed number of PDFs waiting or running at once.
pub const MAX_FILES_RANGE: RangeInclusive<usize> = 1..=500;

/// User settings, as edited in the settings panel and saved between launches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Format written for each converted PDF.
    pub output_format: OutputFormat,
    /// Folder receiving the converted files.
    pub destination: PathBuf,
    /// Number of conversions running at the same time.
    pub parallelism: usize,
    /// Maximum number of PDFs waiting or running at once.
    pub max_files: usize,
    /// Tesseract-style OCR language code(s), for example `eng` or `fra+eng`.
    pub ocr_language: String,
    /// Pages to convert (`1-5,10`); empty means all pages.
    pub target_pages: String,
    /// Password of protected PDFs. Never written to disk.
    #[serde(skip)]
    pub password: String,
    /// Explicit LiteParse executable; `None` means look `lit` up on `PATH`.
    pub lit_path: Option<PathBuf>,
    /// User interface language.
    pub language: Lang,
    /// Colours of the window: light, dark or the system's.
    pub theme: ThemeChoice,
    /// Whether the demo tour has been shown or skipped.
    pub demo_tour_seen: bool,
    /// Whether the user was asked, once, if the app may install LiteParse (`cargo install`).
    pub liteparse_install_asked: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output_format: OutputFormat::default(),
            destination: default_destination(),
            parallelism: 2,
            max_files: 10,
            ocr_language: DEFAULT_OCR_LANGUAGE.to_owned(),
            target_pages: String::new(),
            password: String::new(),
            lit_path: None,
            language: detect_lang(),
            theme: ThemeChoice::default(),
            demo_tour_seen: false,
            liteparse_install_asked: false,
        }
    }
}

impl Settings {
    /// Clamps numeric values to their range and resets invalid text fields to their defaults.
    pub fn sanitized(self) -> Self {
        Self {
            destination: if self.destination.as_os_str().is_empty() {
                default_destination()
            } else {
                self.destination
            },
            parallelism: clamp_to(self.parallelism, &PARALLELISM_RANGE),
            max_files: clamp_to(self.max_files, &MAX_FILES_RANGE),
            ocr_language: if is_valid_ocr_language(&self.ocr_language) {
                self.ocr_language
            } else {
                DEFAULT_OCR_LANGUAGE.to_owned()
            },
            target_pages: if is_valid_target_pages(&self.target_pages) {
                self.target_pages
            } else {
                String::new()
            },
            lit_path: self.lit_path.filter(|p| !p.as_os_str().is_empty()),
            ..self
        }
    }

    /// Loads settings from `path`. Never fails: problems are logged and defaults are used.
    ///
    /// Each field is read on its own, so one invalid value (wrong type, unknown
    /// language, ...) falls back to that field's default and keeps the others.
    pub fn load_from(path: &Path) -> Settings {
        read_table(path)
            .map(|table| Settings::from_table(&table))
            .unwrap_or_default()
    }

    /// Builds sanitized settings from a parsed table, field by field.
    fn from_table(table: &toml::Table) -> Settings {
        let defaults = Settings::default();
        Settings {
            output_format: field(table, "output_format").unwrap_or(defaults.output_format),
            destination: field(table, "destination").unwrap_or(defaults.destination),
            parallelism: count_field(table, "parallelism", defaults.parallelism),
            max_files: count_field(table, "max_files", defaults.max_files),
            ocr_language: field(table, "ocr_language").unwrap_or(defaults.ocr_language),
            target_pages: field(table, "target_pages").unwrap_or(defaults.target_pages),
            // Never read from disk, even if a hand-edited file contains one.
            password: String::new(),
            lit_path: field(table, "lit_path"),
            language: field(table, "language").unwrap_or(defaults.language),
            theme: field(table, "theme").unwrap_or(defaults.theme),
            demo_tour_seen: field(table, "demo_tour_seen").unwrap_or(defaults.demo_tour_seen),
            liteparse_install_asked: field(table, "liteparse_install_asked")
                .unwrap_or(defaults.liteparse_install_asked),
        }
        .sanitized()
    }

    /// Writes the settings (without the password) to `path`, creating parent directories.
    ///
    /// The text goes to `<path>.tmp` first and is then renamed over `path`, so a crash or a
    /// power loss in the middle of a save never leaves a truncated settings file behind.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let mut temp_name = path.as_os_str().to_owned();
        temp_name.push(".tmp");
        let temp = PathBuf::from(temp_name);
        std::fs::write(&temp, text)
            .and_then(|()| std::fs::rename(&temp, path))
            .inspect_err(|_| {
                // Best effort: the original error is the one worth reporting.
                let _ = std::fs::remove_file(&temp);
            })
    }

    /// Location of the settings file in the OS config directory, if one can be determined.
    pub fn default_path() -> Option<PathBuf> {
        // `BaseDirs`, not `ProjectDirs`: on Windows the latter appends a `config`
        // folder, while the spec puts the file at `%APPDATA%\ocria-nano-desktop\settings.toml`.
        BaseDirs::new().map(|dirs| {
            dirs.config_dir()
                .join(APP_DIR_NAME)
                .join(SETTINGS_FILE_NAME)
        })
    }
}

/// Whether `s` is a valid OCR language: lowercase letters, `_` and `+`, not empty.
pub fn is_valid_ocr_language(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'+')
}

/// Whether `s` is empty (all pages) or a page list such as `1-5,10,15-20`.
pub fn is_valid_target_pages(s: &str) -> bool {
    s.is_empty() || s.split(',').all(is_page_or_range)
}

/// `5` or `5-9`.
fn is_page_or_range(s: &str) -> bool {
    match s.split_once('-') {
        Some((from, to)) => is_number(from) && is_number(to),
        None => is_number(s),
    }
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn clamp_to(value: usize, range: &RangeInclusive<usize>) -> usize {
    value.clamp(*range.start(), *range.end())
}

/// Reads and parses the settings file; `None` (after logging) when it is missing, unreadable or corrupt.
fn read_table(path: &Path) -> Option<toml::Table> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            log::debug!("no settings file at {}: using defaults", path.display());
            return None;
        }
        Err(e) => {
            log::warn!(
                "cannot read settings {}: {e}; using defaults",
                path.display()
            );
            return None;
        }
    };
    match text.parse::<toml::Table>() {
        Ok(table) => Some(table),
        Err(e) => {
            log::warn!(
                "invalid settings file {}: {e}; using defaults",
                path.display()
            );
            None
        }
    }
}

/// Reads a count from the table: a negative value becomes 0, a wrong type falls back to
/// `default`. Keeping the value inside its range is left to `sanitized`.
fn count_field(table: &toml::Table, key: &str, default: usize) -> usize {
    field::<i64>(table, key).map_or(default, |n| usize::try_from(n).unwrap_or(0))
}

/// Reads one field of the settings table, logging and skipping an invalid value.
fn field<T: DeserializeOwned>(table: &toml::Table, key: &str) -> Option<T> {
    match table.get(key)?.clone().try_into() {
        Ok(value) => Some(value),
        Err(e) => {
            log::warn!("invalid setting `{key}`: {e}; using its default");
            None
        }
    }
}

/// The Documents folder, else the home folder, else the working directory.
fn default_destination() -> PathBuf {
    UserDirs::new()
        .map(|dirs| {
            dirs.document_dir()
                .unwrap_or_else(|| dirs.home_dir())
                .to_path_buf()
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert_eq!(
            (s.output_format, s.parallelism, s.max_files),
            (OutputFormat::Markdown, 2, 10)
        );
        assert_eq!(
            (
                s.ocr_language.as_str(),
                s.target_pages.as_str(),
                s.password.as_str()
            ),
            ("eng", "", "")
        );
        assert_eq!((s.lit_path, s.demo_tour_seen), (None, false));
    }

    #[test]
    fn the_user_is_not_asked_about_installing_liteparse_until_it_happens() {
        assert!(!Settings::default().liteparse_install_asked);
    }

    #[test]
    fn the_install_question_is_remembered_in_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let asked = Settings {
            liteparse_install_asked: true,
            ..Settings::default()
        };

        asked.save_to(&path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("liteparse_install_asked = true"), "{text}");
        assert!(Settings::load_from(&path).liteparse_install_asked);
    }

    #[test]
    fn a_file_from_before_the_install_question_means_it_was_not_asked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "demo_tour_seen = true\nmax_files = 3\n").unwrap();

        let loaded = Settings::load_from(&path);

        assert!(!loaded.liteparse_install_asked);
        assert!(loaded.demo_tour_seen);
        assert_eq!(loaded.max_files, 3);
    }

    #[test]
    fn a_wrong_type_for_the_install_question_keeps_the_other_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "liteparse_install_asked = \"yes\"\ndemo_tour_seen = true\nmax_files = 3\n",
        )
        .unwrap();

        let loaded = Settings::load_from(&path);

        assert!(!loaded.liteparse_install_asked);
        assert!(loaded.demo_tour_seen);
        assert_eq!(loaded.max_files, 3);
    }

    #[test]
    fn sanitized_clamps_and_repairs() {
        let s = Settings {
            parallelism: 0,
            max_files: 99_999,
            ocr_language: "EN G".into(),
            target_pages: "1-".into(),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(
            (
                s.parallelism,
                s.max_files,
                s.ocr_language.as_str(),
                s.target_pages.as_str()
            ),
            (1, 500, "eng", "")
        );
    }

    #[test]
    fn sanitized_keeps_valid_values() {
        let valid = Settings {
            parallelism: 16,
            max_files: 1,
            ocr_language: "fra+eng".into(),
            target_pages: "1-5,10".into(),
            password: "pw".into(),
            ..Settings::default()
        };
        assert_eq!(valid.clone().sanitized(), valid);
    }

    #[test]
    fn sanitized_drops_empty_lit_path() {
        let s = Settings {
            lit_path: Some(PathBuf::new()),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.lit_path, None);
    }

    #[test]
    fn sanitized_replaces_empty_destination() {
        let s = Settings {
            destination: PathBuf::new(),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.destination, default_destination());
    }

    #[test]
    fn default_destination_is_never_empty() {
        assert!(!default_destination().as_os_str().is_empty());
        assert!(!Settings::default().destination.as_os_str().is_empty());
    }

    #[test]
    fn target_pages_validation() {
        for ok in ["", "1", "1-5", "1-5,10,15-20"] {
            assert!(is_valid_target_pages(ok), "{ok}");
        }
        for bad in ["1-", "-3", "a", "1,,2", "1 - 2", ",", "1-2-3", "１"] {
            assert!(!is_valid_target_pages(bad), "{bad}");
        }
    }

    #[test]
    fn ocr_language_validation() {
        for ok in ["eng", "fra+eng", "chi_sim"] {
            assert!(is_valid_ocr_language(ok));
        }
        for bad in ["", "ENG", "en g", "fr;rm"] {
            assert!(!is_valid_ocr_language(bad));
        }
    }

    #[test]
    fn round_trip_without_password() {
        let dir = tempfile::tempdir().unwrap();
        // The parent directory does not exist yet: `save_to` must create it.
        let path = dir.path().join("nested").join("settings.toml");
        let original = Settings {
            output_format: OutputFormat::Json,
            destination: PathBuf::from("/some/dir"),
            parallelism: 4,
            max_files: 20,
            ocr_language: "fra+eng".into(),
            target_pages: "1-5,10".into(),
            password: "secret".into(),
            lit_path: Some(PathBuf::from("/opt/lit")),
            language: Lang::Fr,
            theme: ThemeChoice::Dark,
            demo_tour_seen: true,
            liteparse_install_asked: true,
        };
        original.save_to(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("secret"), "password leaked into: {text}");
        let loaded = Settings::load_from(&path);
        assert_eq!(
            loaded,
            Settings {
                password: String::new(),
                ..original
            }
        );
    }

    #[test]
    fn a_failed_save_keeps_the_previous_file() {
        // The settings are written to `settings.toml.tmp`, then renamed over `settings.toml`:
        // when that write cannot happen (a folder squats the temporary name), the file that
        // was there before must be left untouched, not truncated.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let before = Settings {
            parallelism: 3,
            ..Settings::default()
        };
        before.save_to(&path).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        std::fs::create_dir(dir.path().join("settings.toml.tmp")).unwrap();

        let result = Settings::default().save_to(&path);

        assert!(result.is_err(), "the temporary file cannot be written");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), saved);
    }

    #[test]
    fn saving_replaces_the_file_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        Settings::default().save_to(&path).unwrap();
        let updated = Settings {
            parallelism: 4,
            ..Settings::default()
        };

        updated.save_to(&path).unwrap();

        assert_eq!(Settings::load_from(&path), updated);
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("settings.toml")]);
    }

    #[test]
    fn default_settings_round_trip() {
        // `lit_path: None` has no TOML representation and must simply be omitted.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        Settings::default().save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = Settings::load_from(&dir.path().join("absent.toml"));
        assert_eq!(loaded, Settings::default());
    }

    #[test]
    fn garbage_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, [0xff, 0xfe, b'=', 0x00, b'[', b'[', 0x80]).unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
    }

    #[test]
    fn invalid_toml_text_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "parallelism = [[[ not toml").unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
    }

    #[test]
    fn unknown_language_and_out_of_range_values_are_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "parallelism = 0\nmax_files = 99999\nlanguage = \"de\"\n",
        )
        .unwrap();
        let loaded = Settings::load_from(&path);
        // An invalid `language` must not discard the other fields.
        assert_eq!(loaded.parallelism, 1);
        assert_eq!(loaded.max_files, 500);
        assert_eq!(loaded.language, Settings::default().language);
    }

    #[test]
    fn empty_destination_in_file_gives_default_destination() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "destination = \"\"\nmax_files = 3\n").unwrap();
        let loaded = Settings::load_from(&path);
        assert_eq!(loaded.destination, Settings::default().destination);
        assert_eq!(loaded.max_files, 3);
    }

    #[test]
    fn negative_numbers_are_clamped_to_the_range_minimum() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "parallelism = -1\nmax_files = -5\n").unwrap();
        let loaded = Settings::load_from(&path);
        assert_eq!((loaded.parallelism, loaded.max_files), (1, 1));
    }

    #[test]
    fn wrong_types_and_invalid_text_fall_back_field_by_field() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "parallelism = \"many\"\nmax_files = 7\nocr_language = \"EN G\"\n\
             target_pages = \"1-\"\noutput_format = \"json\"\n",
        )
        .unwrap();
        let loaded = Settings::load_from(&path);
        assert_eq!(loaded.parallelism, 2);
        assert_eq!(loaded.max_files, 7);
        assert_eq!(loaded.ocr_language, "eng");
        assert_eq!(loaded.target_pages, "");
        assert_eq!(loaded.output_format, OutputFormat::Json);
    }

    #[test]
    fn the_theme_defaults_to_light() {
        assert_eq!(Settings::default().theme, ThemeChoice::Light);
    }

    #[test]
    fn every_theme_is_saved_and_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        for theme in ThemeChoice::ALL {
            let settings = Settings {
                theme,
                ..Settings::default()
            };
            settings.save_to(&path).unwrap();
            assert_eq!(Settings::load_from(&path).theme, theme);
        }
        std::fs::write(&path, "theme = \"system\"\n").unwrap();
        assert_eq!(Settings::load_from(&path).theme, ThemeChoice::System);
    }

    #[test]
    fn an_unknown_or_mistyped_theme_falls_back_to_the_default_and_keeps_the_other_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        for bad in ["\"solarized\"", "3", "\"Light\"", "[\"dark\"]"] {
            std::fs::write(
                &path,
                format!("theme = {bad}\nmax_files = 3\nlanguage = \"fr\"\n"),
            )
            .unwrap();
            let loaded = Settings::load_from(&path);
            assert_eq!(loaded.theme, ThemeChoice::default(), "{bad}");
            assert_eq!(loaded.max_files, 3, "{bad}");
            assert_eq!(loaded.language, Lang::Fr, "{bad}");
        }
    }

    #[test]
    fn password_in_file_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "password = \"hunter2\"\nmax_files = 3\n").unwrap();
        let loaded = Settings::load_from(&path);
        assert_eq!(loaded.password, "");
        assert_eq!(loaded.max_files, 3);
    }

    #[test]
    fn default_path_ends_with_settings_toml() {
        let Some(path) = Settings::default_path() else {
            assert!(
                std::env::home_dir().is_none(),
                "a home folder exists, so the settings path must be known"
            );
            return;
        };
        assert_eq!(
            path.file_name(),
            Some(std::ffi::OsStr::new("settings.toml"))
        );
        // The app folder sits directly in the base config directory, as the
        // spec says (`%APPDATA%\ocria-nano-desktop\settings.toml` on Windows).
        assert_eq!(
            path.parent().and_then(Path::file_name),
            Some(std::ffi::OsStr::new("ocria-nano-desktop")),
            "{path:?}"
        );
    }
}
