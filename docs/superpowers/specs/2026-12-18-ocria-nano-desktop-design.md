# OCRia-nano Desktop — Design

Date: 2026-12-18
Status: draft, awaiting approval (builder check done)

## 1. Intent

A small local desktop application, for **Windows and Ubuntu**, that turns PDF
files into Markdown (or plain text, or JSON) using LlamaIndex's
**OCRia-nano** model. OCRia-nano is an 8–32M-parameter OCR/layout pipeline
that runs on a CPU; it only runs inside **LiteParse**, LlamaIndex's
open-source local parser, which ships a `lit` command-line tool.

The app is a friendly front end on top of `lit`: drop PDFs, pick where the
results go, get the files. Everything stays on the user's machine.

## 2. Goals, non-goals, anti-goals

**Goals**

- Add one or many PDFs by drag and drop or through a file picker.
- Choose the output format from a dropdown: **Markdown (default)**, Text, JSON.
- Choose the destination folder for generated files.
- Process files in **FIFO** order with **2 parallel conversions** by default.
- Accept at most **10 PDFs at once** by default.
- Parallelism and the file limit are adjustable in the settings.
- One button opens the settings. Nothing else on the main screen.
- Runs on Windows 10/11 (x86_64) and Ubuntu 22.04+ (x86_64).

**Non-goals**

- Re-implementing OCRia-nano inference in Rust (approach C, rejected).
- Embedding the `liteparse` crate (approach B, possible later swap).
- Office formats (DOCX/XLSX/PPTX), images, URLs as input.
- Previewing or editing the output.
- macOS support (not prevented, not tested).
- Installers (MSI/.deb). Release binaries only, for now.

**Anti-goals** (would make it a failure even if it "works")

- A cluttered screen: more than the drop zone, format dropdown, destination
  picker, file list and the settings button.
- Silently overwriting an existing file.
- Sending any document or data over the network during conversion.
- The UI freezing while conversions run.
- Orphan `lit` processes left running after the app is closed.

## 3. Constraints

- Language: Rust (stable, edition 2024). Code and comments in English.
- GUI: **egui / eframe** (decided by the user). Native file dialogs via `rfd`.
- Conversion engine: the external `lit` CLI (decided, approach A).
- Process: TDD (red → green → refactor), DRY, KISS, `cargo fmt`,
  `cargo clippy -- -D warnings`, CI on Ubuntu and Windows.
- `lit` facts, verified by reading the LiteParse 2.26.0 source
  (`src/main.rs`, `src/models.rs` of the `liteparse` crate):
  - `lit` is a **native Rust binary** (`[[bin]] name = "lit"`), installed with
    `cargo install liteparse`. npm and pip also ship a `lit` launcher.
    `lit --help` starts with "OSS document parsing tool"; this is how the app
    tells it apart from LLVM's unrelated `lit` test runner on Ubuntu.
  - `lit parse <file> --format <markdown|text|json> -o <file>`: `-o` is one
    output **file**; `lit` writes it once, at the end, with `std::fs::write`.
    Markdown images are emitted as placeholder links only; no extra files are
    written unless `--extract-images` is passed (the app never passes it).
  - Flags used by the app: `--ocr-backend ocria-nano`, `--ocr-language <code>`,
    `--target-pages "<ranges>"`, `--password <pwd>`, `-q`.
  - `lit models pull ocria-nano` downloads the model from `huggingface.co` and
    ONNX Runtime from `github.com`/`api.nuget.org`; progress and a licence
    notice go to stderr. `lit models list` prints
    `ocria-nano@<version>  <size> MB  <dir>` (suffixed `(incomplete: pull again)`
    when broken) or `No model packages installed ...`.
  - `lit parse` never downloads a model, and lit disables ONNX Runtime
    telemetry.
- OCRia-nano model weights are licensed separately from LiteParse
  (Open RAIL-M-based, commercial threshold reported around $2M). The app does
  not ship the weights; `lit` downloads them. The README states this.

## 4. Approaches

| | Approach | Trade-off | Decision |
|---|---|---|---|
| **A** | Call the `lit` CLI as a child process | Simple, testable with a fake engine, follows LiteParse updates. Needs `lit` installed. | **Chosen** |
| B | Link the `liteparse` crate | Single binary, but heavy native build (PDFium, ONNX Runtime, Tesseract) and unverified API. | Rejected for now; isolated behind a trait so it can replace A later. |
| C | Run the ONNX models ourselves | Large effort, duplicates LiteParse. | Rejected |

