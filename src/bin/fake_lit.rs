//! Test-only stand-in for the LiteParse `lit` CLI, built with the `fake-lit`
//! feature and never shipped.
//!
//! Behaviour is scripted by an optional `fake_lit.conf` next to the executable
//! (`key=value` lines): `help=llvm|npm`, `models=installed|incomplete|missing`,
//! `pull=fail|sleep` (`sleep` prints the progress, then waits as long as a `SLEEP` input does
//! before installing the model). `lit parse` reacts to the (trimmed) content of its input file:
//! `FAIL`, `SLEEP`, `TREE` (like `SLEEP`, after starting a grandchild process), `NOOUT`, anything
//! else succeeds. It rejects a `--password` followed by a separate value that starts with `-`, as
//! the real CLI does.
//!
//! The same executable, copied as `cargo`, stands in for `cargo install liteparse …`: it writes the
//! arguments it received to `cargo_install.args` (one per line) and its working directory to
//! `cargo_install.cwd`, next to itself, and prints cargo-like progress on stderr. `install=fail`
//! makes it fail after 25 lines, `install=sleep` makes it start a grandchild and wait as long as a
//! `SLEEP` input does; otherwise it installs LiteParse by copying itself as `lit` next to itself,
//! like `cargo install` does into `<CARGO_HOME>/bin`.
//!
//! Copied as `node`, it stands in for Node.js running the npm package: it accepts only a `cli.js`
//! that exists as its first argument, then answers the rest as `lit` does.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Duration;

const LIT_HELP: &str = "OSS document parsing tool (supports PDF, DOCX, XLSX, images, and more)";
const NPM_HELP: &str = "Usage: liteparse [options] [command]\n\n\
                        Fast, lightweight PDF and document parsing";
const LLVM_HELP: &str = "lit - LLVM Integrated Tester";
const MODEL_LINE: &str = "ocria-nano@1.5.2  55.0 MB  /models";
const NO_MODEL: &str = "No model packages installed (try `lit models pull ocria-nano`).";

/// How long `lit parse` pretends to work on a `SLEEP` input, and `lit models pull` with `pull=sleep`.
const SLEEP_SECONDS: u64 = 30;

/// How long the grandchild of a `TREE` input lives before it leaves its `.late` file.
const GRANDCHILD_MILLIS: u64 = 3_000;

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match without_script(&args).and_then(run) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("fake-lit: {error}");
            ExitCode::from(3)
        }
    }
}

/// The arguments for `lit`: all of them, or those after the script when this is `node`.
fn without_script(args: &[OsString]) -> io::Result<&[OsString]> {
    if env::current_exe()?.file_stem() != Some("node".as_ref()) {
        return Ok(args);
    }
    match args {
        [script, rest @ ..] if script.to_string_lossy().ends_with("cli.js") => {
            fs::metadata(script)?;
            Ok(rest)
        }
        _ => Err(io::Error::other("node: expects the path of cli.js")),
    }
}

fn run(args: &[OsString]) -> io::Result<u8> {
    let words: Vec<String> = args
        .iter()
        .take(3)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--help", ..] => help(),
        ["--version", ..] => print_line("lit 2.26.0"),
        ["models", "list", ..] => models_list(),
        ["models", "pull", "ocria-nano"] => models_pull(),
        ["parse", ..] => parse(&args[1..]),
        ["install", "liteparse", ..] => cargo_install(args),
        ["grandchild", ..] => grandchild(&args[1..]),
        _ => {
            eprintln!("fake-lit: unsupported arguments {words:?}");
            Ok(64)
        }
    }
}

fn print_line(text: &str) -> io::Result<u8> {
    writeln!(io::stdout(), "{text}")?;
    Ok(0)
}

fn conf_path() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("fake_lit.conf"))
}

/// The `key=value` lines of `fake_lit.conf`; empty when the file is missing.
fn read_conf() -> io::Result<Vec<(String, String)>> {
    let text = match fs::read_to_string(conf_path()?) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    Ok(text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect())
}

fn conf_value(key: &str) -> io::Result<Option<String>> {
    Ok(read_conf()?
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v))
}

fn help() -> io::Result<u8> {
    match conf_value("help")?.as_deref() {
        Some("llvm") => print_line(LLVM_HELP),
        Some("npm") => print_line(NPM_HELP),
        _ => print_line(LIT_HELP),
    }
}

fn models_list() -> io::Result<u8> {
    match conf_value("models")?.as_deref() {
        Some("missing") => print_line(NO_MODEL),
        Some("incomplete") => print_line(&format!("{MODEL_LINE}  (incomplete: pull again)")),
        _ => print_line(MODEL_LINE),
    }
}

