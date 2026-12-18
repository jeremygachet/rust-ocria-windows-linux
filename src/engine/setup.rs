//! Engine setup: find the `lit` executable, tell LiteParse from LLVM's unrelated
//! `lit` test runner, and check or install the OCRia-nano model.

use std::path::{Path, PathBuf};

use super::CancelToken;
use super::process::{ProcessOutcome, lit_command, run_cancellable};
use super::search::SearchPlaces;

/// Texts that `lit --help` prints when `lit` is LiteParse (and not LLVM's test runner): the first
/// comes from the Rust build (`cargo install`), the second from the npm package.
const LITEPARSE_HELP_MARKERS: [&str; 2] = [
    "OSS document parsing tool",
    "Fast, lightweight PDF and document parsing",
];

/// Name of the model package, as known to `lit models`.
const MODEL_NAME: &str = "ocria-nano";

/// Prefix of the `lit models list` line that describes an installed OCRia-nano.
const MODEL_LINE_PREFIX: &str = "ocria-nano@";

/// Suffix marker of a `lit models list` line whose model is broken.
const INCOMPLETE_MARKER: &str = "(incomplete";

/// What the `lit` executable turned out to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LitStatus {
    /// No program to run: not configured, not on the `PATH`, or it cannot be started.
    NotFound,
    /// A program named `lit` that is not LiteParse (e.g. LLVM's test runner).
    NotLiteParse(PathBuf),
    /// LiteParse, ready to use.
    Found {
        /// The executable to run.
        program: PathBuf,
        /// Version reported by `lit --version`, e.g. `2.26.0`; empty if it could not be read.
        version: String,
    },
}

/// Whether the OCRia-nano model can be used for conversions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelStatus {
    /// Installed and complete.
    Installed {
        /// Model version, e.g. `1.5.2`.
        version: String,
    },
    /// Installed but broken: it must be pulled again.
    Incomplete,
    /// Not installed (or `lit models list` could not tell).
    Missing,
}

/// Why `lit models pull ocria-nano` did not install the model.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct PullError {
    /// The last stderr lines of `lit`, or a description of the failure.
    pub message: String,
}

/// The programs that may be LiteParse, best first: the `configured` file, every `lit` on the
/// `PATH` (in its order: the first one may be LLVM's), then the `lit` in the folders where
/// `cargo install` puts executables.
///
/// Each program is listed once. A program that is not there is not a candidate.
pub fn lit_candidates(configured: Option<&Path>, places: &SearchPlaces) -> Vec<PathBuf> {
    let found = configured
        .filter(|path| path.is_file())
        .map(Path::to_path_buf)
        .into_iter()
        .chain(places.find_all_on_path("lit"))
        .chain(places.in_cargo_bins("lit"));
    let mut candidates = Vec::new();
    for program in found {
        if !candidates.contains(&program) {
            candidates.push(program);
        }
    }
    candidates
}

/// Checks that `program` is LiteParse: its `--help` carries one of the
/// LiteParse markers. Then reads its version from `--version` (`lit 2.26.0` or `2.26.0`).
pub fn probe_lit(program: &Path) -> LitStatus {
    let Ok(help) = run_quick(program, &["--help"]) else {
        return LitStatus::NotFound;
    };
    if !LITEPARSE_HELP_MARKERS
        .iter()
        .any(|marker| help.stdout.contains(marker))
    {
        return LitStatus::NotLiteParse(program.to_path_buf());
    }
    let version = run_quick(program, &["--version"])
        .ok()
        .filter(|outcome| outcome.success)
        .map(|outcome| parse_version(&outcome.stdout))
        .unwrap_or_default();
    LitStatus::Found {
        program: program.to_path_buf(),
        version,
    }
}

