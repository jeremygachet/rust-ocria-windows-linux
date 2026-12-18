# OCRia-nano Desktop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A bilingual (EN/FR) egui desktop app for Windows and Ubuntu that converts dropped PDFs to Markdown/Text/JSON through the LiteParse `lit` CLI with the OCRia-nano model, with a FIFO queue, a ☰ menu (Settings, Help, demo tour) and bilingual SEO/GEO documentation.

**Architecture:** One Cargo package: a library crate holding all logic (pure modules + a process-spawning engine behind a `Converter` trait + a thread-per-job FIFO queue) and a thin eframe binary. The UI renders from an `AppState` and returns `UiAction`s, so behaviour is tested without a window; a feature-gated `fake-lit` binary stands in for `lit` in integration tests.

**Tech Stack:** Rust stable 1.95 or later (edition 2024), eframe/egui (latest), rfd, serde + toml, directories, sys-locale, thiserror, log + env_logger, open, which, command-group 5 (process tree kill; `process-wrap` is acceptable if command-group does not build), dev: tempfile, egui_kittest (same minor as egui).

**Spec:** `docs/superpowers/specs/2026-12-18-ocria-nano-desktop-design.md` — read it before any task.

## Global Constraints

- Code, identifiers, comments, commit messages: English. User-facing strings: only through `i18n` (EN + FR).
- Package `ocria-nano-desktop`, library `ocria_nano_desktop`, binary `ocria-nano-desktop`.
- Every task: TDD (failing test first), `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features` green before commit.
- Defaults: format Markdown; parallelism 2 (range 1–16); max files at once 10 (range 1–500); OCR language `eng` (`[a-z_+]+`); target pages empty or `^\d+(-\d+)?(,\d+(-\d+)?)*$`; password never persisted.
- Settings file: `<config_dir>/ocria-nano-desktop/settings.toml`, where `<config_dir>` is `directories::BaseDirs::config_dir()` (`~/.config` on Linux, `%APPDATA%` on Windows). `ProjectDirs` is not used: on Windows it would insert an extra `config` folder.
- `lit` arguments are always `parse <input> --format <markdown|text|json> -o <output> --ocr-backend ocria-nano --ocr-language <lang> --max-pages 100000 [--image-mode off] [--target-pages <p>] [--password=<pwd>] -q`, passed as `OsString`s (no shell, no string joining). `--max-pages 100000` lifts the silent 1000-page default of `lit`; `--image-mode off` is passed for Markdown only (the placeholder image links would point to files that are never written).
- `lit` is LiteParse iff `lit --help` stdout contains `OSS document parsing tool`.
- Model is ready iff `lit models list` stdout has a line starting `ocria-nano@` that does not contain `(incomplete`.
- Output extensions: `md`, `txt`, `json`. Never overwrite: `<stem>.<ext>`, then `<stem> (1).<ext>`, `<stem> (2).<ext>`…
- Failure message keeps the last 20 stderr lines.
- The app makes no network calls; only the user-triggered `lit models pull ocria-nano` downloads.
- Every child process is spawned as a group (process group on Linux, Job Object with kill-on-close on Windows) and killed as a group. On Unix, SIGTERM, SIGINT and SIGHUP close the window like its close button, so that the groups are killed (`signal-hook`, `src/signals.rs`).
- No `unwrap()`/`expect()` outside tests and `main.rs` bootstrap; no `unsafe`.

## Review Focus

1. **Paths with spaces, accents and parentheses** (`Relevé été 2026 (copie).pdf`, OneDrive folders) must reach `lit` byte-for-byte and produce `Relevé été 2026 (copie).md` → test in Task 6 (fake-lit echo) and Task 5 (output_path).
2. **Destination folder deleted or not a folder between adding and starting** → that job fails with `JobError::DestinationMissing`, the next jobs still run → test in Task 8.
3. **Same file name from two folders in one batch** (`a/report.pdf`, `b/report.pdf`) running in parallel → `report.md` and `report (1).md`, never the same file → test in Task 8.
4. **Hand-edited or corrupt `settings.toml`** (`parallelism = 0`, `max_files = 99999`, `language = "de"`, garbage bytes) → app starts with clamped values/defaults → tests in Task 4.
5. **Window closed mid-conversion** (or SIGTERM, SIGINT or SIGHUP on Unix) → `lit` (and its children) killed within 2 s, partial output deleted, waiting jobs dropped → tests in Task 6 (cancel) and Task 8 (shutdown); the signals are covered by the hardening pass below.

## Execution & agents

Waves (tasks in a wave are independent and may run in parallel, each in its own worktree when parallel):

| Wave | Tasks | Notes |
|---|---|---|
| 0 | 1 | scaffold + CI, everything depends on it |
| 1 | 2, 3, 5, 10 | pure modules, no shared files except `lib.rs` (one `pub mod` line each; merge trivially) |
| 2 | 4, 6 | settings (needs 2, 3); engine (needs 2) |
| 3 | 7, 8 | setup (needs 6); queue (needs 5, 6) |
| 4 | 9 | app state (needs 4, 5, 8) |
| 5 | 11 | main window + wiring (needs 7, 9) |
| 6 | 12 → 13 | sequential: both edit `ui/mod.rs` |
| 6' | 14 | docs, parallel with 12/13 (facts come from the spec) |
| 7 | 15 | final verification + whole-branch review |

Agent roles per task: one **implementer** subagent (follows the task steps, TDD), then one **reviewer** subagent (spec compliance + code quality, reads the spec section the task cites). Task 14 uses a **docs writer** (applies the `unslop` guardrail to English prose) and a separate **French reviewer** (native-quality French, SEO/GEO rules of spec §9b). Task 15 ends with one whole-branch reviewer.

---

### Task 1: Scaffold, tooling and CI

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `rustfmt.toml`, `.gitignore`, `.cargo/config.toml`, `.github/workflows/ci.yml`, `tests/smoke.rs`

**Interfaces:**
- Produces: package/lib/bin names from Global Constraints; feature `fake-lit` (empty, enables the `fake-lit` bin, Task 6); cargo alias `t = "test --all-features"`.

- [ ] **Step 1: Write the failing test** `tests/smoke.rs`:

```rust
#[test]
fn library_exposes_version() {
    assert_eq!(ocria_nano_desktop::VERSION, env!("CARGO_PKG_VERSION"));
}
```

