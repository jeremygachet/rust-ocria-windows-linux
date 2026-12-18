//! Helpers shared by the integration tests that need the fake `lit` executable.

// Every test crate compiles this module on its own and uses only some of the helpers.
#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use ocria_nano_desktop::app_state::EngineStatus;
use ocria_nano_desktop::ui::OcriaApp;

/// Generous upper bound for anything that should happen "soon" on a loaded machine.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// Copies the `fake-lit` test executable into `dir` as `lit` (keeping the `.exe` suffix on
/// Windows), writes its `fake_lit.conf` next to the copy and returns the copy.
///
/// Every test works on its own copy so that scenarios, and the `models pull`
/// scenario that rewrites the conf, never interfere with each other.
pub fn fake_lit_in(dir: &Path, conf: &str) -> PathBuf {
    fake_program_in(dir, "lit", conf)
}

/// Like [`fake_lit_in`], with the copy named `cargo`: the fake answers `install liteparse …` as
/// `cargo install` would, and installs a `lit` next to itself (see `src/bin/fake_lit.rs`).
pub fn fake_cargo_in(dir: &Path, conf: &str) -> PathBuf {
    fake_program_in(dir, "cargo", conf)
}

/// Lays out in `dir` what `npm i -g @llamaindex/liteparse` leaves on Windows, with a fake `node`
/// scripted by `conf`, and returns `lit.cmd`.
///
/// Running this `lit.cmd` leaves a `shell-was-used` file next to it, which no test wants.
pub fn fake_npm_lit_in(dir: &Path, conf: &str) -> PathBuf {
    let dist = dir.join("node_modules/@llamaindex/liteparse/dist");
    fs::create_dir_all(&dist).expect("create the npm package");
    fs::write(dist.join("cli.js"), "").expect("write cli.js");
    fake_program_in(dir, "node", &format!("help=npm\n{conf}"));
    let shim = dir.join("lit.cmd");
    fs::write(&shim, "@echo off\r\necho used> \"%~dp0shell-was-used\"\r\n").expect("write lit.cmd");
    shim
}

fn fake_program_in(dir: &Path, name: &str, conf: &str) -> PathBuf {
    let source = PathBuf::from(env!("CARGO_BIN_EXE_fake-lit"));
    let mut target = dir.join(name);
    if let Some(extension) = source.extension() {
        target.set_extension(extension);
    }
    fs::copy(&source, &target).expect("copy the fake-lit executable");
    fs::write(dir.join("fake_lit.conf"), conf).expect("write fake_lit.conf");
    wait_until_executable(&target);
    target
}

/// Waits until `program` can be executed.
///
/// Linux refuses to execute a file that a process still holds open for writing
/// ("Text file busy"). Tests run in parallel threads: one that forks while
/// another is still copying its executable leaks that open file into the short-
/// lived child, so the copy may stay busy for a few milliseconds after it is
/// closed. Once a probe run succeeds nobody holds the file any more.
fn wait_until_executable(program: &Path) {
    for _ in 0..500 {
        let probe = Command::new(program)
            .arg("--version")
            .stdout(Stdio::null())
            .status();
        match probe {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => {
                thread::sleep(Duration::from_millis(10));
            }
            _ => return,
        }
    }
}

/// Steps the app until `done` holds, so that the background threads get the time to answer.
pub fn wait_until(
    harness: &mut Harness<'static, OcriaApp>,
    what: &str,
    done: impl Fn(&OcriaApp) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        harness.step();
        if done(harness.state()) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}; engine: {:?}",
            harness.state().model().state.engine
        );
        thread::sleep(Duration::from_millis(20));
    }
}

pub fn wait_for_engine(harness: &mut Harness<'static, OcriaApp>, expected: &EngineStatus) {
    wait_until(harness, &format!("{expected:?}"), |app| {
        app.model().state.engine == *expected
    });
}
