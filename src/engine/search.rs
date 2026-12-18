//! Where the app looks for programs: the `PATH`, then the folders where `cargo` keeps what it
//! installs.
//!
//! A desktop launcher often starts the app without the shell's `PATH`, so `cargo` and the `lit`
//! it installs are not on it even though they are on the user's computer. Every input is
//! explicit in [`SearchPlaces`], so the lookups are tested without touching the process-wide
//! environment.

use std::env::consts::EXE_SUFFIX;
use std::ffi::OsString;
use std::path::PathBuf;

use directories::BaseDirs;

/// The places a program is looked for, in this order: the `PATH`, then the `bin` folder of
/// `CARGO_HOME`, then `~/.cargo/bin`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchPlaces {
    /// The value of the `PATH` variable.
    pub path: Option<OsString>,
    /// The value of the `CARGO_HOME` variable.
    pub cargo_home: Option<PathBuf>,
    /// The home folder of the user.
    pub home: Option<PathBuf>,
}

impl SearchPlaces {
    /// The places of this process: its `PATH`, its `CARGO_HOME` and the user's home folder.
    pub fn from_env() -> Self {
        Self {
            path: std::env::var_os("PATH"),
            cargo_home: std::env::var_os("CARGO_HOME").map(PathBuf::from),
            home: BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf()),
        }
    }

    /// The folders where `cargo install` puts executables, best first.
    pub fn cargo_bin_dirs(&self) -> Vec<PathBuf> {
        let from_cargo_home = self
            .cargo_home
            .iter()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(|dir| dir.join("bin"));
        let from_home = self.home.iter().map(|dir| dir.join(".cargo").join("bin"));
        from_cargo_home.chain(from_home).collect()
    }

    /// Every file `name` (with `.exe` on Windows) in the [`cargo_bin_dirs`], best first.
    ///
    /// [`cargo_bin_dirs`]: Self::cargo_bin_dirs
    pub fn in_cargo_bins(&self, name: &str) -> Vec<PathBuf> {
        let file_name = format!("{name}{EXE_SUFFIX}");
        self.cargo_bin_dirs()
            .into_iter()
            .map(|dir| dir.join(&file_name))
            .filter(|candidate| candidate.is_file())
            .collect()
    }

    /// Every program `name` on the `PATH`, in the order of the `PATH`.
    ///
    /// Several can exist: on Ubuntu, LLVM's `/usr/bin/lit` may come before the LiteParse `lit`
    /// that an `npm` or `pip` launcher put later on the `PATH`. On Windows the extensions of
    /// `PATHEXT` count, so the `lit.cmd` of npm is found too.
    pub fn find_all_on_path(&self, name: &str) -> Vec<PathBuf> {
        which::which_in_global(name, self.path.as_deref())
            .map(Iterator::collect)
            .unwrap_or_default()
    }

    /// The first program `name` on the `PATH`.
    pub fn find_on_path(&self, name: &str) -> Option<PathBuf> {
        self.find_all_on_path(name).into_iter().next()
    }

    /// The `cargo` to run: the one on the `PATH`, else the one in a cargo `bin` folder.
    pub fn find_cargo(&self) -> Option<PathBuf> {
        self.find_on_path("cargo")
            .or_else(|| self.in_cargo_bins("cargo").into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    /// An executable file `name` (with the platform suffix) in `dir`.
    fn program(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(format!("{name}{EXE_SUFFIX}"));
        fs::write(&path, "").expect("write the program");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        path
    }

    /// `<root>/<parts…>` as an existing folder.
    fn folder(root: &Path, parts: &[&str]) -> PathBuf {
        let path = parts
            .iter()
            .fold(root.to_path_buf(), |p, part| p.join(part));
        fs::create_dir_all(&path).expect("create the folder");
        path
    }

    /// The file `path` names, whatever its spelling: on Windows `which` appends the extension as
    /// `PATHEXT` spells it (`.EXE`), the file system does not care.
    fn same_file(path: Option<PathBuf>) -> Option<PathBuf> {
        path.map(|path| fs::canonicalize(path).expect("the program exists"))
    }

    fn path_of(dirs: &[&Path]) -> Option<OsString> {
        Some(std::env::join_paths(dirs).expect("join the PATH"))
    }

    #[test]
    fn cargo_on_the_path_comes_first() {
        let root = tempfile::tempdir().expect("tempdir");
        let on_path = folder(root.path(), &["path"]);
        let cargo_home = folder(root.path(), &["cargo-home"]);
        let found = program(&on_path, "cargo");
        program(&folder(&cargo_home, &["bin"]), "cargo");
        let places = SearchPlaces {
            path: path_of(&[&on_path]),
            cargo_home: Some(cargo_home),
            home: None,
        };

        assert_eq!(same_file(places.find_cargo()), same_file(Some(found)));
    }

    #[test]
    fn cargo_home_is_tried_when_the_path_has_no_cargo() {
        let root = tempfile::tempdir().expect("tempdir");
        let elsewhere = folder(root.path(), &["elsewhere"]);
        let cargo_home = folder(root.path(), &["cargo-home"]);
        let found = program(&folder(&cargo_home, &["bin"]), "cargo");
        let home = folder(root.path(), &["home"]);
        program(&folder(&home, &[".cargo", "bin"]), "cargo");
        let places = SearchPlaces {
            path: path_of(&[&elsewhere]),
            cargo_home: Some(cargo_home),
            home: Some(home),
        };

        assert_eq!(places.find_cargo(), Some(found));
    }

    #[test]
    fn the_dot_cargo_folder_of_the_home_is_the_last_resort() {
        let root = tempfile::tempdir().expect("tempdir");
        let home = folder(root.path(), &["home"]);
        let found = program(&folder(&home, &[".cargo", "bin"]), "cargo");
        let places = SearchPlaces {
            path: None,
            cargo_home: Some(folder(root.path(), &["empty-cargo-home"])),
            home: Some(home),
        };

        assert_eq!(places.find_cargo(), Some(found));
    }

    #[test]
    fn no_cargo_anywhere_is_none() {
        let root = tempfile::tempdir().expect("tempdir");
        let places = SearchPlaces {
            path: path_of(&[root.path()]),
            cargo_home: Some(root.path().join("cargo-home")),
            home: Some(root.path().join("home")),
        };

        assert_eq!(places.find_cargo(), None);
        assert_eq!(SearchPlaces::default().find_cargo(), None);
    }

    #[test]
    fn a_folder_named_cargo_is_not_cargo() {
        let root = tempfile::tempdir().expect("tempdir");
        let cargo_home = folder(root.path(), &["cargo-home"]);
        folder(&cargo_home, &["bin", &format!("cargo{EXE_SUFFIX}")]);
        let places = SearchPlaces {
            path: None,
            cargo_home: Some(cargo_home),
            home: None,
        };

        assert_eq!(places.find_cargo(), None);
    }

    #[test]
    fn the_cargo_folders_are_cargo_home_then_the_home_folder() {
        let places = SearchPlaces {
            path: None,
            cargo_home: Some(PathBuf::from("/data/cargo")),
            home: Some(PathBuf::from("/home/me")),
        };

        assert_eq!(
            places.cargo_bin_dirs(),
            [
                PathBuf::from("/data/cargo").join("bin"),
                PathBuf::from("/home/me").join(".cargo").join("bin"),
            ]
        );
    }

    #[test]
    fn an_empty_cargo_home_counts_as_unset() {
        let places = SearchPlaces {
            path: None,
            cargo_home: Some(PathBuf::new()),
            home: Some(PathBuf::from("/home/me")),
        };

        assert_eq!(
            places.cargo_bin_dirs(),
            [PathBuf::from("/home/me").join(".cargo").join("bin")]
        );
        assert_eq!(
            SearchPlaces::default().cargo_bin_dirs(),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn the_programs_of_the_cargo_folders_are_listed_best_first() {
        let root = tempfile::tempdir().expect("tempdir");
        let cargo_home = folder(root.path(), &["cargo-home"]);
        let home = folder(root.path(), &["home"]);
        let in_home = program(&folder(&home, &[".cargo", "bin"]), "lit");
        let places = SearchPlaces {
            path: None,
            cargo_home: Some(cargo_home.clone()),
            home: Some(home),
        };
        assert_eq!(places.in_cargo_bins("lit"), std::slice::from_ref(&in_home));

        let in_cargo_home = program(&folder(&cargo_home, &["bin"]), "lit");
        assert_eq!(places.in_cargo_bins("lit"), [in_cargo_home, in_home]);
        assert_eq!(places.in_cargo_bins("other"), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_program_on_the_path_is_found_by_name_only_there() {
        let root = tempfile::tempdir().expect("tempdir");
        let on_path = folder(root.path(), &["path"]);
        let found = program(&on_path, "lit");
        let places = SearchPlaces {
            path: path_of(&[&on_path]),
            cargo_home: None,
            home: None,
        };

        assert_eq!(
            same_file(places.find_on_path("lit")),
            same_file(Some(found))
        );
        assert_eq!(places.find_on_path("other"), None);
        assert_eq!(SearchPlaces::default().find_on_path("lit"), None);
    }

    #[test]
    fn every_program_of_that_name_on_the_path_is_listed_in_path_order() {
        let root = tempfile::tempdir().expect("tempdir");
        let first_dir = folder(root.path(), &["first"]);
        let second_dir = folder(root.path(), &["second"]);
        let elsewhere = folder(root.path(), &["elsewhere"]);
        let first = program(&first_dir, "lit");
        let second = program(&second_dir, "lit");
        program(&elsewhere, "lit");
        let places = SearchPlaces {
            path: path_of(&[&first_dir, &second_dir]),
            cargo_home: None,
            home: None,
        };

        let found: Vec<_> = places
            .find_all_on_path("lit")
            .into_iter()
            .map(|path| same_file(Some(path)))
            .collect();

        assert_eq!(found, [same_file(Some(first)), same_file(Some(second))]);
        assert_eq!(places.find_all_on_path("other"), Vec::<PathBuf>::new());
        assert_eq!(
            SearchPlaces::default().find_all_on_path("lit"),
            Vec::<PathBuf>::new()
        );
    }
}