- [ ] **Step 2: Run** `cargo test` — Expected: FAIL (no package / `VERSION` missing).
- [ ] **Step 3: Create the package.** `Cargo.toml`: edition 2024, `rust-version = "1.95"`, license `MIT OR Apache-2.0`, description "Local desktop app converting PDF to Markdown, text or JSON with LlamaIndex OCRia-nano (LiteParse)". Add all runtime and dev dependencies from Tech Stack now. `[features] fake-lit = []`. `[[bin]] name = "ocria-nano-desktop" path = "src/main.rs"`. `src/lib.rs`: `pub const VERSION: &str = env!("CARGO_PKG_VERSION");` with `#![forbid(unsafe_code)]`. `src/main.rs`: opens an empty eframe window titled "OCRia-nano" (replaced in Task 11); with `#![forbid(unsafe_code)]`, and on Windows `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`. `.gitignore`: `/target`. `.cargo/config.toml`: `[alias] t = "test --all-features"`.
- [ ] **Step 4: CI** `.github/workflows/ci.yml`: on push and pull_request; matrix `ubuntu-latest`, `windows-latest`; steps: checkout, `dtolnay/rust-toolchain@stable` with rustfmt+clippy, `Swatinem/rust-cache@v2`, on Ubuntu `sudo apt-get update && sudo apt-get install -y libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev` (no GTK: `rfd` uses the xdg-portal backend), then `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features`, `cargo build --release`, upload `target/release/ocria-nano-desktop[.exe]` as artifact `ocria-nano-desktop-${{ matrix.os }}` with `if-no-files-found: error`. Top-level `permissions: contents: read`.
- [ ] **Step 5: Run** `cargo t && cargo clippy --all-targets --all-features -- -D warnings && cargo fmt --check` — Expected: PASS, no warnings.
- [ ] **Step 6: Commit** `git add -A && git commit -m "chore: scaffold crate, tooling and CI"`

---

### Task 2: Output format

**Files:**
- Create: `src/format.rs` · Modify: `src/lib.rs` (`pub mod format;`)

**Interfaces:**
- Produces: `#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)] #[serde(rename_all = "lowercase")] pub enum OutputFormat { #[default] Markdown, Text, Json }` with `pub const ALL: [OutputFormat; 3]`, `pub fn cli_value(self) -> &'static str`, `pub fn extension(self) -> &'static str`.

- [ ] **Step 1: Failing tests** (in-module `#[cfg(test)]`):

```rust
#[test] fn markdown_is_default() { assert_eq!(OutputFormat::default(), OutputFormat::Markdown); }
#[test] fn cli_values() {
    assert_eq!(OutputFormat::ALL.map(|f| f.cli_value()), ["markdown", "text", "json"]);
}
#[test] fn extensions() {
    assert_eq!(OutputFormat::ALL.map(|f| f.extension()), ["md", "txt", "json"]);
}
#[test] fn serde_lowercase() {
    #[derive(serde::Serialize, serde::Deserialize)] struct W { f: OutputFormat }
    assert_eq!(toml::to_string(&W { f: OutputFormat::Json }).unwrap().trim(), r#"f = "json""#);
}
```

- [ ] **Step 2: Run** `cargo t format` — Expected: FAIL (module missing).
- [ ] **Step 3: Implement** in `src/format.rs`. Labels are NOT here (they are `i18n` messages).
- [ ] **Step 4: Run** `cargo t format` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(format): output format enum`

---

### Task 3: Internationalisation

**Files:**
- Create: `src/i18n.rs` · Modify: `src/lib.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)] #[serde(rename_all = "lowercase")] pub enum Lang { #[default] En, Fr }` with `pub const ALL: [Lang; 2]` and `pub fn native_name(self) -> &'static str` (`"English"`, `"Français"`).
  - `pub fn lang_from_locale(locale: Option<&str>) -> Lang` and `pub fn detect_lang() -> Lang` (uses `sys_locale::get_locale()`).
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Msg { … }` (list below) and `pub fn t(lang: Lang, msg: Msg) -> &'static str`.
  - Formatting helpers: `pub fn up_to_files(lang: Lang, n: usize) -> String`, `pub fn ignored_summary(lang: Lang, not_pdf: usize, duplicates: usize, over_limit: usize) -> String`, `pub fn tour_counter(lang: Lang, step: usize, total: usize) -> String`, `pub fn lit_found(lang: Lang, version: &str) -> String`.

`Msg` keys and their English text (French written natively by the implementer):

| Key | English |
|---|---|
| AppTitle | OCRia-nano |
| FormatLabel / DestinationLabel | Format / Destination |
| FormatMarkdown / FormatText / FormatJson | Markdown / Text / JSON |
| DropTitle | Drop PDFs here or click to browse |
| StateWaiting / StateConverting / StateDone / StateFailed | Waiting / Converting… / Done / Failed |
| ShowDetails / OpenFolder / ClearFinished | Details / Open folder / Clear finished |
| MenuSettings / MenuHelp / MenuDemo | Settings / Help / Show demo |
| EngineChecking | Checking LiteParse… |
| LitMissingTitle / LitMissingBody | LiteParse (`lit`) was not found / Install it with `cargo install liteparse`, or set its path in the settings. |
| LitNotLiteParse | The `lit` found on this computer is not LiteParse (it may be LLVM's test tool). Set the LiteParse path in the settings. |
| ModelMissingTitle / ModelMissingBody | The OCRia-nano model is not installed / It is downloaded once (about 60 MB) and then works offline. |
| ModelIncomplete | The OCRia-nano model is incomplete. Install it again. |
| InstallModel / Installing / InstallFailed / Retry | Install the OCRia-nano model / Installing OCRia-nano… / Installation failed / Retry |
| ErrDestinationMissing / ErrSpawn / ErrExit / ErrMissingOutput | The destination folder does not exist. / LiteParse could not be started. / LiteParse reported an error. / LiteParse finished without writing the output file. |
| ErrorDetailsHeading | Details from LiteParse |
| SettingsTitle | Settings |
| SetParallelism / SetMaxFiles / SetOcrLanguage | Parallel conversions / Maximum PDFs at once / OCR language |
| SetTargetPages / SetTargetPagesHint | Pages to convert / Empty = all pages. Example: 1-5,10 |
| SetPassword / SetPasswordHint | PDF password / Kept in memory only, never saved. |
| SetLitPath / SetLitPathAuto / Browse | LiteParse executable / Automatic (PATH) / Browse… |
| SetLanguage / EngineStatus / ModelInstalled | Language / Engine / OCRia-nano model installed |
| InvalidValue / Close | Invalid value / Close |
| HelpTitle / HelpFullGuide | Help / Read the full user guide |
| HelpHowTitle / HelpHowBody | How it works / (2–4 sentences: drop PDFs, pick format and destination, files are converted locally, two at a time by default) |
| HelpInstallTitle / HelpInstallBody | Installing LiteParse and the model / (`cargo install liteparse`, then *Install the OCRia-nano model* button or `lit models pull ocria-nano`) |
| HelpFormatsTitle / HelpFormatsBody | Output formats / (Markdown = structured text with headings and tables; Text = plain text; JSON = text with positions) |
| HelpSettingsTitle / HelpSettingsBody | Settings explained / (one line per setting of spec §6) |
| HelpTroubleTitle / HelpTroubleBody | Troubleshooting / (lit not found, model missing, password-protected PDF → set password, conversion failed → open details) |
| TourDropZone | Drop your PDFs here, or click to browse. |
| TourFormat | Choose Markdown, Text or JSON. |
| TourDestination | Pick the folder where results are written. |
| TourMenu | Settings, help and this tour live here. |
| TourBack / TourNext / TourSkip / TourFinish | Back / Next / Skip / Finish |

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn french_locales_map_to_fr() {
    for l in ["fr", "fr-FR", "fr_CA", "FR-be"] { assert_eq!(lang_from_locale(Some(l)), Lang::Fr, "{l}"); }
}
#[test] fn other_locales_map_to_en() {
    for l in [Some("en-US"), Some("de-DE"), Some("frisian"), Some(""), None] { assert_eq!(lang_from_locale(l), Lang::En, "{l:?}"); }
}
#[test] fn messages_differ_between_languages() {
    assert_eq!(t(Lang::En, Msg::MenuSettings), "Settings");
    assert_eq!(t(Lang::Fr, Msg::MenuSettings), "Réglages");
}
#[test] fn up_to_files_counts() {
    assert_eq!(up_to_files(Lang::En, 10), "up to 10 files at once");
    assert_eq!(up_to_files(Lang::Fr, 10), "jusqu'à 10 fichiers à la fois");
}
#[test] fn ignored_summary_lists_only_non_zero_reasons() {
    assert_eq!(ignored_summary(Lang::En, 2, 0, 1), "3 files ignored: 2 not PDF, 1 over the limit");
    assert_eq!(ignored_summary(Lang::En, 0, 1, 0), "1 file ignored: 1 already in the list");
}
#[test] fn tour_counter_format() { assert_eq!(tour_counter(Lang::En, 2, 4), "2 / 4"); }
```

  `lang_from_locale` matches `fr` exactly or `fr` followed by `-`/`_`, case-insensitive (so `frisian` is English).
- [ ] **Step 2: Run** `cargo t i18n` — Expected: FAIL.
- [ ] **Step 3: Implement.** `t` must force both translations per key at compile time:

```rust
pub fn t(lang: Lang, msg: Msg) -> &'static str {
    let (en, fr) = match msg { Msg::AppTitle => ("OCRia-nano", "OCRia-nano"), /* every key */ };
    match lang { Lang::En => en, Lang::Fr => fr }
}
```

  French plural/wording mirrors English (`"3 fichiers ignorés : 2 non PDF, 1 au-delà de la limite"`, French typography: space before `:`).
- [ ] **Step 4: Run** `cargo t i18n` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(i18n): bilingual message catalogue and locale detection`