## 5. User experience

```
┌──────────────────────────────────────────────┐
│  OCRia-nano                              [⚙] │
│                                              │
│  Format [Markdown ▾]   Destination [📁 …/out]│
│                                              │
│  ┌ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┐  │
│     ⇪  Drop PDFs here or click to browse      │
│  │        up to 10 files at once         │   │
│  └ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┘  │
│                                              │
│  report.pdf      ✓ Done        report.md  📂 │
│  invoice.pdf     ⟳ Converting…               │
│  scan.pdf        ⏳ Waiting                   │
│  broken.pdf      ✕ Failed  (details ▸)        │
└──────────────────────────────────────────────┘
```

- **Drop zone**: dashed rounded rectangle, highlighted while files hover over
  the window. Clicking it opens a multi-select PDF file picker.
- **Format dropdown**: Markdown (default), Text, JSON. The choice applies to
  files added afterwards and is remembered between sessions.
- **Destination**: button showing the current folder; opens a folder picker.
  Remembered between sessions. First launch default: the user's Documents
  folder (falls back to the home folder).
- **File list**: one row per file with its state: Waiting, Converting, Done
  (with a button opening the containing folder), Failed (expandable error
  text, from `lit`'s stderr). A "Clear finished" link appears when at least
  one row is finished.
- **Settings button (⚙)**: opens the settings panel (§6).
- **Conversions start immediately** when files are added. No "Start" button.
- **Snapshot at add time.** Format, destination, OCR language, target pages
  and password are captured into each job when it is added. Changing them
  later only affects files added afterwards. Parallelism is the only setting
  read live by the queue.
- **When `lit` or the model is missing**: the drop zone is replaced by a short
  message and an action ("Install the OCRia-nano model" runs
  `lit models pull ocria-nano`; if `lit` itself is missing, the message
  explains how to install it: `cargo install liteparse`, and links to the
  LiteParse README).
- **While the model installs**: the drop zone shows "Installing OCRia-nano…"
  with the last progress line from `lit`'s stderr. No cancel button; the
  pull is killed if the app closes. On success the drop zone comes back; on
  failure the error text is shown with a "Retry" action.

## 6. Settings

| Setting | Default | Validation | Persisted |
|---|---|---|---|
| Output format | Markdown | enum | yes |
| Destination folder | Documents dir | must exist & be a folder at conversion time | yes |
| Parallel conversions | 2 | 1–16 | yes |
| Max PDFs at once | 10 | 1–500 | yes |
| OCR language | `eng` | non-empty, `[a-z_+]+` | yes |
| Target pages | empty (= all) | `^\d+(-\d+)?(,\d+(-\d+)?)*$` or empty | yes |
| PDF password | empty | free text | **no** (memory only) |
| `lit` executable | empty (= find `lit` on `PATH`) | file exists if set | yes |

- Stored as TOML in the OS config dir (`directories` crate):
  `~/.config/ocria-nano-desktop/settings.toml` on Ubuntu,
  `%APPDATA%\ocria-nano-desktop\settings.toml` on Windows.
- A missing or unreadable file loads defaults (logged, never crashes).
  Out-of-range values are clamped to the valid range on load.
- The settings panel also shows the engine status: `lit` found (version) or
  not, model installed or not, with the "Install model" action.
- Changing parallelism takes effect for the next job that starts; running
  jobs are not interrupted.

## 7. Behaviour rules

1. **Intake.** From dropped or picked paths: keep files whose extension is
   `.pdf` (case-insensitive), ignore folders, drop duplicates (same canonical
   path already waiting or running). Rejected items are reported in a short
   transient notice ("2 files ignored: not PDFs").
2. **Limit.** "At once" means *waiting + running* jobs. When adding would
   exceed the limit, accept files in their given order up to the limit and
   report how many were refused. Finished rows do not count.
3. **Order.** Jobs start strictly in the order they were accepted (FIFO).
4. **Concurrency.** At most `parallelism` `lit` processes at any time.
5. **Output name.** `<destination>/<pdf stem>.<ext>` with `ext` = `md`,
   `txt` or `json`. If the file exists, use `<stem> (1).<ext>`,
   `<stem> (2).<ext>`, … Never overwrite. The name is reserved when the job
   starts, so two parallel jobs never pick the same name.
6. **Failure.** Non-zero exit, spawn error, or a missing output file marks
   the job Failed with the stderr tail (last 20 lines). Other jobs continue.
   A partially written output file of a failed job is deleted.
7. **Exit.** Closing the window kills running `lit` processes and deletes
   their partial outputs. Waiting jobs are dropped.
8. **Privacy.** Conversions never touch the network: the app makes no
   network calls and always passes `--ocr-backend ocria-nano`, which works
   offline once the model is installed. Conversions are blocked until
   `lit models list` reports a complete `ocria-nano`. Only
   `lit models pull` (explicit user action) downloads anything.
9. **Process tree.** Every child (`lit parse`, `lit models pull`) is spawned
   so that killing it kills its whole process tree (a pip/npm launcher may
   start a second process): a process group on Linux, a Job Object on
   Windows (e.g. the `command-group` crate). Normal close and cancellation
   are guaranteed; a crash of the app itself is best effort.

## 8. Architecture

One Cargo package, a library crate plus a thin binary:

```
src/
  main.rs          eframe bootstrap only
  lib.rs
  format.rs        OutputFormat: label, CLI value, file extension
  settings.rs      Settings struct, defaults, validation/clamping, TOML load/save
  intake.rs        filter + dedupe + limit → (accepted, rejected)
  output_path.rs   unique destination path resolution
  engine/
    mod.rs         Converter trait, ConversionRequest, ConversionError
    lit.rs         LitConverter: builds args, spawns `lit`, maps errors
    setup.rs       detect `lit`, check/pull the model
  queue.rs         FIFO job queue + bounded worker pool, emits JobEvents
  app_state.rs     UI-independent state: jobs, notices, reducers for events
  ui/
    mod.rs         eframe::App impl, wires state ↔ widgets
    drop_zone.rs
    job_list.rs
    settings_panel.rs
```

Key seams:

- `trait Converter: Send + Sync { fn convert(&self, req: &ConversionRequest, cancel: &CancelToken) -> Result<(), ConversionError>; }`
  The queue only knows this trait. Tests use a fake converter (configurable
  delay/result, records concurrency); production uses `LitConverter`.
- `fn build_args(req: &ConversionRequest, s: &Settings) -> Vec<OsString>` is
  pure and unit-tested; `LitConverter` only spawns and waits.
- The queue runs on background threads and reports `JobEvent`s
  (`Started`, `Succeeded{output}`, `Failed{message}`) through a channel;
  the UI drains the channel each frame and calls `ctx.request_repaint()`
  from the worker side so updates appear without user input.
- `AppState` holds everything the screen shows and is updated by pure
  functions, so UI behaviour is tested without a window.

Dependencies (all permissive licences): `eframe`/`egui`, `rfd`, `serde`,
`toml`, `directories`, `thiserror`, `log` + `env_logger`, `open` (reveal
folder); dev: `tempfile`.

## 9. Testing strategy

- **Unit (TDD, most of the code):** format, settings (defaults, clamping,
  round-trip, corrupt file), intake, output_path, build_args, app_state
  reducers.
- **Queue:** fake converter proves FIFO start order, the concurrency cap,
  failure isolation, cancellation, and live parallelism change.
- **LitConverter integration:** a fake `lit` test executable (built by the
  test suite, cross-platform, not shipped) that writes the output file, fails
  on demand, or sleeps; checks exit codes, stderr capture, cancellation and
  partial-file cleanup.
- **Real `lit` (ignored by default):** `cargo test -- --ignored` runs one
  conversion with a real `lit` + model when installed (the model download
  hosts are not reachable from the design environment, so this runs on a
  developer machine).
- **UI:** `egui_kittest` smoke test that the main screen renders the drop
  zone, dropdown, destination and settings button, and that the settings
  panel opens.
- **CI (GitHub Actions):** matrix `ubuntu-latest` + `windows-latest`:
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`; release builds uploaded as artifacts.

## 10. Left to the builder

- Exact visual styling (colours, spacing, icons), within the sketch in §5.
- Internal module boundaries below the seams in §8.
- How the fake `lit` test executable is built (e.g. a workspace test crate).
- Logging detail.

## 11. Calls made by the designer (not yet confirmed by the user)

- English UI strings, centralised in one module to allow translation later.
- "At once" limit counts waiting + running jobs (§7.2).
- Auto-start on drop, no Start button.
- Never overwrite: numbered suffix.
- Password kept in memory only.
- Closing the window kills running conversions, without a confirmation prompt.
- All job settings are snapshotted at add time; parallelism is read live.
- Recommended install path for `lit` is `cargo install liteparse`.
- No per-file retry or per-file password in this version.