fn models_pull() -> io::Result<u8> {
    let mut stderr = io::stderr();
    for step in [
        "Downloading det.onnx",
        "Downloading rec.onnx",
        "Installing ONNX Runtime",
    ] {
        writeln!(stderr, "{step}")?;
    }
    match conf_value("pull")?.as_deref() {
        Some("fail") => {
            writeln!(stderr, "error: network unreachable")?;
            return Ok(1);
        }
        Some("sleep") => thread::sleep(Duration::from_secs(SLEEP_SECONDS)),
        _ => {}
    }
    // The model is now installed: remember it for the next `models list`.
    let mut conf = read_conf()?;
    conf.retain(|(k, _)| k != "models");
    conf.push(("models".to_owned(), "installed".to_owned()));
    let text: String = conf.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    fs::write(conf_path()?, text)?;
    Ok(0)
}

/// `parse <input> … -o <output>`: behaviour depends on the input's content.
fn parse(args: &[OsString]) -> io::Result<u8> {
    let input = args
        .first()
        .ok_or_else(|| io::Error::other("parse: missing input"))?;
    let output = args
        .iter()
        .position(|a| a == "-o")
        .and_then(|i| args.get(i + 1))
        .ok_or_else(|| io::Error::other("parse: missing -o <output>"))?;
    // Like clap without `allow_hyphen_values`: a separate `--password` value that starts with
    // `-` is read as an option, so the password must travel as `--password=<value>`.
    let option_like_password = args
        .windows(2)
        .find(|pair| pair[0] == "--password" && pair[1].to_string_lossy().starts_with('-'));
    if let Some(pair) = option_like_password {
        eprintln!(
            "error: unexpected argument '{}' found",
            pair[1].to_string_lossy()
        );
        return Ok(2);
    }
    let content = fs::read_to_string(input)?;
    match content.trim() {
        "FAIL" => {
            let mut stderr = io::stderr();
            for n in 1..=25 {
                writeln!(stderr, "line {n}")?;
            }
            Ok(2)
        }
        "SLEEP" => {
            fs::write(output, "partial")?;
            thread::sleep(Duration::from_secs(SLEEP_SECONDS));
            Ok(0)
        }
        "TREE" => {
            let started = Path::new(output).with_extension("started");
            let late = Path::new(output).with_extension("late");
            let mut child = Command::new(env::current_exe()?)
                .arg("grandchild")
                .arg(&started)
                .arg(&late)
                .spawn()?;
            fs::write(output, "partial")?;
            thread::sleep(Duration::from_secs(SLEEP_SECONDS));
            child.wait()?;
            Ok(0)
        }
        "NOOUT" => Ok(0),
        _ => {
            let listing: String = args
                .iter()
                .map(|a| format!("{}\n", a.to_string_lossy()))
                .collect();
            fs::write(output, listing)?;
            Ok(0)
        }
    }
}

/// `install liteparse …`, as `cargo` runs it: what the app asked for is recorded, then the
/// scripted outcome follows.
fn cargo_install(args: &[OsString]) -> io::Result<u8> {
    let exe = env::current_exe()?;
    let record: String = args
        .iter()
        .map(|a| format!("{}\n", a.to_string_lossy()))
        .collect();
    fs::write(exe.with_file_name("cargo_install.args"), record)?;
    fs::write(
        exe.with_file_name("cargo_install.cwd"),
        env::current_dir()?.to_string_lossy().as_bytes(),
    )?;
    let mut stderr = io::stderr();
    writeln!(stderr, "  Installing liteparse v2.26.0")?;
    writeln!(stderr, "   Compiling liteparse v2.26.0")?;
    match conf_value("install")?.as_deref() {
        Some("fail") => {
            for n in 1..=25 {
                writeln!(stderr, "   Compiling crate{n}")?;
            }
            writeln!(stderr, "error: failed to compile `liteparse v2.26.0`")?;
            Ok(101)
        }
        Some("sleep") => {
            let started = exe.with_file_name("cargo_install.started");
            let late = exe.with_file_name("cargo_install.late");
            let mut child = Command::new(&exe)
                .arg("grandchild")
                .arg(&started)
                .arg(&late)
                .spawn()?;
            thread::sleep(Duration::from_secs(SLEEP_SECONDS));
            child.wait()?;
            Ok(0)
        }
        _ => {
            let lit = exe.with_file_name(format!("lit{}", env::consts::EXE_SUFFIX));
            fs::copy(&exe, lit)?;
            writeln!(
                stderr,
                "    Finished `release` profile [optimized] target(s)"
            )?;
            writeln!(
                stderr,
                "   Installed package `liteparse v2.26.0` (executable `lit`)"
            )?;
            Ok(0)
        }
    }
}

/// `grandchild <started> <late>`: marks that it runs, then leaves `late` after a while, which
/// it only does when nobody killed it first.
fn grandchild(args: &[OsString]) -> io::Result<u8> {
    let [started, late] = args else {
        return Err(io::Error::other("grandchild: expects <started> <late>"));
    };
    fs::write(started, "")?;
    thread::sleep(Duration::from_millis(GRANDCHILD_MILLIS));
    fs::write(late, "")?;
    Ok(0)
}