---

### Task 4: Settings

**Files:**
- Create: `src/settings.rs` · Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `OutputFormat` (Task 2), `Lang`, `detect_lang` (Task 3).
- Produces:

```rust
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub output_format: OutputFormat,
    pub destination: PathBuf,
    pub parallelism: usize,
    pub max_files: usize,
    pub ocr_language: String,
    pub target_pages: String,
    #[serde(skip)] pub password: String,
    pub lit_path: Option<PathBuf>,
    pub language: Lang,
    pub demo_tour_seen: bool,
}
pub const PARALLELISM_RANGE: RangeInclusive<usize> = 1..=16;
pub const MAX_FILES_RANGE: RangeInclusive<usize> = 1..=500;
impl Default for Settings  // destination: UserDirs document_dir, else home_dir, else "."; language: detect_lang()
impl Settings {
    pub fn sanitized(self) -> Self;
    pub fn load_from(path: &Path) -> Settings;            // never fails
    pub fn save_to(&self, path: &Path) -> std::io::Result<()>; // creates parent dirs
    pub fn default_path() -> Option<PathBuf>;
}
pub fn is_valid_ocr_language(s: &str) -> bool;
pub fn is_valid_target_pages(s: &str) -> bool;
```

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn defaults_match_spec() {
    let s = Settings::default();
    assert_eq!((s.output_format, s.parallelism, s.max_files), (OutputFormat::Markdown, 2, 10));
    assert_eq!((s.ocr_language.as_str(), s.target_pages.as_str(), s.password.as_str()), ("eng", "", ""));
    assert_eq!((s.lit_path, s.demo_tour_seen), (None, false));
}
#[test] fn sanitized_clamps_and_repairs() {
    let s = Settings { parallelism: 0, max_files: 99_999, ocr_language: "EN G".into(), target_pages: "1-".into(), ..Settings::default() }.sanitized();
    assert_eq!((s.parallelism, s.max_files, s.ocr_language.as_str(), s.target_pages.as_str()), (1, 500, "eng", ""));
}
#[test] fn target_pages_validation() {
    for ok in ["", "1", "1-5", "1-5,10,15-20"] { assert!(is_valid_target_pages(ok), "{ok}"); }
    for bad in ["1-", "-3", "a", "1,,2", "1 - 2", ","] { assert!(!is_valid_target_pages(bad), "{bad}"); }
}
#[test] fn ocr_language_validation() {
    for ok in ["eng", "fra+eng", "chi_sim"] { assert!(is_valid_ocr_language(ok)); }
    for bad in ["", "ENG", "en g", "fr;rm"] { assert!(!is_valid_ocr_language(bad)); }
}
#[test] fn round_trip_without_password() { /* tempdir; password "secret"; save_to; file text lacks "secret"; load_from == original with password "" */ }
#[test] fn missing_file_gives_defaults() { /* load_from(nonexistent) == Settings::default() */ }
#[test] fn garbage_file_gives_defaults() { /* write [0xff, 0xfe, b'=', ...] ; load_from == default */ }
#[test] fn unknown_language_and_out_of_range_values_are_repaired() {
    // file: "parallelism = 0\nmax_files = 99999\nlanguage = \"de\"\n"
    // → parallelism 1, max_files 500, language == Settings::default().language (whole-file fallback is NOT acceptable: parallelism must be 1, not 2)
}
```

  The last test pins the behaviour: an invalid `language` value must not discard the other fields. Implement by deserialising into a `toml::Table` first and parsing each field independently (`serde` per field with fallback to the default), then `sanitized()`.
- [ ] **Step 2: Run** `cargo t settings` — Expected: FAIL.
- [ ] **Step 3: Implement.** Load errors are logged with `log::warn!`.
- [ ] **Step 4: Run** `cargo t settings` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(settings): persisted, validated settings`

---

### Task 5: Intake and output paths

**Files:**
- Create: `src/intake.rs`, `src/output_path.rs` · Modify: `src/lib.rs`

**Interfaces:**
- Produces:

