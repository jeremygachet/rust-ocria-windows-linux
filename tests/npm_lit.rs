//! LiteParse as `npm i -g @llamaindex/liteparse` installs it on Windows: a `lit.cmd` that only a
//! shell can start, next to the `node_modules` that hold the real program.
#![cfg(all(windows, feature = "fake-lit"))]

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use ocria_nano_desktop::engine::lit::LitConverter;
use ocria_nano_desktop::engine::search::SearchPlaces;
use ocria_nano_desktop::engine::setup::{
    LitStatus, ModelStatus, detect_engine_in, model_status, pull_model,
};
use ocria_nano_desktop::engine::{CancelToken, ConversionRequest, Converter};
use ocria_nano_desktop::format::OutputFormat;

/// Places that are only a `PATH` made of `dirs`.
fn path_of(dirs: &[&Path]) -> SearchPlaces {
    SearchPlaces {
        path: Some(std::env::join_paths(dirs).expect("join the PATH")),
        cargo_home: None,
        home: None,
    }
}

/// The LiteParse that was found, as a canonical path (`PATHEXT` may spell `.CMD`).
fn program_of(lit: LitStatus) -> PathBuf {
    let LitStatus::Found { program, version } = lit else {
        panic!("LiteParse was not found: {lit:?}");
    };
    assert_eq!(version, "2.26.0");
    fs::canonicalize(program).expect("the program exists")
}

fn installed() -> ModelStatus {
    ModelStatus::Installed {
        version: "1.5.2".into(),
    }
}

#[test]
fn the_npm_install_on_the_path_is_found_without_a_shell() {
    let dir = tempfile::tempdir().expect("tempdir");
    let shim = support::fake_npm_lit_in(dir.path(), "");

    let (lit, model) = detect_engine_in(None, &path_of(&[dir.path()]));

    assert_eq!(program_of(lit), fs::canonicalize(shim).expect("lit.cmd"));
    assert_eq!(model, installed());
    assert!(!dir.path().join("shell-was-used").exists());
}

#[test]
fn any_launcher_of_the_npm_install_can_be_configured() {
    let dir = tempfile::tempdir().expect("tempdir");
    support::fake_npm_lit_in(dir.path(), "");
    for name in ["lit.cmd", "lit.ps1", "lit"] {
        let launcher = dir.path().join(name);
        fs::write(&launcher, "").expect("write the launcher");

        let (lit, _) = detect_engine_in(Some(&launcher), &SearchPlaces::default());

        assert!(matches!(lit, LitStatus::Found { .. }), "{name}: {lit:?}");
    }
}

#[test]
fn the_llvm_lit_ahead_of_the_npm_install_does_not_hide_it() {
    let root = tempfile::tempdir().expect("tempdir");
    let (llvm, npm) = (root.path().join("llvm"), root.path().join("npm"));
    fs::create_dir_all(&llvm).expect("create the folder");
    fs::create_dir_all(&npm).expect("create the folder");
    support::fake_lit_in(&llvm, "help=llvm\n");
    let shim = support::fake_npm_lit_in(&npm, "");

    let (lit, _) = detect_engine_in(None, &path_of(&[&llvm, &npm]));

    assert_eq!(program_of(lit), fs::canonicalize(shim).expect("lit.cmd"));
}

#[test]
fn a_batch_file_that_is_not_the_npm_launcher_is_never_started() {
    let dir = tempfile::tempdir().expect("tempdir");
    let shim = support::fake_npm_lit_in(dir.path(), "");
    fs::remove_dir_all(dir.path().join("node_modules")).expect("remove the npm package");

    let (lit, _) = detect_engine_in(Some(&shim), &path_of(&[dir.path()]));

    assert_eq!(lit, LitStatus::NotFound);
    assert!(!dir.path().join("shell-was-used").exists());
}

#[test]
fn the_npm_install_pulls_the_model() {
    let dir = tempfile::tempdir().expect("tempdir");
    let shim = support::fake_npm_lit_in(dir.path(), "models=missing\n");
    assert_eq!(model_status(&shim), ModelStatus::Missing);

    pull_model(&shim, &CancelToken::new(), |_| {}).expect("the pull succeeds");

    assert_eq!(model_status(&shim), installed());
}

#[test]
fn the_npm_install_receives_paths_and_password_unchanged() {
    let dir = tempfile::tempdir().expect("tempdir");
    let shim = support::fake_npm_lit_in(dir.path(), "");
    // All of these mean something to `cmd.exe`.
    let input = dir.path().join("été 100% & %PATH% ^(1)!.pdf");
    let output = dir.path().join("out & %TEMP%.md");
    let password = r#"a"b & %PATH% ^|\"#;
    fs::write(&input, "fine").expect("write the input");

    LitConverter::new(shim)
        .convert(
            &ConversionRequest {
                input: input.clone(),
                output: output.clone(),
                format: OutputFormat::Markdown,
                ocr_language: "eng".into(),
                target_pages: None,
                password: Some(password.into()),
            },
            &CancelToken::new(),
        )
        .expect("the conversion succeeds");

    // The fake writes the arguments it received, one per line.
    let received = fs::read_to_string(&output).expect("read the output");
    let received: Vec<_> = received.lines().collect();
    assert_eq!(received[0], input.to_string_lossy());
    assert!(received.contains(&&*output.to_string_lossy()));
    assert!(received.contains(&&*format!("--password={password}")));
    assert!(!dir.path().join("shell-was-used").exists());
}
