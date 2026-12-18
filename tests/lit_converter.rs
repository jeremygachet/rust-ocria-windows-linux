#![cfg(feature = "fake-lit")]

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use ocria_nano_desktop::engine::lit::LitConverter;
use ocria_nano_desktop::engine::{CancelToken, ConversionError, ConversionRequest, Converter};
use ocria_nano_desktop::format::OutputFormat;

fn request(input: PathBuf, output: PathBuf) -> ConversionRequest {
    ConversionRequest {
        input,
        output,
        format: OutputFormat::Markdown,
        ocr_language: "eng".into(),
        target_pages: None,
        password: None,
    }
}

/// Writes `content` to a new input PDF named `name` inside `dir`.
fn input_with(dir: &Path, name: &str, content: &str) -> PathBuf {
    let input = dir.join(name);
    fs::write(&input, content).expect("write input");
    input
}

#[test]
fn converts_and_passes_unicode_paths() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "Relevé été 2026 (copie).pdf", "OK");
    let output = dir.path().join("Relevé été 2026 (copie).md");

    LitConverter::new(lit)
        .convert(&request(input.clone(), output.clone()), &CancelToken::new())
        .expect("conversion succeeds");

    let written = fs::read_to_string(&output).expect("output was written");
    assert_eq!(written.lines().next(), input.to_str());
    assert!(written.contains("ocria-nano"));
}

#[test]
fn a_long_document_is_not_cut_at_the_default_page_limit_of_lit() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "long.pdf", "OK");
    let output = dir.path().join("long.md");

    LitConverter::new(lit)
        .convert(&request(input, output.clone()), &CancelToken::new())
        .expect("conversion succeeds");

    // Fake lit writes the arguments it received, one per line.
    let written = fs::read_to_string(&output).expect("output was written");
    let lines: Vec<&str> = written.lines().collect();
    let at = lines.iter().position(|line| *line == "--max-pages");
    assert_eq!(
        at.and_then(|i| lines.get(i + 1)),
        Some(&"100000"),
        "arguments seen by lit: {written}"
    );
    assert!(
        lines.windows(2).any(|pair| pair == ["--image-mode", "off"]),
        "arguments seen by lit: {written}"
    );
    assert!(
        lines.contains(&"--keep-headers-footers"),
        "arguments seen by lit: {written}"
    );
}

#[test]
fn password_starting_with_a_dash_reaches_lit_as_a_value() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "locked.pdf", "OK");
    let output = dir.path().join("locked.md");
    let mut req = request(input, output.clone());
    req.password = Some("-Tr0ub4dor x".into());

    LitConverter::new(lit)
        .convert(&req, &CancelToken::new())
        .expect("a password that looks like an option is still a value");

    let written = fs::read_to_string(&output).expect("output was written");
    assert!(
        written
            .lines()
            .any(|line| line == "--password=-Tr0ub4dor x"),
        "arguments seen by lit: {written}"
    );
}

#[test]
fn failure_keeps_last_20_stderr_lines_and_removes_output() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "bad.pdf", "FAIL");
    let output = dir.path().join("bad.md");
    // A partial file left at the output path must not survive a failure.
    fs::write(&output, "partial").expect("write partial output");

    let error = LitConverter::new(lit)
        .convert(&request(input, output.clone()), &CancelToken::new())
        .expect_err("fake lit fails on FAIL");

    let ConversionError::Failed { code, stderr_tail } = error else {
        panic!("expected Failed, got {error:?}");
    };
    assert_eq!(code, Some(2));
    assert!(stderr_tail.starts_with("line 6"), "tail: {stderr_tail}");
    assert!(stderr_tail.ends_with("line 25"), "tail: {stderr_tail}");
    assert_eq!(stderr_tail.lines().count(), 20);
    assert!(!output.exists());
}

#[test]
fn missing_output_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "nothing.pdf", "NOOUT");
    let output = dir.path().join("nothing.md");

    let error = LitConverter::new(lit)
        .convert(&request(input, output), &CancelToken::new())
        .expect_err("lit wrote no output");

    assert_eq!(error, ConversionError::MissingOutput);
}

#[test]
fn spawn_error_for_missing_program() {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = input_with(dir.path(), "a.pdf", "OK");
    let output = dir.path().join("a.md");
    let missing = dir.path().join("nope").join("lit");

    let error = LitConverter::new(missing)
        .convert(&request(input, output), &CancelToken::new())
        .expect_err("the program does not exist");

    assert!(matches!(error, ConversionError::Spawn(_)), "got {error:?}");
}

#[test]
fn cancel_kills_quickly_and_removes_partial_output() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "slow.pdf", "SLEEP");
    let output = dir.path().join("slow.md");

    let cancel = CancelToken::new();
    let canceller = {
        let cancel = cancel.clone();
        let output = output.clone();
        thread::spawn(move || {
            // Cancel once fake lit has started writing, so the partial output exists
            // (bounded wait: the machine may be loaded).
            let give_up = Instant::now() + Duration::from_secs(20);
            while !output.exists() && Instant::now() < give_up {
                thread::sleep(Duration::from_millis(20));
            }
            thread::sleep(Duration::from_millis(300));
            let cancelled_at = Instant::now();
            cancel.cancel();
            cancelled_at
        })
    };

    let result = LitConverter::new(lit).convert(&request(input, output.clone()), &cancel);
    let cancelled_at = canceller.join().expect("canceller thread");

    assert_eq!(result, Err(ConversionError::Cancelled));
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(2),
        "cancellation took {:?}",
        cancelled_at.elapsed()
    );
    assert!(!output.exists());
}

#[test]
fn cancel_kills_the_whole_process_tree() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lit = support::fake_lit_in(dir.path(), "");
    let input = input_with(dir.path(), "tree.pdf", "TREE");
    let output = dir.path().join("tree.md");
    // Fake lit starts a grandchild that writes `.started` at once and `.late` 3 s later,
    // unless it was killed in between.
    let (started, late) = (
        output.with_extension("started"),
        output.with_extension("late"),
    );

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
        })
    };

    let result = LitConverter::new(lit).convert(&request(input, output), &cancel);
    canceller.join().expect("canceller thread");
    thread::sleep(Duration::from_millis(4_500));

    assert_eq!(result, Err(ConversionError::Cancelled));
    assert!(started.exists(), "the grandchild never ran");
    assert!(!late.exists(), "the grandchild survived the cancellation");
}
