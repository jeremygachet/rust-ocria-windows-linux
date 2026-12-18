#![cfg(feature = "fake-lit")]

mod support;

use std::cell::RefCell;
use std::path::Path;

use ocria_nano_desktop::engine::CancelToken;
use ocria_nano_desktop::engine::search::SearchPlaces;
use ocria_nano_desktop::engine::setup::{
    LitStatus, ModelStatus, detect_engine, detect_engine_in, lit_candidates, model_status,
    probe_lit, pull_model,
};

/// A fake `lit` in a fresh tempdir, scripted by `conf`.
fn fake_lit(conf: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), conf);
    (dir, lit)
}

#[test]
fn probe_recognises_liteparse_and_reads_its_version() {
    let (_dir, lit) = fake_lit("");
    assert_eq!(
        probe_lit(&lit),
        LitStatus::Found {
            program: lit.clone(),
            version: "2.26.0".into()
        }
    );
}

#[test]
fn probe_recognises_the_help_text_of_the_npm_package() {
    let (_dir, lit) = fake_lit("help=npm\n");
    assert_eq!(probe_lit(&lit), found(&lit));
}

#[test]
fn probe_rejects_the_llvm_lit_test_runner() {
    let (_dir, lit) = fake_lit("help=llvm\n");
    assert_eq!(probe_lit(&lit), LitStatus::NotLiteParse(lit));
}

#[test]
fn probe_reports_a_program_that_cannot_run_as_not_found() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
        probe_lit(&dir.path().join("nope").join("lit")),
        LitStatus::NotFound
    );
}

#[test]
fn a_configured_fake_lit_is_a_candidate_and_is_probed() {
    let (_dir, lit) = fake_lit("");
    assert_eq!(
        lit_candidates(Some(&lit), &SearchPlaces::default()),
        std::slice::from_ref(&lit)
    );
    assert_eq!(
        probe_lit(&lit),
        LitStatus::Found {
            program: lit,
            version: "2.26.0".into()
        }
    );
}

#[test]
fn model_status_reads_missing_incomplete_and_installed() {
    for (conf, expected) in [
        ("models=missing\n", ModelStatus::Missing),
        ("models=incomplete\n", ModelStatus::Incomplete),
        (
            "models=installed\n",
            ModelStatus::Installed {
                version: "1.5.2".into(),
            },
        ),
    ] {
        let (_dir, lit) = fake_lit(conf);
        assert_eq!(model_status(&lit), expected, "conf: {conf}");
    }
}

#[test]
fn model_status_is_missing_when_lit_cannot_run() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
        model_status(&dir.path().join("nope").join("lit")),
        ModelStatus::Missing
    );
}

#[test]
fn pull_streams_progress_and_installs_the_model() {
    let (_dir, lit) = fake_lit("models=missing\n");
    assert_eq!(model_status(&lit), ModelStatus::Missing);

    let lines = RefCell::new(Vec::new());
    pull_model(&lit, &CancelToken::new(), |line| {
        lines.borrow_mut().push(line.to_owned());
    })
    .expect("the pull succeeds");

    assert_eq!(
        lines.into_inner(),
        [
            "Downloading det.onnx",
            "Downloading rec.onnx",
            "Installing ONNX Runtime"
        ]
    );
    assert_eq!(
        model_status(&lit),
        ModelStatus::Installed {
            version: "1.5.2".into()
        }
    );
}

#[test]
fn failed_pull_reports_the_stderr() {
    let (_dir, lit) = fake_lit("models=missing\npull=fail\n");
    let error = pull_model(&lit, &CancelToken::new(), |_| {})
        .expect_err("the fake pull is scripted to fail");
    assert!(
        error.message.contains("network unreachable"),
        "message: {}",
        error.message
    );
    assert_eq!(model_status(&lit), ModelStatus::Missing);
}

#[test]
fn cancelled_pull_reports_cancelled() {
    let (_dir, lit) = fake_lit("models=missing\n");
    let cancel = CancelToken::new();
    cancel.cancel();
    let error = pull_model(&lit, &cancel, |_| {}).expect_err("the pull is cancelled");
    assert_eq!(error.message, "cancelled");
}

