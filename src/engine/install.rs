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
///
/// It runs from the `home` folder of the user: `cargo` and the `rustup` proxy read
/// `.cargo/config.toml` and `rust-toolchain.toml` from the working directory upwards, so an app
/// started from inside another Rust project would otherwise install with that project's toolchain
/// or configuration. The folder must also be one that no other user can write into, whose parents
/// are root's: a file planted in a shared folder such as `/tmp` would be read the same way (a
/// `build.rustc-wrapper` or a replaced registry runs or installs what its author chose), while the
/// `~/.cargo/config.toml` of the user applies anyway. The temp folder is only the last resort,
/// when no home folder is known or it is not a folder.
///
/// Colour is off, because the progress line and the error tail are shown as plain text.
pub fn install_command(cargo: &Path, home: Option<&Path>) -> Command {
    let working_dir = home
        .filter(|dir| dir.is_dir())
        .map_or_else(std::env::temp_dir, Path::to_path_buf);
    let mut command = Command::new(cargo);
    command
        .args(install_args())
        .current_dir(working_dir)
        .env("CARGO_TERM_COLOR", "never");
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
    let outcome = run_cancellable(
        install_command(&cargo, places.home.as_deref()),
        cancel,
        on_line,
    )
    .map_err(|e| InstallError::Failed {
        message: format!("could not start cargo: {}: {e}", cargo.display()),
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
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn the_install_command_is_fixed() {
        let command = install_command(Path::new("/home/me/.cargo/bin/cargo"), None);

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
    fn cargo_runs_from_the_home_folder_that_no_other_user_can_write_into() {
        // `cargo` and the `rustup` proxy read `.cargo/config.toml` and `rust-toolchain.toml` from
        // the working directory upwards: the folder the app was started from must not matter, and
        // neither may a file that another user planted in a shared folder such as `/tmp`.
        let home = tempfile::tempdir().expect("tempdir");

        let command = install_command(Path::new("cargo"), Some(home.path()));

        assert_eq!(command.get_current_dir(), Some(home.path()));
    }

    #[test]
    fn without_a_usable_home_folder_cargo_runs_from_the_temp_folder() {
        let root = tempfile::tempdir().expect("tempdir");
        let missing = root.path().join("nope");

        for home in [None, Some(missing.as_path())] {
            let command = install_command(Path::new("cargo"), home);

            assert_eq!(
                command.get_current_dir(),
                Some(std::env::temp_dir().as_path()),
                "{home:?}"
            );
        }
    }

    #[test]
    fn cargo_prints_no_colour_codes_into_the_progress_line_and_the_error_tail() {
        let command = install_command(Path::new("cargo"), None);

        let colour = command
            .get_envs()
            .find(|(name, _)| *name == "CARGO_TERM_COLOR");
        assert_eq!(
            colour,
            Some((OsStr::new("CARGO_TERM_COLOR"), Some(OsStr::new("never"))))
        );
    }

    #[test]
    fn the_command_line_shown_to_the_user_is_the_one_that_runs() {
        assert_eq!(
            install_command_line(),
            "cargo install liteparse --version =2.26.0 --locked"
        );
    }
}
