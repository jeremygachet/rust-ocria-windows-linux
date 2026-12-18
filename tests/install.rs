//! `cargo install liteparse` as the app runs it, against a fake `cargo` (the `fake-lit` test
//! executable copied under that name).

#![cfg(feature = "fake-lit")]

mod support;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use ocria_nano_desktop::engine::CancelToken;
use ocria_nano_desktop::engine::install::{InstallError, install_liteparse};
use ocria_nano_desktop::engine::search::SearchPlaces;
use ocria_nano_desktop::engine::setup::{LitStatus, detect_engine_in};

/// A fake `cargo` in `<root>/cargo-home/bin`, scripted by `conf`, and the places that lead to it.
fn cargo_in(root: &Path, conf: &str) -> (PathBuf, SearchPlaces) {
    let bin = root.join("cargo-home").join("bin");
    fs::create_dir_all(&bin).expect("create the cargo folder");
    let cargo = support::fake_cargo_in(&bin, conf);
    let places = SearchPlaces {
        path: None,
        cargo_home: Some(root.join("cargo-home")),
        home: None,
    };
    (cargo, places)
}

fn bin_file(cargo: &Path, name: &str) -> PathBuf {
    cargo.with_file_name(name)
}

#[test]
fn cargo_receives_exactly_the_documented_arguments() {
    let root = tempfile::tempdir().expect("tempdir");
    let (cargo, places) = cargo_in(root.path(), "");

    install_liteparse(&places, &CancelToken::new(), |_| {}).expect("the install succeeds");

    let received = fs::read_to_string(bin_file(&cargo, "cargo_install.args")).expect("args");
    assert_eq!(
        received.lines().collect::<Vec<_>>(),
        ["install", "liteparse", "--version", "=2.26.0", "--locked"]
    );
}

#[test]
fn cargo_runs_from_the_home_folder_of_the_user() {
    let root = tempfile::tempdir().expect("tempdir");
    let (cargo, mut places) = cargo_in(root.path(), "");
    let home = root.path().join("home");
    fs::create_dir_all(&home).expect("create the home folder");
    places.home = Some(home.clone());

    install_liteparse(&places, &CancelToken::new(), |_| {}).expect("the install succeeds");

    let ran_in = fs::read_to_string(bin_file(&cargo, "cargo_install.cwd")).expect("cwd");
    assert_eq!(
        fs::canonicalize(ran_in).expect("the working directory exists"),
        fs::canonicalize(home).expect("the home folder exists")
    );
}

#[test]
fn the_progress_streams_and_lit_ends_up_where_the_app_looks() {
    let root = tempfile::tempdir().expect("tempdir");
    let (_cargo, places) = cargo_in(root.path(), "models=missing\n");
    let before = detect_engine_in(None, &places).0;
    assert_eq!(before, LitStatus::NotFound);

    let lines = RefCell::new(Vec::new());
    install_liteparse(&places, &CancelToken::new(), |line| {
        lines.borrow_mut().push(line.to_owned());
    })
    .expect("the install succeeds");

    let lines = lines.into_inner();
    assert_eq!(
        lines.first().map(String::as_str),
        Some("  Installing liteparse v2.26.0")
    );
    assert!(
        lines
            .last()
            .is_some_and(|line| line.contains("Installed package")),
        "{lines:?}"
    );
    assert!(
        matches!(detect_engine_in(None, &places).0, LitStatus::Found { .. }),
        "the installed lit is not found"
    );
}

#[test]
fn a_failed_install_reports_the_last_stderr_lines() {
    let root = tempfile::tempdir().expect("tempdir");
    let (_cargo, places) = cargo_in(root.path(), "install=fail\n");

    let error = install_liteparse(&places, &CancelToken::new(), |_| {})
        .expect_err("the fake cargo is scripted to fail");

    let InstallError::Failed { message } = error else {
        panic!("expected a failure, got {error:?}");
    };
    let lines: Vec<&str> = message.lines().collect();
    assert_eq!(lines.len(), 20, "{message}");
    assert_eq!(
        lines.last().copied(),
        Some("error: failed to compile `liteparse v2.26.0`")
    );
    assert!(!message.contains("crate1\n"), "the tail starts too early");
    assert_eq!(detect_engine_in(None, &places).0, LitStatus::NotFound);
}

#[test]
fn without_cargo_the_install_says_that_rust_is_missing() {
    let root = tempfile::tempdir().expect("tempdir");
    let places = SearchPlaces {
        path: None,
        cargo_home: Some(root.path().join("cargo-home")),
        home: Some(root.path().join("home")),
    };

    let result = install_liteparse(&places, &CancelToken::new(), |_| {});

    assert_eq!(result, Err(InstallError::CargoMissing));
}

#[test]
fn a_cargo_that_cannot_be_started_is_a_failure_with_a_message() {
    let root = tempfile::tempdir().expect("tempdir");
    let bin = root.path().join("cargo-home").join("bin");
    fs::create_dir_all(&bin).expect("create the cargo folder");
    let broken = bin.join(format!("cargo{}", std::env::consts::EXE_SUFFIX));
    fs::write(&broken, "not a program").expect("write the file");
    let places = SearchPlaces {
        path: None,
        cargo_home: Some(root.path().join("cargo-home")),
        home: None,
    };

    let error = install_liteparse(&places, &CancelToken::new(), |_| {})
        .expect_err("the file is not a program");

    let InstallError::Failed { message } = error else {
        panic!("expected a failure, got {error:?}");
    };
    assert!(message.contains("could not start cargo"), "{message}");
}

#[test]
fn cancelling_kills_the_whole_process_tree() {
    let root = tempfile::tempdir().expect("tempdir");
    let (cargo, places) = cargo_in(root.path(), "install=sleep\n");
    // The fake cargo starts a grandchild that writes `.started` at once and `.late` 3 s later,
    // unless it was killed in between.
    let started = bin_file(&cargo, "cargo_install.started");
    let late = bin_file(&cargo, "cargo_install.late");

    let cancel = CancelToken::new();
    let canceller = {
        let cancel = cancel.clone();
        let started = started.clone();
        thread::spawn(move || {
            // Bounded wait: the machine may be loaded.
            let give_up = Instant::now() + Duration::from_secs(20);
            while !started.exists() && Instant::now() < give_up {
                thread::sleep(Duration::from_millis(20));
            }
            cancel.cancel();
            Instant::now()
        })
    };

    let result = install_liteparse(&places, &cancel, |_| {});
    let cancelled_at = canceller.join().expect("canceller thread");
    let returned_after = cancelled_at.elapsed();
    thread::sleep(Duration::from_millis(4_500));

    assert_eq!(result, Err(InstallError::Cancelled));
    assert!(
        returned_after < Duration::from_secs(10),
        "returned {returned_after:?} after the cancellation"
    );
    assert!(started.exists(), "the grandchild never ran");
    assert!(!late.exists(), "the grandchild survived the cancellation");
}
