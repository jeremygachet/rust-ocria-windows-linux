//! Helpers shared by the integration tests that need the fake `lit` executable.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// Copies the `fake-lit` test executable into `dir` (keeping the `.exe` suffix on
/// Windows), writes its `fake_lit.conf` next to the copy and returns the copy.
///
/// Every test works on its own copy so that scenarios, and the `models pull`
/// scenario that rewrites the conf, never interfere with each other.
pub fn fake_lit_in(dir: &Path, conf: &str) -> PathBuf {
    let source = PathBuf::from(env!("CARGO_BIN_EXE_fake-lit"));
    let mut target = dir.join("lit");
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