```rust
// intake.rs
#[derive(Debug, PartialEq, Eq)] pub enum Rejection { NotPdf(PathBuf), Duplicate(PathBuf), OverLimit(PathBuf) }
#[derive(Debug, Default, PartialEq, Eq)] pub struct IntakeResult { pub accepted: Vec<PathBuf>, pub rejected: Vec<Rejection> }
impl IntakeResult { pub fn counts(&self) -> (usize, usize, usize) /* not_pdf, duplicates, over_limit */ }
pub fn intake(paths: &[PathBuf], active: &[PathBuf], max_files: usize) -> IntakeResult;

// output_path.rs
pub fn next_free_path(dir: &Path, stem: &OsStr, ext: &str, is_taken: impl Fn(&Path) -> bool) -> PathBuf;
```

  `intake`: a path is a PDF iff it is not a directory and its extension equals `pdf` ignoring ASCII case. Duplicates compare `fs::canonicalize` (falling back to the raw path) against `active` and earlier accepted paths of the same call. Capacity = `max_files.saturating_sub(active.len())`; accepted keep input order; returned paths are the canonical ones.
  `next_free_path`: candidate `<stem>.<ext>`, then `<stem> (n).<ext>` for n = 1, 2, … until `!is_taken`. Builds names with `OsString` (no lossy conversion).

- [ ] **Step 1: Failing tests** (tempdir with real files):

```rust
#[test] fn keeps_pdfs_any_case_rejects_others() { /* a.pdf, B.PDF, c.txt, folder "d.pdf/" , "noext" → accepted [a,B]; rejected NotPdf×3 */ }
#[test] fn rejects_duplicates_of_active_and_within_batch() { /* active [a.pdf]; input [a.pdf, b.pdf, b.pdf] → accepted [b]; Duplicate×2 */ }
#[test] fn limit_counts_active_jobs_and_keeps_order() { /* max 3, active 1, input [p1..p4] → accepted [p1,p2]; OverLimit [p3,p4] */ }
#[test] fn counts_by_reason() { /* counts() == (1, 1, 2) for a crafted result */ }
#[test] fn first_free_name_is_plain() { assert_eq!(next_free_path(dir, OsStr::new("report"), "md", |_| false), dir.join("report.md")); }
#[test] fn numbered_suffix_when_taken() { /* taken = {report.md, report (1).md} → "report (2).md" */ }
#[test] fn keeps_unicode_and_parentheses() { /* stem "Relevé été 2026 (copie)" → "Relevé été 2026 (copie).md" */ }
```

- [ ] **Step 2: Run** `cargo t intake output_path` — Expected: FAIL.
- [ ] **Step 3: Implement** both modules.
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5: Commit** `feat: PDF intake rules and collision-free output paths`

---

### Task 6: Engine core and `lit` converter

**Files:**
- Create: `src/engine/mod.rs`, `src/engine/process.rs`, `src/engine/lit.rs`, `src/bin/fake_lit.rs`, `tests/support/mod.rs`, `tests/lit_converter.rs` · Modify: `src/lib.rs`, `Cargo.toml` (`[[bin]] name = "fake-lit" path = "src/bin/fake_lit.rs" required-features = ["fake-lit"]`)

**Interfaces:**
- Consumes: `OutputFormat` (Task 2).
- Produces:

```rust
// engine/mod.rs
#[derive(Clone, Debug, Default)] pub struct CancelToken(Arc<AtomicBool>);
impl CancelToken { pub fn new() -> Self; pub fn cancel(&self); pub fn is_cancelled(&self) -> bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionRequest { pub input: PathBuf, pub output: PathBuf, pub format: OutputFormat,
    pub ocr_language: String, pub target_pages: Option<String>, pub password: Option<String> }
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConversionError {
    #[error("cancelled")] Cancelled,
    #[error("could not start lit: {0}")] Spawn(String),
    #[error("lit exited with {code:?}")] Failed { code: Option<i32>, stderr_tail: String },
    #[error("lit wrote no output")] MissingOutput,
}
pub trait Converter: Send + Sync {
    fn convert(&self, req: &ConversionRequest, cancel: &CancelToken) -> Result<(), ConversionError>;
}
// engine/process.rs
pub struct ProcessOutcome { pub code: Option<i32>, pub success: bool, pub stdout: String, pub stderr_tail: Vec<String>, pub cancelled: bool }
pub const STDERR_TAIL_LINES: usize = 20;
pub fn run_cancellable(cmd: Command, cancel: &CancelToken, on_stderr_line: impl FnMut(&str)) -> std::io::Result<ProcessOutcome>;
// engine/lit.rs
pub fn build_args(req: &ConversionRequest) -> Vec<OsString>;
pub struct LitConverter { program: PathBuf }
impl LitConverter { pub fn new(program: PathBuf) -> Self }
impl Converter for LitConverter
```

  `run_cancellable`: stdin null, stdout/stderr piped, spawned with `command_group::CommandGroup::group_spawn`; stdout and stderr read on two threads (stderr line by line → callback + ring buffer of 20); main loop `try_wait` every 50 ms, on `cancel.is_cancelled()` kills the group and waits. `LitConverter::convert`: run; cancelled → delete output if present, `Cancelled`; spawn error → `Spawn`; non-success → delete output, `Failed{code, stderr_tail: lines.join("\n")}`; success but output missing → `MissingOutput`.

**fake-lit** (`src/bin/fake_lit.rs`, test-only; reads optional `fake_lit.conf` next to `current_exe()`, lines `key=value`):
- `--help`: conf `help=llvm` → prints `lit - LLVM Integrated Tester`; else prints `OSS document parsing tool (supports PDF, DOCX, XLSX, images, and more)`.
- `--version` → `lit 2.26.0`.
- `models list`: conf `models=installed` (default) → `ocria-nano@1.5.2  55.0 MB  /models`; `incomplete` → same line + `  (incomplete: pull again)`; `missing` → `No model packages installed (try \`lit models pull ocria-nano\`).`
- `models pull ocria-nano`: prints `Downloading det.onnx`, `Downloading rec.onnx`, `Installing ONNX Runtime` to stderr; conf `pull=fail` → stderr `error: network unreachable`, exit 1; else rewrites conf with `models=installed`, exit 0.
- `parse <input> … -o <out>`: by input file content (trimmed): `FAIL` → 25 stderr lines `line 1`…`line 25`, exit 2; `SLEEP` → write `partial` to out, sleep 30 s, exit 0; `NOOUT` → exit 0; anything else → write every argument after `parse`, one per line, to out, exit 0.
- `tests/support/mod.rs`: `pub fn fake_lit_in(dir: &Path, conf: &str) -> PathBuf` copies `env!("CARGO_BIN_EXE_fake-lit")` into `dir` (keeping `.exe` on Windows), writes `fake_lit.conf`, returns the copy. `tests/lit_converter.rs` starts with `#![cfg(feature = "fake-lit")]`.

- [ ] **Step 1: Failing unit tests** (`engine/lit.rs`):

```rust
#[test] fn minimal_args() {
    let r = req("in.pdf", "out.md", OutputFormat::Markdown, None, None);
    assert_eq!(build_args(&r), os(["parse","in.pdf","--format","markdown","-o","out.md","--ocr-backend","ocria-nano","--ocr-language","eng","--max-pages","100000","--image-mode","off","-q"]));
}
#[test] fn optional_args_in_order() {
    let r = req("in.pdf", "out.json", OutputFormat::Json, Some("1-5,10"), Some("p@ss word"));
    assert_eq!(build_args(&r)[9..], os(["eng","--max-pages","100000","--target-pages","1-5,10","--password=p@ss word","-q"])[..]);
}
#[test] fn empty_optionals_are_omitted() { /* Some("") for both → same as minimal */ }
#[test] fn cancel_token_is_shared() { let a = CancelToken::new(); let b = a.clone(); b.cancel(); assert!(a.is_cancelled()); }
```