#[test]
fn pull_with_a_missing_program_fails_with_a_message() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing: &Path = &dir.path().join("nope").join("lit");
    let error = pull_model(missing, &CancelToken::new(), |_| {}).expect_err("cannot start lit");
    assert!(!error.message.is_empty());
}

#[test]
fn detection_reports_lit_and_the_model() {
    let (_dir, lit) = fake_lit("models=installed\n");
    assert_eq!(
        detect_engine(Some(&lit)),
        (
            LitStatus::Found {
                program: lit.clone(),
                version: "2.26.0".into()
            },
            ModelStatus::Installed {
                version: "1.5.2".into()
            }
        )
    );
}

#[test]
fn detection_reports_a_missing_or_incomplete_model() {
    for (conf, expected) in [
        ("models=missing\n", ModelStatus::Missing),
        ("models=incomplete\n", ModelStatus::Incomplete),
    ] {
        let (_dir, lit) = fake_lit(conf);
        assert_eq!(detect_engine(Some(&lit)).1, expected, "conf: {conf}");
    }
}

/// A fake `lit` in `<root>/<folder>`, scripted by `conf`.
fn fake_lit_in_folder(root: &Path, folder: &str, conf: &str) -> std::path::PathBuf {
    let dir = root.join(folder);
    std::fs::create_dir_all(&dir).expect("create the folder");
    support::fake_lit_in(&dir, conf)
}

/// Places whose `PATH` is `<root>/on-path` and whose cargo folder is `<root>/cargo-home/bin`.
fn places_in(root: &Path) -> SearchPlaces {
    SearchPlaces {
        path: Some(std::env::join_paths([root.join("on-path")]).expect("join the PATH")),
        cargo_home: Some(root.join("cargo-home")),
        home: None,
    }
}

/// The file a found `lit` is, whatever its spelling: on Windows the `PATH` lookup appends the
/// extension as `PATHEXT` spells it (`.EXE`), the file system does not care.
fn program_of(lit: &LitStatus) -> std::path::PathBuf {
    let LitStatus::Found { program, .. } = lit else {
        panic!("LiteParse was not found: {lit:?}");
    };
    std::fs::canonicalize(program).expect("the program exists")
}

fn found(program: &Path) -> LitStatus {
    LitStatus::Found {
        program: program.to_path_buf(),
        version: "2.26.0".into(),
    }
}

#[test]
fn detection_recognises_a_lit_that_is_not_liteparse() {
    let (_dir, lit) = fake_lit("help=llvm\n");
    assert_eq!(
        detect_engine_in(Some(&lit), &SearchPlaces::default()),
        (LitStatus::NotLiteParse(lit), ModelStatus::Missing)
    );
}

#[test]
fn nothing_to_run_is_not_found() {
    let root = tempfile::tempdir().expect("tempdir");
    let missing = root.path().join("nope").join("lit");
    assert_eq!(
        detect_engine_in(Some(&missing), &places_in(root.path())),
        (LitStatus::NotFound, ModelStatus::Missing)
    );
}

#[test]
fn a_liteparse_installed_by_cargo_is_found_although_it_is_not_on_the_path() {
    let root = tempfile::tempdir().expect("tempdir");
    let installed = fake_lit_in_folder(root.path(), "cargo-home/bin", "models=missing\n");

    assert_eq!(
        detect_engine_in(None, &places_in(root.path())),
        (found(&installed), ModelStatus::Missing)
    );
}

#[test]
fn the_llvm_lit_on_the_path_does_not_hide_the_liteparse_of_cargo() {
    let root = tempfile::tempdir().expect("tempdir");
    fake_lit_in_folder(root.path(), "on-path", "help=llvm\n");
    let installed = fake_lit_in_folder(root.path(), "cargo-home/bin", "");

    let (lit, _) = detect_engine_in(None, &places_in(root.path()));

    assert_eq!(lit, found(&installed));
}

/// The files `programs` are, whatever their spelling (see [`program_of`]).
fn canonical(programs: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    programs
        .iter()
        .map(|program| std::fs::canonicalize(program).expect("the program exists"))
        .collect()
}