/// Reads the model state out of the stdout of `lit models list`.
///
/// The model is ready if a line starts with `ocria-nano@` and is not marked
/// `(incomplete`; it is incomplete if only broken lines exist.
pub fn parse_models_list(stdout: &str) -> ModelStatus {
    let mut incomplete = false;
    for line in stdout.lines().map(str::trim_start) {
        let Some(after_prefix) = line.strip_prefix(MODEL_LINE_PREFIX) else {
            continue;
        };
        if line.contains(INCOMPLETE_MARKER) {
            incomplete = true;
            continue;
        }
        let version = after_prefix.split_whitespace().next().unwrap_or_default();
        return ModelStatus::Installed {
            version: version.to_owned(),
        };
    }
    if incomplete {
        ModelStatus::Incomplete
    } else {
        ModelStatus::Missing
    }
}

/// Asks `lit models list` whether the OCRia-nano model is usable.
///
/// Any failure (`lit` cannot run, exits with an error) counts as [`ModelStatus::Missing`].
pub fn model_status(program: &Path) -> ModelStatus {
    match run_quick(program, &["models", "list"]) {
        Ok(outcome) if outcome.success => parse_models_list(&outcome.stdout),
        _ => ModelStatus::Missing,
    }
}

/// Downloads the model with `lit models pull ocria-nano`.
///
/// Each stderr line (the download progress) is passed to `on_line`.
///
/// # Errors
///
/// [`PullError`] carries the stderr tail when `lit` fails, or `cancelled` when
/// `cancel` fires (the process tree is killed).
pub fn pull_model(
    program: &Path,
    cancel: &CancelToken,
    on_line: impl FnMut(&str),
) -> Result<(), PullError> {
    let outcome = lit_command(program)
        .and_then(|mut command| {
            command.args(["models", "pull", MODEL_NAME]);
            run_cancellable(command, cancel, on_line)
        })
        .map_err(|e| PullError {
            message: format!("could not start lit: {}: {e}", program.display()),
        })?;
    if outcome.cancelled {
        return Err(PullError {
            message: "cancelled".to_owned(),
        });
    }
    if outcome.success {
        return Ok(());
    }
    Err(PullError {
        message: outcome.failure_message("lit"),
    })
}

/// Finds `lit`, checks that it is LiteParse and asks it which models are installed.
///
/// Blocking (it runs `lit` up to twice per candidate): call it from a worker thread.
pub fn detect_engine(configured: Option<&Path>) -> (LitStatus, ModelStatus) {
    detect_engine_in(configured, &SearchPlaces::from_env())
}

/// [`detect_engine`] over the given `places` instead of those of the process.
///
/// The first of the [`lit_candidates`] that is LiteParse wins. When none is but some `lit` ran,
/// the result is [`LitStatus::NotLiteParse`] with the first of them; otherwise
/// [`LitStatus::NotFound`].
pub fn detect_engine_in(
    configured: Option<&Path>,
    places: &SearchPlaces,
) -> (LitStatus, ModelStatus) {
    let mut other_lit = None;
    for program in lit_candidates(configured, places) {
        match probe_lit(&program) {
            found @ LitStatus::Found { .. } => {
                let model = model_status(&program);
                return (found, model);
            }
            LitStatus::NotLiteParse(path) => {
                other_lit.get_or_insert(path);
            }
            // It cannot be started: as good as absent.
            LitStatus::NotFound => {}
        }
    }
    let lit = other_lit.map_or(LitStatus::NotFound, LitStatus::NotLiteParse);
    (lit, ModelStatus::Missing)
}

/// Runs a short, non-cancellable `lit` query to completion.
fn run_quick(program: &Path, args: &[&str]) -> std::io::Result<ProcessOutcome> {
    let mut command = lit_command(program)?;
    command.args(args);
    run_cancellable(command, &CancelToken::new(), |_| {})
}

