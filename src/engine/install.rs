//! Installs LiteParse (the `lit` command) with `cargo install`, after the user said yes.
//!
//! The command is fixed: no shell is involved and no text typed by the user reaches it.

use std::path::Path;
use std::process::Command;

use super::CancelToken;
use super::process::run_cancellable;
use super::search::SearchPlaces;

/// The LiteParse version the app is tested against: the flags of `lit` that the converter passes
/// are those of this version (design spec, section 3). Raise it only together with a check of
/// those flags.
pub const LITEPARSE_VERSION: &str = "2.26.0";

/// Why LiteParse was not installed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InstallError {
    /// No `cargo` was found on this computer: Rust is not installed.
    #[error("cargo was not found")]
    CargoMissing,
    /// The cancel token fired; the whole process tree was killed.
    #[error("cancelled")]
    Cancelled,
    /// `cargo` could not run or exited with an error.
    #[error("{message}")]
    Failed {
        /// The last stderr lines of `cargo`, or a description of the failure.
        message: String,
    },
}

/// The arguments that make `cargo` install LiteParse, in order.
pub fn install_args() -> Vec<String> {
    [
        "install".to_owned(),
        "liteparse".to_owned(),
        "--version".to_owned(),
        format!("={LITEPARSE_VERSION}"),
        "--locked".to_owned(),
    ]
    .to_vec()
}

/// The command as the user reads it, e.g. `cargo install liteparse --version =2.26.0 --locked`.
pub fn install_command_line() -> String {
    format!("cargo {}", install_args().join(" "))
}

/// The command that installs LiteParse with the `cargo` at `cargo`.
pub fn install_command(cargo: &Path) -> Command {
    let mut command = Command::new(cargo);
    command.args(install_args());
    command
}

/// Installs LiteParse with the `cargo` that `places` leads to.
///
/// Each stderr line (cargo prints its progress there) is passed to `on_line`. Blocking, and
/// slow: call it from a worker thread.
///
/// # Errors
///
/// [`InstallError::CargoMissing`] without `cargo`, [`InstallError::Cancelled`] when `cancel`
/// fires (the process tree is killed), [`InstallError::Failed`] with the stderr tail otherwise.
pub fn install_liteparse(
    places: &SearchPlaces,
    cancel: &CancelToken,
    on_line: impl FnMut(&str),
) -> Result<(), InstallError> {
    let cargo = places.find_cargo().ok_or(InstallError::CargoMissing)?;
    let outcome = run_cancellable(install_command(&cargo), cancel, on_line).map_err(|e| {
        InstallError::Failed {
            message: format!("could not start cargo: {}: {e}", cargo.display()),
        }
    })?;
    if outcome.cancelled {
        return Err(InstallError::Cancelled);
    }
    if outcome.success {
        return Ok(());
    }
    Err(InstallError::Failed {
        message: outcome.failure_message("cargo"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_install_command_is_fixed() {
        let command = install_command(Path::new("/home/me/.cargo/bin/cargo"));

        assert_eq!(
            command.get_program(),
            Path::new("/home/me/.cargo/bin/cargo").as_os_str()
        );
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["install", "liteparse", "--version", "=2.26.0", "--locked"]
        );
    }

    #[test]
    fn the_arguments_pin_the_tested_version_and_the_lockfile() {
        assert_eq!(
            install_args(),
            ["install", "liteparse", "--version", "=2.26.0", "--locked"]
        );
        assert_eq!(LITEPARSE_VERSION, "2.26.0");
    }

    #[test]
    fn the_command_line_shown_to_the_user_is_the_one_that_runs() {
        assert_eq!(
            install_command_line(),
            "cargo install liteparse --version =2.26.0 --locked"
        );
    }
}