#[test]
fn every_lit_of_the_path_is_a_candidate_in_path_order() {
    let root = tempfile::tempdir().expect("tempdir");
    let first = fake_lit_in_folder(root.path(), "path-first", "help=llvm\n");
    let second = fake_lit_in_folder(root.path(), "path-second", "");
    let installed = fake_lit_in_folder(root.path(), "cargo-home/bin", "");
    let places = SearchPlaces {
        path: Some(
            std::env::join_paths([
                root.path().join("path-first"),
                root.path().join("path-second"),
            ])
            .expect("join the PATH"),
        ),
        cargo_home: Some(root.path().join("cargo-home")),
        home: None,
    };

    assert_eq!(
        canonical(&lit_candidates(None, &places)),
        canonical(&[first, second, installed])
    );
}

#[test]
fn the_llvm_lit_ahead_of_liteparse_on_the_path_does_not_hide_it() {
    let root = tempfile::tempdir().expect("tempdir");
    fake_lit_in_folder(root.path(), "llvm", "help=llvm\n");
    let liteparse = fake_lit_in_folder(root.path(), "launcher", "");
    let places = SearchPlaces {
        path: Some(
            std::env::join_paths([root.path().join("llvm"), root.path().join("launcher")])
                .expect("join the PATH"),
        ),
        cargo_home: None,
        home: None,
    };

    let (lit, _) = detect_engine_in(None, &places);

    assert_eq!(
        program_of(&lit),
        std::fs::canonicalize(liteparse).expect("the program exists")
    );
}

#[test]
fn the_candidates_are_tried_in_order_configured_then_path_then_cargo() {
    let root = tempfile::tempdir().expect("tempdir");
    let configured = fake_lit_in_folder(root.path(), "configured", "");
    let on_path = fake_lit_in_folder(root.path(), "on-path", "");
    let installed = fake_lit_in_folder(root.path(), "cargo-home/bin", "");
    let places = places_in(root.path());

    assert_eq!(
        detect_engine_in(Some(&configured), &places).0,
        found(&configured)
    );
    assert_eq!(
        program_of(&detect_engine_in(None, &places).0),
        std::fs::canonicalize(&on_path).expect("the program exists")
    );
    std::fs::remove_file(&on_path).expect("remove the lit of the PATH");
    assert_eq!(detect_engine_in(None, &places).0, found(&installed));
}

#[test]
fn a_configured_lit_that_is_not_liteparse_gives_way_to_a_later_liteparse() {
    let root = tempfile::tempdir().expect("tempdir");
    let configured = fake_lit_in_folder(root.path(), "configured", "help=llvm\n");
    let installed = fake_lit_in_folder(root.path(), "cargo-home/bin", "");

    let (lit, model) = detect_engine_in(Some(&configured), &places_in(root.path()));

    assert_eq!(lit, found(&installed));
    // The model is the one of the lit that won.
    assert_eq!(
        model,
        ModelStatus::Installed {
            version: "1.5.2".into()
        }
    );
}

#[test]
fn without_liteparse_the_first_lit_that_ran_is_reported() {
    let root = tempfile::tempdir().expect("tempdir");
    let configured = fake_lit_in_folder(root.path(), "configured", "help=llvm\n");
    fake_lit_in_folder(root.path(), "on-path", "help=llvm\n");
    fake_lit_in_folder(root.path(), "cargo-home/bin", "help=llvm\n");

    assert_eq!(
        detect_engine_in(Some(&configured), &places_in(root.path())),
        (LitStatus::NotLiteParse(configured), ModelStatus::Missing)
    );
}

#[test]
fn a_candidate_that_cannot_be_started_is_skipped() {
    let root = tempfile::tempdir().expect("tempdir");
    // A file that is not a program, then the LiteParse of cargo.
    let broken = root.path().join("broken-lit");
    std::fs::write(&broken, "not a program").expect("write the file");
    let installed = fake_lit_in_folder(root.path(), "cargo-home/bin", "");

    assert_eq!(
        detect_engine_in(Some(&broken), &places_in(root.path())).0,
        found(&installed)
    );
}