/// The version out of a `lit --version` line such as `lit 2.26.0`.
fn parse_version(stdout: &str) -> String {
    let line = stdout.lines().next().unwrap_or_default().trim();
    line.strip_prefix("lit")
        .map_or(line, str::trim_start)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn complete_model_is_installed_with_its_version() {
        assert_eq!(
            parse_models_list("ocria-nano@1.5.2  55.0 MB  /m"),
            ModelStatus::Installed {
                version: "1.5.2".into()
            }
        );
    }

    #[test]
    fn incomplete_model_is_reported_as_incomplete() {
        assert_eq!(
            parse_models_list("ocria-nano@1.5.2  55.0 MB  /m  (incomplete: pull again)"),
            ModelStatus::Incomplete
        );
    }

    #[test]
    fn no_model_message_means_missing() {
        assert_eq!(
            parse_models_list("No model packages installed (try `lit models pull ocria-nano`)."),
            ModelStatus::Missing
        );
    }

    #[test]
    fn empty_listing_means_missing() {
        assert_eq!(parse_models_list(""), ModelStatus::Missing);
    }

    #[test]
    fn other_models_do_not_count() {
        assert_eq!(
            parse_models_list("other-model@1.0.0  12.0 MB  /m"),
            ModelStatus::Missing
        );
    }

    #[test]
    fn noise_and_windows_line_endings_are_tolerated() {
        let listing = "Models directory: /m\r\nocria-nano@1.5.2  55.0 MB  /m\r\n";
        assert_eq!(
            parse_models_list(listing),
            ModelStatus::Installed {
                version: "1.5.2".into()
            }
        );
    }

    #[test]
    fn a_complete_install_wins_over_an_incomplete_one() {
        let listing = "ocria-nano@1.0.0  55.0 MB  /a  (incomplete: pull again)\n\
                       ocria-nano@1.5.2  55.0 MB  /b\n";
        assert_eq!(
            parse_models_list(listing),
            ModelStatus::Installed {
                version: "1.5.2".into()
            }
        );
    }

    /// A `lit` file in `dir`, created on the way.
    fn lit_file(dir: &Path) -> PathBuf {
        fs::create_dir_all(dir).expect("create the folder");
        let program = dir.join(format!("lit{}", std::env::consts::EXE_SUFFIX));
        fs::write(&program, "").expect("write the program");
        program
    }

    /// Places without a `PATH`, whose cargo folders are `<root>/cargo-home/bin` and
    /// `<root>/home/.cargo/bin`.
    fn cargo_places(root: &Path) -> SearchPlaces {
        SearchPlaces {
            path: None,
            cargo_home: Some(root.join("cargo-home")),
            home: Some(root.join("home")),
        }
    }

    #[test]
    fn a_configured_file_is_the_first_candidate() {
        let dir = tempfile::tempdir().expect("tempdir");
        let program = dir.path().join("my lit");
        fs::write(&program, "").expect("write file");
        assert_eq!(
            lit_candidates(Some(&program), &SearchPlaces::default()),
            [program]
        );
    }

    #[test]
    fn a_configured_folder_or_missing_file_is_not_a_candidate() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope").join("lit");
        for configured in [dir.path(), missing.as_path()] {
            assert_eq!(
                lit_candidates(Some(configured), &SearchPlaces::default()),
                Vec::<PathBuf>::new(),
                "{configured:?}"
            );
        }
    }

    #[test]
    fn the_cargo_folders_come_after_the_configured_file() {
        let root = tempfile::tempdir().expect("tempdir");
        let places = cargo_places(root.path());
        let configured = lit_file(&root.path().join("elsewhere"));
        let in_cargo_home = lit_file(&root.path().join("cargo-home").join("bin"));
        let in_home = lit_file(&root.path().join("home").join(".cargo").join("bin"));

        assert_eq!(
            lit_candidates(Some(&configured), &places),
            [configured, in_cargo_home, in_home]
        );
    }

    #[test]
    fn a_program_that_is_found_twice_is_listed_once() {
        let root = tempfile::tempdir().expect("tempdir");
        let places = cargo_places(root.path());
        let in_cargo_home = lit_file(&root.path().join("cargo-home").join("bin"));

        assert_eq!(
            lit_candidates(Some(&in_cargo_home), &places),
            [in_cargo_home]
        );
    }

    #[test]
    fn nothing_configured_and_nothing_installed_gives_no_candidate() {
        let root = tempfile::tempdir().expect("tempdir");
        assert_eq!(
            lit_candidates(None, &cargo_places(root.path())),
            Vec::<PathBuf>::new()
        );
    }
}