- [ ] **Step 2: Failing integration tests** (`tests/lit_converter.rs`, each in its own tempdir):

```rust
#[test] fn converts_and_passes_unicode_paths() { /* input "Relevé été 2026 (copie).pdf" containing "OK"; output file lists the args; its line 1 == input path, contains "ocria-nano" */ }
#[test] fn failure_keeps_last_20_stderr_lines_and_removes_output() { /* "FAIL" → Err(Failed{code: Some(2), stderr_tail}) ; stderr_tail starts "line 6", ends "line 25"; output absent */ }
#[test] fn missing_output_is_an_error() { /* "NOOUT" → Err(MissingOutput) */ }
#[test] fn spawn_error_for_missing_program() { /* LitConverter::new("/nope/lit") → Err(Spawn(_)) */ }
#[test] fn cancel_kills_quickly_and_removes_partial_output() { /* "SLEEP"; cancel from another thread after 300 ms; returns Err(Cancelled) in < 2 s; output absent */ }
```

- [ ] **Step 3: Run** `cargo t` — Expected: FAIL (types missing).
- [ ] **Step 4: Implement** `engine/mod.rs`, `engine/process.rs`, `engine/lit.rs`, `src/bin/fake_lit.rs`, `tests/support/mod.rs`.
- [ ] **Step 5: Run** `cargo t` — Expected: PASS on Linux; CI must pass on Windows too.
- [ ] **Step 6: Commit** `feat(engine): lit converter with cancellable process groups`

---

### Task 7: Engine setup (detect `lit`, model status, model install)

**Files:**
- Create: `src/engine/setup.rs`, `tests/setup.rs` · Modify: `src/engine/mod.rs`

**Interfaces:**
- Consumes: `run_cancellable`, `CancelToken` (Task 6); `tests/support::fake_lit_in`.
- Produces:

```rust
#[derive(Clone, Debug, PartialEq, Eq)] pub enum LitStatus { NotFound, NotLiteParse(PathBuf), Found { program: PathBuf, version: String } }
#[derive(Clone, Debug, PartialEq, Eq)] pub enum ModelStatus { Installed { version: String }, Incomplete, Missing }
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)] #[error("{message}")] pub struct PullError { pub message: String }
pub fn resolve_lit(configured: Option<&Path>) -> Option<PathBuf>;   // configured path if it is a file, else `which::which("lit")`
pub fn probe_lit(program: &Path) -> LitStatus;                       // `--help` marker, then `--version` ("lit 2.26.0" → "2.26.0")
pub fn parse_models_list(stdout: &str) -> ModelStatus;               // pure
pub fn model_status(program: &Path) -> ModelStatus;                  // runs `models list`; any error → Missing
pub fn pull_model(program: &Path, cancel: &CancelToken, on_line: impl FnMut(&str)) -> Result<(), PullError>;
```

  `pull_model` runs `models pull ocria-nano`; failure message = stderr tail joined; cancelled → `PullError { message: "cancelled" }`.

- [ ] **Step 1: Failing unit tests** for `parse_models_list`:

```rust
assert_eq!(parse_models_list("ocria-nano@1.5.2  55.0 MB  /m"), ModelStatus::Installed { version: "1.5.2".into() });
assert_eq!(parse_models_list("ocria-nano@1.5.2  55.0 MB  /m  (incomplete: pull again)"), ModelStatus::Incomplete);
assert_eq!(parse_models_list("No model packages installed (try `lit models pull ocria-nano`)."), ModelStatus::Missing);
assert_eq!(parse_models_list(""), ModelStatus::Missing);
```

- [ ] **Step 2: Failing integration tests** (`tests/setup.rs`, `#![cfg(feature = "fake-lit")]`): probe → `Found{version: "2.26.0"}`; conf `help=llvm` → `NotLiteParse`; `resolve_lit(Some(nonexistent))` falls back to PATH lookup (assert it does not return the nonexistent path); `model_status` for `missing`/`incomplete`/`installed`; `pull_model` success streams the 3 progress lines to `on_line` and afterwards `model_status == Installed`; `pull=fail` → `Err` whose message contains `network unreachable`.
- [ ] **Step 3: Run** `cargo t setup` — Expected: FAIL.
- [ ] **Step 4: Implement** `src/engine/setup.rs`.
- [ ] **Step 5: Run** `cargo t` — Expected: PASS.
- [ ] **Step 6: Commit** `feat(engine): detect LiteParse and manage the OCRia-nano model`

---

### Task 8: FIFO queue

**Files:**
- Create: `src/queue.rs` · Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `Converter`, `ConversionRequest`, `ConversionError`, `CancelToken` (Task 6); `next_free_path` (Task 5); `OutputFormat`.
- Produces:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)] pub struct JobId(pub u64);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobSpec { pub input: PathBuf, pub destination: PathBuf, pub format: OutputFormat,
    pub ocr_language: String, pub target_pages: Option<String>, pub password: Option<String> }
