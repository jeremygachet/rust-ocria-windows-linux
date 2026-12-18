#![cfg(feature = "fake-lit")]

mod support;

use std::cell::RefCell;
use std::path::Path;

use ocria_nano_desktop::engine::CancelToken;
use ocria_nano_desktop::engine::setup::{
    LitStatus, ModelStatus, detect_engine, model_status, probe_lit, pull_model, resolve_lit,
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
fn a_configured_path_that_does_not_exist_falls_back_to_the_path_lookup() {
    let dir = tempfile::tempdir().expect("tempdir");
    let nonexistent = dir.path().join("nope").join("lit");
    let resolved = resolve_lit(Some(&nonexistent));
    assert_ne!(resolved.as_deref(), Some(nonexistent.as_path()));
    assert_eq!(resolved, resolve_lit(None));
}

#[test]
fn a_configured_fake_lit_is_resolved_and_probed() {
    let (_dir, lit) = fake_lit("");
    let resolved = resolve_lit(Some(&lit)).expect("a configured file is resolved");
    assert_eq!(resolved, lit);
    assert_eq!(
        probe_lit(&resolved),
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

#[test]
fn detection_recognises_a_lit_that_is_not_liteparse() {
    let (_dir, lit) = fake_lit("help=llvm\n");
    assert_eq!(
        detect_engine(Some(&lit)),
        (LitStatus::NotLiteParse(lit), ModelStatus::Missing)
    );
}
