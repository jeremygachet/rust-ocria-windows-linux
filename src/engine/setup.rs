//! Engine setup: find the `lit` executable, tell LiteParse from LLVM's unrelated
//! `lit` test runner, and check or install the OCRia-nano model.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::CancelToken;
use super::process::{ProcessOutcome, run_cancellable};

/// Text that `lit --help` prints when `lit` is LiteParse (and not LLVM's test runner).
const LITEPARSE_HELP_MARKER: &str = "OSS document parsing tool";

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

/// The `lit` executable to use: `configured` if it is a file, else the first
/// `lit` found on the `PATH`.
pub fn resolve_lit(configured: Option<&Path>) -> Option<PathBuf> {
    configured
        .filter(|path| path.is_file())
        .map(Path::to_path_buf)
        .or_else(|| which::which("lit").ok())
}

/// Checks that `program` is LiteParse: its `--help` carries the LiteParse
/// marker. Then reads its version from `--version` (`lit 2.26.0` gives `2.26.0`).
pub fn probe_lit(program: &Path) -> LitStatus {
    let Ok(help) = run_quick(program, &["--help"]) else {
        return LitStatus::NotFound;
    };
    if !help.stdout.contains(LITEPARSE_HELP_MARKER) {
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
    let command = lit_command(program, &["models", "pull", MODEL_NAME]);
    let outcome = run_cancellable(command, cancel, on_line).map_err(|e| PullError {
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
    let tail = outcome.stderr_tail.join("\n");
    let message = if tail.is_empty() {
        format!("lit exited with {:?}", outcome.code)
    } else {
        tail
    };
    Err(PullError { message })
}

/// Finds `lit`, checks that it is LiteParse and asks it which models are installed.
///
/// Blocking (it runs `lit` up to twice): call it from a worker thread.
pub fn detect_engine(configured: Option<&Path>) -> (LitStatus, ModelStatus) {
    let Some(program) = resolve_lit(configured) else {
        return (LitStatus::NotFound, ModelStatus::Missing);
    };
    match probe_lit(&program) {
        found @ LitStatus::Found { .. } => {
            let model = model_status(&program);
            (found, model)
        }
        other => (other, ModelStatus::Missing),
    }
}

fn lit_command(program: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(args);
    command
}

/// Runs a short, non-cancellable `lit` query to completion.
fn run_quick(program: &Path, args: &[&str]) -> std::io::Result<ProcessOutcome> {
    run_cancellable(lit_command(program, args), &CancelToken::new(), |_| {})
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

    #[test]
    fn configured_file_is_used_as_is() {
        let dir = tempfile::tempdir().expect("tempdir");
        let program = dir.path().join("my lit");
        fs::write(&program, "").expect("write file");
        assert_eq!(resolve_lit(Some(&program)), Some(program));
    }

    #[test]
    fn configured_folder_is_not_an_executable() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_ne!(
            resolve_lit(Some(dir.path())),
            Some(dir.path().to_path_buf())
        );
    }

    #[test]
    fn without_configuration_the_path_is_searched() {
        assert_eq!(resolve_lit(None), which::which("lit").ok());
    }
}