#[derive(Clone, Debug, PartialEq, Eq)] pub enum JobError { DestinationMissing, Conversion(ConversionError) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobEvent { Started { id: JobId, output: PathBuf }, Succeeded { id: JobId, output: PathBuf }, Failed { id: JobId, error: JobError }, Cancelled { id: JobId } }
pub struct Queue { /* Arc<(Mutex<Inner>, Condvar)> */ }
impl Queue {
    pub fn new(converter: Arc<dyn Converter>, parallelism: usize, notify: Arc<dyn Fn() + Send + Sync>) -> (Queue, std::sync::mpsc::Receiver<JobEvent>);
    pub fn submit(&self, id: JobId, spec: JobSpec);
    pub fn set_parallelism(&self, n: usize);   // clamps to >= 1; applies to next starts
    pub fn shutdown(&self);                    // drop waiting, cancel running, wait until all running threads ended
}
```

  Design: `Inner { waiting: VecDeque<(JobId, JobSpec)>, running: HashMap<JobId, CancelToken>, reserved: HashSet<PathBuf>, parallelism, closed }`. A private `pump()` (called after submit, on job end, on set_parallelism) pops from the front while `running.len() < parallelism`; for each popped job: if `!destination.is_dir()` → send `Failed{DestinationMissing}` and continue; else reserve `next_free_path(dest, stem, ext, |p| p.exists() || reserved.contains(p))`, send `Started`, spawn one thread running the converter; on return release the reservation, remove from `running`, send the outcome event (`Cancelled` for `ConversionError::Cancelled`), call `notify()`, `pump()`. Every sent event is followed by `notify()`.

- [ ] **Step 1: Failing tests** with a `FakeConverter { delay: Duration, fail_inputs: HashSet<PathBuf>, current: AtomicUsize, max_seen: AtomicUsize, started: Mutex<Vec<PathBuf>> }` that writes the output file on success and honours `cancel` (checks every 10 ms):

```rust
#[test] fn starts_in_fifo_order() { /* parallelism 1, 5 jobs → started order == submit order */ }
#[test] fn never_exceeds_parallelism() { /* parallelism 2, 6 jobs × 100 ms → max_seen == 2 */ }
#[test] fn raising_parallelism_applies_to_next_starts() { /* start with 1, 4 jobs × 200 ms, set_parallelism(3) after first Started → max_seen == 3 */ }
#[test] fn failure_does_not_stop_the_queue() { /* job 2 fails → events: 1 Succeeded, 2 Failed(Conversion), 3 Succeeded */ }
#[test] fn missing_destination_fails_only_that_job() { /* job 1 destination deleted after submit-time snapshot → Failed{DestinationMissing}; job 2 Succeeded */ }
#[test] fn same_stem_from_two_folders_gets_distinct_outputs() { /* a/report.pdf, b/report.pdf, parallelism 2 → outputs {report.md, report (1).md} both exist */ }
#[test] fn existing_file_is_never_overwritten() { /* dest already has report.md with "keep" → output report (1).md; report.md still "keep" */ }
#[test] fn shutdown_cancels_running_and_drops_waiting() { /* parallelism 1, 3 jobs × 5 s; shutdown after first Started → returns < 2 s; events: Started(1), Cancelled(1); no event for 2, 3 */ }
#[test] fn notify_called_for_each_event() { /* counter == number of events received */ }
```

- [ ] **Step 2: Run** `cargo t queue` — Expected: FAIL.
- [ ] **Step 3: Implement** `src/queue.rs`.
- [ ] **Step 4: Run** `cargo t queue` 5 times in a row (`for i in 1 2 3 4 5; do cargo t queue || break; done`) — Expected: PASS every time (no flaky timing).
- [ ] **Step 5: Commit** `feat(queue): FIFO queue with live parallelism`

---

### Task 9: Application state

**Files:**
- Create: `src/app_state.rs` · Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `Settings` (4), `intake`, `IntakeResult` (5), `JobId`, `JobSpec`, `JobEvent`, `JobError` (8), `LitStatus`, `ModelStatus` (7).
- Produces:

```rust
#[derive(Clone, Debug, PartialEq, Eq)] pub enum JobState { Waiting, Converting { output: PathBuf }, Done { output: PathBuf }, Failed { error: JobError } }
#[derive(Clone, Debug, PartialEq, Eq)] pub struct JobRow { pub id: JobId, pub input: PathBuf, pub state: JobState }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct IgnoredNotice { pub not_pdf: usize, pub duplicates: usize, pub over_limit: usize }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineStatus { Checking, LitMissing, NotLiteParse, ModelMissing, ModelIncomplete, Installing { last_line: String }, InstallFailed { message: String }, Ready { version: String } }
#[derive(Debug, Default)] pub struct AppState { pub jobs: Vec<JobRow>, pub notice: Option<IgnoredNotice>, pub engine: EngineStatus /* default Checking */, next_id: u64 }
impl AppState {
    pub fn add_files(&mut self, paths: &[PathBuf], settings: &Settings) -> Vec<(JobId, JobSpec)>;
    pub fn apply(&mut self, event: JobEvent);
    pub fn clear_finished(&mut self);
    pub fn has_finished(&self) -> bool;
    pub fn active_inputs(&self) -> Vec<PathBuf>;     // Waiting + Converting
    pub fn can_convert(&self) -> bool;               // engine is Ready
    pub fn set_engine(&mut self, lit: LitStatus, model: ModelStatus);
}
```

  `add_files` returns nothing and sets no rows when `!can_convert()`. It snapshots `settings` into each `JobSpec` (empty `target_pages`/`password` → `None`), sets `notice` to `Some` only when something was rejected (else `None`). `apply(Cancelled)` removes the row. `set_engine` maps: `NotFound`→`LitMissing`, `NotLiteParse`→`NotLiteParse`, `Found` + `Installed`→`Ready{version of lit}`, `Found`+`Missing`→`ModelMissing`, `Found`+`Incomplete`→`ModelIncomplete`.

- [ ] **Step 1: Failing tests:** `add_files` snapshots settings (change settings afterwards, spec unchanged); respects limit using active rows only (3 Done rows + limit 2 → 2 accepted); notice counts; nothing accepted while `engine != Ready`; `apply` transitions Waiting→Converting→Done/Failed; Cancelled removes the row; `clear_finished` keeps Waiting/Converting; `set_engine` mapping table (5 cases).
- [ ] **Step 2: Run** `cargo t app_state` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5: Commit** `feat(state): UI-independent application state`

---

### Task 10: Demo tour model

**Files:**
- Create: `src/tour.rs` · Modify: `src/lib.rs`

**Interfaces:**
- Produces:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum TourStep { DropZone, Format, Destination, Menu }
pub const STEPS: [TourStep; 4] = [TourStep::DropZone, TourStep::Format, TourStep::Destination, TourStep::Menu];
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum TourEvent { Next, Back, Skip }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum TourOutcome { Continue, Finished }
#[derive(Clone, Debug, Default)] pub struct Tour { index: usize }
impl Tour { pub fn step(&self) -> TourStep; pub fn position(&self) -> (usize, usize) /* 1-based, total */; pub fn handle(&mut self, e: TourEvent) -> TourOutcome }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum SimState { Waiting, Converting, Done }
pub const SIM_FILES: [&str; 3] = ["report.pdf", "invoice.pdf", "scan.pdf"];
pub const SIM_CYCLE: Duration = Duration::from_millis(5000);
pub fn simulated_states(elapsed: Duration) -> [SimState; 3];
```

  Timeline within one cycle (`elapsed % SIM_CYCLE`), parallelism 2: file 0 Converting 0–1500 ms then Done; file 1 Converting 0–2500 ms then Done; file 2 Waiting 0–1500 ms, Converting 1500–3500 ms, then Done.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn walks_forward_and_finishes() { let mut t = Tour::default(); for _ in 0..3 { assert_eq!(t.handle(TourEvent::Next), TourOutcome::Continue); } assert_eq!(t.step(), TourStep::Menu); assert_eq!(t.handle(TourEvent::Next), TourOutcome::Finished); }
#[test] fn back_stops_at_first_step() { let mut t = Tour::default(); t.handle(TourEvent::Back); assert_eq!(t.position(), (1, 4)); }
#[test] fn skip_finishes_anywhere() { let mut t = Tour::default(); assert_eq!(t.handle(TourEvent::Skip), TourOutcome::Finished); }
#[test] fn simulation_timeline() {
    use SimState::*; let at = |ms| simulated_states(Duration::from_millis(ms));
    assert_eq!(at(0), [Converting, Converting, Waiting]);
    assert_eq!(at(2000), [Done, Converting, Converting]);
    assert_eq!(at(4000), [Done, Done, Done]);
    assert_eq!(at(5000), at(0));
}
```

- [ ] **Step 2: Run** `cargo t tour` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5: Commit** `feat(tour): demo tour state machine and simulated batch`

---

### Task 11: Main window and wiring

**Files:**
- Create: `src/ui/mod.rs`, `src/ui/drop_zone.rs`, `src/ui/job_list.rs`, `src/ui/engine_banner.rs`, `tests/ui_main.rs` · Modify: `src/main.rs`, `src/lib.rs`

**Interfaces:**
- Consumes: everything above.
- Produces:

```rust
pub enum UiAction { AddFiles(Vec<PathBuf>), BrowseFiles, ChooseDestination, SetFormat(OutputFormat),
    ClearFinished, RevealOutput(PathBuf), InstallModel, OpenSettings, OpenHelp, StartTour,
    Tour(TourEvent), SettingsChanged }
pub struct UiModel { pub state: AppState, pub settings: Settings, pub settings_open: bool, pub help_open: bool,
    pub tour: Option<(Tour, Instant)>, pub highlights: Highlights }
#[derive(Default, Clone, Copy)] pub struct Highlights { pub drop_zone: Option<Rect>, pub format: Option<Rect>, pub destination: Option<Rect>, pub menu: Option<Rect> }
pub fn show(ctx: &egui::Context, model: &mut UiModel) -> Vec<UiAction>;   // draws, records highlight rects, returns actions; no side effects
pub struct OcriaApp { model: UiModel, queue: Queue, events: Receiver<JobEvent>, settings_path: Option<PathBuf>, /* engine-check channel */ }
impl OcriaApp { pub fn new(cc: &eframe::CreationContext) -> Self }
impl eframe::App for OcriaApp   // update(): drain events → state.apply; actions → side effects; on_exit(): cancel a running model pull, queue.shutdown(), save settings
```

  Rules: `show` draws the header (title, ☰ button — menu entries arrive in Task 12, until then the button emits `OpenSettings`), format `ComboBox` (labels from `i18n`), destination button (shortened path, full path as tooltip), the drop zone **or** the engine banner when `!state.can_convert()` (banner per `EngineStatus` with `InstallModel`/`Retry` button), the ignored notice, and the job list (`Waiting` ⏳, `Converting` spinner, `Done` ✓ + output file name + `OpenFolder`, `Failed` ✕ + collapsible details: translated `JobError` + `ErrorDetailsHeading` + stderr tail in monospace; `ClearFinished` when `has_finished()`). Dropped files come from `ctx.input(|i| i.raw.dropped_files)`; hover highlight from `hovered_files`. While `tour.is_some()`, drops are ignored and the list shows the simulated rows instead of real ones. `OcriaApp`: engine check (`resolve_lit` → `probe_lit` → `model_status`) and `pull_model` run on background threads reporting through a channel, with `ctx.request_repaint()`; `BrowseFiles`/`ChooseDestination` use `rfd::FileDialog` (`add_filter("PDF", &["pdf", "PDF"])`, `pick_files`, `pick_folder`); `RevealOutput` → `open::that(parent)`; settings saved after every change; `Queue::new` notify closure calls `ctx.request_repaint()`. `main.rs`: `env_logger::init()`, window 560×640, min 420×480, `eframe::run_native`.

- [ ] **Step 1: Failing kittest tests** (`tests/ui_main.rs`, build a `UiModel` directly, render `show` in an `egui_kittest::Harness`):

```rust
#[test] fn main_screen_shows_core_widgets_in_english() { /* engine Ready; query_by_label: "Drop PDFs here or click to browse", "Markdown", "Destination", "☰" all present */ }
#[test] fn main_screen_in_french() { /* settings.language Fr → "Déposez…" text present (exact FR DropTitle) */ }
#[test] fn engine_banner_replaces_drop_zone_when_model_missing() { /* engine ModelMissing → no drop label; button "Install the OCRia-nano model" present; click → actions contain InstallModel */ }
#[test] fn failed_row_shows_details() { /* one Failed(Conversion(Failed{stderr_tail:"boom"})) row; click "Details" → "boom" visible */ }
#[test] fn clear_finished_only_when_something_finished() { /* only Waiting → no "Clear finished"; add Done → present */ }
```

- [ ] **Step 2: Run** `cargo t ui_main` — Expected: FAIL.
- [ ] **Step 3: Implement** `ui/*` and `OcriaApp`, then `main.rs`.
- [ ] **Step 4: Run** `cargo t` — Expected: PASS. Manual check on a desktop: `cargo run` opens the window; with no `lit` on PATH the banner reads "LiteParse (`lit`) was not found".
- [ ] **Step 5: Commit** `feat(ui): main window, drop zone, job list and engine banner`

---

### Task 12: Menu, settings panel and help window

**Files:**
- Create: `src/ui/menu.rs`, `src/ui/settings_panel.rs`, `src/ui/help.rs`, `tests/ui_menu.rs` · Modify: `src/ui/mod.rs`, `src/i18n.rs` only if a key is missing

**Interfaces:**
- Consumes: `UiModel`, `UiAction` (Task 11).
- Produces: `pub fn show_menu(ui, model) -> Option<UiAction>` (☰ popup with `MenuSettings` → `OpenSettings`, `MenuHelp` → `OpenHelp`, `MenuDemo` → `StartTour`); `pub fn show_settings(ctx, model) -> Vec<UiAction>`; `pub fn show_help(ctx, model)`.

  Settings window (spec §6): `DragValue`s clamped to `PARALLELISM_RANGE`/`MAX_FILES_RANGE`; OCR language and target pages text fields that show `InvalidValue` in red and are only committed to `settings` when valid; password field (`password(true)`); lit path (`SetLitPathAuto` checkbox + `Browse`); language combo using `Lang::native_name`; engine status line (`lit_found`, `ModelInstalled` or the banner text) with `InstallModel` when the model is not ready. Every committed change emits `SettingsChanged`; `OcriaApp` handles it by saving, calling `queue.set_parallelism`, and re-running the engine check when `lit_path` changed. Help window: one collapsing section per `Help*Title/Body` pair, then a hyperlink `HelpFullGuide` → `https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/docs/user-guide.<en|fr>.md`.

- [ ] **Step 1: Failing kittest tests:** clicking ☰ then "Settings" opens a window titled "Settings"; ☰ then "Help" shows "How it works"; ☰ then "Show demo" yields `StartTour`; typing `1-` in "Pages to convert" shows "Invalid value" and leaves `settings.target_pages` unchanged; switching language to Français relabels the menu entry to "Réglages" on the next frame.
- [ ] **Step 2: Run** `cargo t ui_menu` — Expected: FAIL.
- [ ] **Step 3: Implement**; replace Task 11's temporary ☰ behaviour.
- [ ] **Step 4: Run** `cargo t` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(ui): menu, settings panel and help`

---

### Task 13: Tour overlay and first-launch behaviour

**Files:**
- Create: `src/ui/tour_overlay.rs`, `tests/ui_tour.rs` · Modify: `src/ui/mod.rs`

**Interfaces:**
- Consumes: `Tour`, `TourEvent`, `TourOutcome`, `simulated_states`, `SIM_FILES` (Task 10); `Highlights` (Task 11).
- Produces: `pub fn show_tour(ctx, model) -> Option<UiAction>` (emits `Tour(event)`).

  Overlay: a foreground `egui::Area` painting a 60 %-opaque dark layer everywhere except the current step's highlight rect (draw four rects around it) plus a rounded stroke on the rect; callout `Window`-like frame placed below the rect (above if it does not fit) with the step text (`TourDropZone`…`TourMenu`), `tour_counter`, `TourBack` (disabled on step 1), `TourNext` (`TourFinish` on step 4), `TourSkip`. `OcriaApp`: starts the tour on launch when `!settings.demo_tour_seen`, and on `StartTour`; on `Finished` sets `demo_tour_seen = true`, saves, clears `model.tour`. During step 4 the job list shows `SIM_FILES` with `simulated_states(now - started)` and requests a repaint every 100 ms.

- [ ] **Step 1: Failing kittest tests:** a model with a fresh tour shows "Drop your PDFs here, or click to browse." and "1 / 4"; clicking "Next" three times shows "Settings, help and this tour live here." and a "Finish" button; on step 4 the list shows "report.pdf"; "Skip" yields `Tour(Skip)`; with `demo_tour_seen = true` and no tour, none of the tour texts are present.
- [ ] **Step 2: Run** `cargo t ui_tour` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo t` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(ui): guided demo tour with simulated conversion`

---

### Task 14: Bilingual documentation (SEO/GEO)

**Files:**
- Create: `README.fr.md`, `docs/user-guide.en.md`, `docs/user-guide.fr.md`, `docs/technical.en.md`, `docs/technical.fr.md` · Modify: `README.md`

**Interfaces:**
- Consumes: spec §2, §3, §5–§9b; Global Constraints; module map of §8. Facts must match the code on the branch (defaults, flags, paths, file names).

  Required content (spec §9b table) and rules:
  - First line of every file: `English | [Français](<fr file>)` (or the reverse).
  - H1 + first sentence define the tool: EN "OCRia-nano Desktop is a free, local desktop app that converts PDF to Markdown, text or JSON with LlamaIndex OCRia-nano, on Windows and Ubuntu." FR "OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu."
  - README: features list, fact table (platforms, formats, defaults, licences: app `MIT OR Apache-2.0`, LiteParse Apache-2.0, OCRia-nano weights separate Open RAIL-M-based licence — check the model card), install (Rust → `cargo install liteparse` → `lit models pull ocria-nano` or in-app button → app binary from CI artifacts or `cargo install --path .`), quick start, FAQ with ≥ 6 question headings (e.g. "Does OCRia-nano Desktop send my PDFs to the cloud?", "Can I convert several PDFs at once?", "Which output format should I choose?", "Why does the app say `lit` is not LiteParse?", "Is OCRia-nano free for commercial use?", "How do I convert a password-protected PDF?"), links to both guides.
  - User guide: install, first launch and the tour, converting, formats, settings table (spec §6), troubleshooting, FAQ; note that the password is passed to `lit` on its command line (visible to other local users' process lists).
  - Technical guide: architecture diagram (ASCII or Mermaid), module map, `lit` integration and verified flags, queue design (thread per job, reservation set), i18n design, building on Windows/Ubuntu (Ubuntu apt packages from Task 1), testing (`cargo t`, fake-lit, the real-lit test with `cargo test -- --ignored`), CI, release, contributing (TDD, fmt, clippy).
  - No marketing fluff, descriptive link texts, French written natively.

- [ ] **Step 1: Writer agent** drafts the six files, applying the `unslop` skill to English text.
- [ ] **Step 2: Verify facts:** `grep -n` every default, flag and path cited against `src/` (`settings.rs`, `engine/lit.rs`, `engine/setup.rs`); list mismatches; fix.
- [ ] **Step 3: French reviewer agent** reviews the three FR files for native quality and the §9b rules; apply fixes.
- [ ] **Step 4: Check links:** every relative link resolves (`ls` each target).
- [ ] **Step 5: Commit** `docs: bilingual README, user guide and technical guide`

---

### Task 15: Final verification

**Files:**
- Create: `tests/real_lit.rs`, `tests/fixtures/sample.pdf`

- [ ] **Step 1: Write** `tests/real_lit.rs` with one `#[ignore]` test: if `resolve_lit(None)` finds LiteParse with the model installed, convert `tests/fixtures/sample.pdf` (a minimal hand-written one-page PDF whose text object draws "Hello OCRia" in Helvetica, committed as a fixture) to Markdown and assert the output contains `Hello`; otherwise print the reason and return.
- [ ] **Step 2: Run** `cargo test -- --ignored` locally — Expected: PASS (the real-lit test skips when `lit` is absent, as in this environment; record that in the PR).
- [ ] **Step 3: Run** `cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo t && cargo build --release` — Expected: all PASS.
- [ ] **Step 4: Push** and confirm CI is green on `ubuntu-latest` and `windows-latest`.
- [ ] **Step 5: Whole-branch review** by a fresh reviewer agent against the spec (all §2 goals, §7 rules, Review Focus items); fix findings TDD-style.
- [ ] **Step 6: Commit** `test: optional end-to-end test with real LiteParse`

---

### Hardening pass (after Task 15)

Small fixes found by the final review, each test-first where it changes behaviour:

- `#![forbid(unsafe_code)]` also in `src/main.rs` (the X11 hook needs no `unsafe`).
- CI: top-level `permissions: contents: read`, `if-no-files-found: error` on both uploads, and no `libgtk-3-dev` (`rfd` 0.18 uses the xdg-portal backend with a `zenity` runtime fallback; `Cargo.lock` has no GTK crate).
- Termination signals (Unix only): `src/signals.rs` turns SIGTERM, SIGINT and SIGHUP into a flag (`signal-hook`, no `unsafe`) plus a `request_repaint()`; `OcriaApp::update` sends `ViewportCommand::Close`, so `on_exit` runs `queue.shutdown()`. Windows needs nothing: its Job Objects are created with kill-on-close.
- `lit parse` always gets `--max-pages 100000` (its default of 1000 pages truncated longer PDFs without any error).
- Markdown output gets `--image-mode off`: the default placeholder links (`![](img_p1_1.png)`) point to files that are never written. Text and JSON get no such flag.
- Documentation: minimum Rust version 1.95 stated wherever a version appears, one real-lit test command everywhere (`cargo test -- --ignored`), FAQ entries for long PDFs and images (EN and FR), the Ubuntu file pickers note.
