# OCRia-nano Desktop — Design

Date: 2026-12-18
Status: approved scope, plan in docs/superpowers/plans/2026-12-18-ocria-nano-desktop.md
Amended 2026-12-18: the app can install LiteParse itself after a user
validation (§6d), and it has a light theme, the default, next to dark and
system (§6e).

## 1. Intent

A small local desktop application, for **Windows and Ubuntu**, that turns PDF
files into Markdown (or plain text, or JSON) using LlamaIndex's
**OCRia-nano** model. OCRia-nano is an 8–32M-parameter OCR/layout pipeline
that runs on a CPU; it only runs inside **LiteParse**, LlamaIndex's
open-source local parser, which ships a `lit` command-line tool.

The app is a friendly front end on top of `lit`: drop PDFs, pick where the
results go, get the files. Everything stays on the user's machine. The app
makes no network calls itself; the only downloads are two child processes it
starts when the user clicks (§7.8).

## 2. Goals, non-goals, anti-goals

**Goals**

- Add one or many PDFs by drag and drop or through a file picker.
- Choose the output format from a dropdown: **Markdown (default)**, Text, JSON.
- Choose the destination folder for generated files.
- Process files in **FIFO** order with **2 parallel conversions** by default.
- Accept at most **10 PDFs at once** by default.
- Parallelism and the file limit are adjustable in the settings.
- One menu button (☰) gives access to Settings, Help and the demo tour.
  Nothing else on the main screen.
- A guided demo tour runs on first launch and can be replayed from the menu.
- An in-app Help window.
- On first launch, when `lit` is missing, ask once whether to install
  LiteParse with `cargo install`, and run it only after the user says yes
  (§6d).
- Three themes, Light (the default), Dark and System, the light one with a
  white window and a light blue drop zone (§6e).
- Bilingual interface: English and French, following the system language,
  switchable in the settings.
- Bilingual documentation (README, user guide, technical guide) in English
  and French, written for search engines and AI answer engines (SEO/GEO).
- Runs on Windows 10/11 (x86_64) and Ubuntu 22.04+ (x86_64).

**Non-goals**

- Re-implementing OCRia-nano inference in Rust (approach C, rejected).
- Embedding the `liteparse` crate (approach B, possible later swap).
- Office formats (DOCX/XLSX/PPTX), images, URLs as input.
- Previewing or editing the output.
- macOS support (not prevented, not tested).
- Installers (MSI/.deb). Release binaries only, for now.
- Installing Rust, CMake or a C++ compiler for the user. The app names what
  is missing and links to rustup.rs for Rust.

**Anti-goals** (would make it a failure even if it "works")

- A cluttered screen: more than the drop zone, format dropdown, destination
  picker, file list and the menu button.
- A demo tour that needs `lit`, the model or the network to work.
- Silently overwriting an existing file.
- Sending any document or data over the network during conversion.
- Running `cargo` or any download before the user's click.
- The UI freezing while conversions run.
- Orphan `lit` processes left running after the app is closed.

## 3. Constraints

- Language: Rust (stable, 1.95 or later, edition 2024). Code and comments in English.
- GUI: **egui / eframe** (decided by the user). Native file dialogs via `rfd`,
  opened as children of the app window (in front of it, and modal where the
  platform supports it).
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
    By default Markdown holds image placeholder links (`![](img_pN_K.png)`)
    only; no image file is written unless `--extract-images` is passed (the app
    never passes it), so `--image-mode off` (values `off`, `placeholder`,
    `embed`) removes the links from the Markdown output. Text and JSON output
    have no such links.
  - `lit parse` stops after `--max-pages` pages, 1000 by default, without any
    error: a 1,200-page PDF would end as Done with 1,000 pages.
  - Flags used by the app: `--ocr-backend ocria-nano`, `--ocr-language <code>`,
    `--max-pages 100000`, `--image-mode off` (Markdown output only),
    `--target-pages "<ranges>"`, `--password=<pwd>` (one argument: a separate
    value that starts with `-` is read as an option), `-q`.
  - `lit models pull ocria-nano` downloads the model from `huggingface.co` and
    ONNX Runtime from `github.com`/`api.nuget.org`; progress and a licence
    notice go to stderr. `lit models list` prints
    `ocria-nano@<version>  <size> MB  <dir>` (suffixed `(incomplete: pull again)`
    when broken) or `No model packages installed ...`.
  - `lit parse` never downloads a model, and lit disables ONNX Runtime
    telemetry.
  - `cargo install liteparse` fetches the crates from crates.io. The build
    scripts of two dependencies locked by 2.26.0 also download from
    `github.com`: `liteparse-pdfium-sys` 1.19.0 a PDFium binary (SHA-256
    checked), `tesseract-rs` 0.5.1 the Leptonica and Tesseract sources and
    OCR data, built with CMake and a C++ compiler. Both cache in the user's
    folders (`~/.cache/pdfium-rs`, `~/.tesseract-rs`; `%LOCALAPPDATA%\pdfium-rs`,
    `%APPDATA%\tesseract-rs` on Windows). Read from those build scripts, not
    observed in a build. The crates come from `index.crates.io` and
    `static.crates.io`; GitHub redirects the archive, raw and release URLs of
    those scripts to `codeload.github.com`, `raw.githubusercontent.com` and
    `objects.githubusercontent.com` (also `release-assets.githubusercontent.com`),
    which the user guide lists for firewalls (not observed either).
    `cargo install` builds in a temporary `cargo-install*` folder that it
    removes only on a normal exit, so a cancelled install can leave it behind.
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
│  OCRia-nano                              [☰] │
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
  the window. Clicking it opens a multi-select PDF file picker. In the light
  theme it is light blue on a white window (§6e).
- **Format dropdown**: Markdown (default), Text, JSON. The choice applies to
  files added afterwards and is remembered between sessions.
- **Destination**: button showing the current folder; opens a folder picker.
  Remembered between sessions. First launch default: the user's Documents
  folder (falls back to the home folder).
- **File list**: one row per file with its state: Waiting, Converting, Done
  (with a button opening the containing folder), Failed (expandable error
  text, from `lit`'s stderr). A "Clear finished" link appears when at least
  one row is finished.
- **Menu button (☰)**: a small popup menu with three entries:
  *Settings* (§6), *Help* (§6a), *Show demo* (§6b).
- **Conversions start immediately** when files are added. No "Start" button.
- **Snapshot at add time.** Format, destination, OCR language, target pages
  and password are captured into each job when it is added. Changing them
  later only affects files added afterwards. Parallelism is the only setting
  read live by the queue.
- **When `lit` or the model is missing**: the drop zone is replaced by a short
  message and an action. "Install the OCRia-nano model" runs
  `lit models pull ocria-nano`. If `lit` itself is missing, the action is
  "Install LiteParse" (§6d), next to "Retry" (check again). If `cargo` is
  missing, the message says that Rust is required, links to rustup.rs and
  offers "Retry". If the `lit` found is not LiteParse, the message links to
  the LiteParse README and offers "Install LiteParse" next to "Retry":
  installing cures it, because the detection keeps the first LiteParse found.
- **First launch without `lit`**: a modal dialog asks "Install LiteParse?"
  before anything runs (§6d).
- **While LiteParse installs**: the message reads "Installing LiteParse…
  this can take several minutes", with the last progress line from `cargo`'s
  stderr and a "Cancel" action. On success the engine is checked again; on
  failure the stderr tail is shown with a "Retry" action that installs
  again.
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
| `lit` executable | empty (= automatic: `PATH`, then the `bin` folders of cargo) | file exists if set | yes |
| Language | system language if French, else English | `en` \| `fr` | yes |
| Appearance (`theme`) | Light | `light` \| `dark` \| `system` | yes |
| Demo tour seen | `false` | bool | yes (not shown in the panel) |
| LiteParse install question answered (`liteparse_install_asked`) | `false` | bool | yes (not shown in the panel) |

- Stored as TOML in the OS config dir (`directories` crate):
  `~/.config/ocria-nano-desktop/settings.toml` on Ubuntu,
  `%APPDATA%\ocria-nano-desktop\settings.toml` on Windows.
- A missing or unreadable file loads defaults (logged, never crashes).
  Out-of-range values are clamped to the valid range on load.
- The settings panel also shows the engine status: `lit` found (version) or
  not, model installed or not, with the "Install LiteParse" or "Install
  model" action.
- Changing parallelism takes effect for the next job that starts; running
  jobs are not interrupted.
- An edit is saved when it ends (mouse released after a drag, field left,
  Enter pressed; a tick box, the language list or the appearance list at
  once), not on every frame of a drag or every keystroke.

## 6a. Help

A resizable window opened from the menu, in the current UI language, with
short sections: *How it works*, *Installing LiteParse and the model*,
*Output formats*, *Settings explained*, *Troubleshooting* (lit not found,
model missing, password-protected PDF, conversion failed), and a link to the
full online user guide in the same language. The help text is a condensed
version of `docs/user-guide.<lang>.md`; it is bundled in the binary.

## 6b. Demo tour

- Starts automatically on first launch (when `demo_tour_seen` is false) and
  from *Show demo* in the menu.
- Four steps. A dimmed overlay covers the window except the highlighted
  element; a callout next to it shows one or two sentences and
  *Back* / *Next* / *Skip* buttons, plus a step counter (`2 / 4`).
  1. Drop zone: "Drop your PDFs here, or click to browse."
  2. Format dropdown: "Choose Markdown, Text or JSON."
  3. Destination: "Pick the folder where results are written."
  4. Menu button: "Settings, help and this tour live here." During this step
     the file list shows a **simulated** batch (three sample rows moving from
     Waiting → Converting → Done on a timer). Nothing is spawned, no file is
     read or written.
- Finishing or skipping sets `demo_tour_seen = true` and saves the settings.
  The simulated rows disappear when the tour ends and never mix with real
  jobs. Real drops are ignored while the tour is open, and so is every
  other action of the window, keyboard included: only the tour buttons act.
- Works even when `lit` or the model is missing (the tour shows the normal
  drop zone during its steps).

## 6c. Languages

- All user-facing strings live in one `i18n` module: a `Lang` enum
  (`En`, `Fr`) and a `Msg` enum of keys, resolved by an exhaustive `match`,
  so a missing translation is a compile error. Strings with values use small
  formatting helpers (e.g. file counts).
- Initial language: the OS locale (`sys-locale` crate) if it starts with
  `fr`, else English. The user can switch in the settings; the change applies
  immediately.
- Errors coming from `lit` are shown as-is (English), under a translated
  heading.

## 6d. LiteParse installation

- **When the question appears.** After an engine check finds no `lit` at all,
  provided `liteparse_install_asked` is false and the demo tour is not open
  (the question waits for the tour to end). It does not appear when LiteParse
  is found, nor when the `lit` found is not LiteParse (that banner has the
  "Install LiteParse" button, and the click is the answer).
- **The dialog.** A modal titled "Install LiteParse?". It shows the exact
  command, what the command needs (an internet connection, crates.io and github.com,
  several minutes, Rust with `cargo`, CMake and a C++ compiler, the Microsoft
  C++ Build Tools on Windows), where it writes (the `bin` folder of cargo, cache
  folders of the user profile, a temporary folder) and two buttons, "Install" and "Not now". Escape
  is "Not now"; a click beside the dialog decides nothing.
- **The answer is stored once.** Either button sets `liteparse_install_asked`
  and saves the settings. Closing the app without answering stores nothing, so
  the dialog returns at the next launch. After "Not now" the banner keeps its
  "Install LiteParse" button, and the user may run the command by hand.
- **The command.** `cargo install liteparse --version =2.26.0 --locked`,
  built from `LITEPARSE_VERSION` in `src/engine/install.rs` and shown by the
  dialog from the same function that builds the arguments. No shell is
  involved and no text typed by the user reaches it. The version is pinned to
  the one the flags of §3 were checked against; raising it needs a new check.
  It runs from the home folder of the user (`cargo` and `rustup` read
  `.cargo/config.toml` and `rust-toolchain.toml` upwards from the working
  directory, so it must be neither the folder the app was started from nor a
  folder that other users can write into, such as `/tmp`; the temp folder is
  the fallback when no home folder is known) with `CARGO_TERM_COLOR=never`.
  `cargo` is looked for on the `PATH`, then in `CARGO_HOME/bin`, then in
  `~/.cargo/bin`.
- **Run and end.** The command runs as a child process through the same
  cancellable runner as `lit` (§7.9), with its stderr lines shown as progress.
  The result is success, cancelled, `cargo` missing or failed (the last 20
  stderr lines, or the exit code). On success and on cancellation the app
  checks the engine again; detection also searches the `bin` folders of cargo,
  so the new `lit` is found without a restart or a changed `PATH`. Cancelling
  kills the process group, so cargo cannot remove its temporary build folder;
  the user guide says so.
- **The model keeps its own button.** LiteParse installation does not start
  the model download.

## 6e. Themes

- **Choices.** Light (the default), Dark and System. System follows the
  operating system and uses dark when it does not say. The choice is the
  `theme` setting, applied at once and saved.
- **Light.** White panel; drop zone filled `#EAF3FF` with a dashed border
  `#3B82F6`, which become `#D6E8FF` and `#1D4ED8` while files hover over the
  window or the pointer is on the zone. The widgets of egui get blue-grey
  outlines and a blue selection.
- **Dark.** The dark visuals of egui; drop zone `#1B222D` with border
  `#4C8DF6`, then `#1D2633` and `#7DB3FF`.
- **One source of colours.** Both palettes are documented constants in
  `src/theme.rs`; drawing code asks the palette for the mode in use.
- **Legibility.** Text and its background keep a WCAG contrast ratio of at
  least 4.5:1, outlines and graphics at least 3:1, in both palettes. Tests
  check the palette values and the colours of the real screens.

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
   starts (on the job's own thread, never on the UI thread, in submission
   order), so two parallel jobs never pick the same name.
6. **Failure.** Non-zero exit, spawn error, or a missing output file marks
   the job Failed with the stderr tail (last 20 lines). Other jobs continue.
   A partially written output file of a failed job is deleted.
7. **Exit.** Closing the window kills running `lit` processes and deletes
   their partial outputs, and stops a running LiteParse installation or model
   download. Waiting jobs are dropped. On Unix, SIGTERM, SIGINT
   and SIGHUP close the window the same way (a flag set by a `signal-hook`
   thread and polled by the UI; see `src/signals.rs`).
8. **Privacy.** Conversions never touch the network: the app itself makes no
   network calls and always passes `--ocr-backend ocria-nano`, which works
   offline once the model is installed. Conversions are blocked until
   `lit models list` reports a complete `ocria-nano`. Two child processes
   download, and each starts only from a user click: `cargo install
   liteparse` (crates.io, plus `github.com` from the build scripts of two
   dependencies, see §3) and `lit models pull` (§3). Nothing else runs
   `cargo` or downloads.
9. **Process tree.** Every child (`lit parse`, `lit models pull`,
   `cargo install`) is spawned
   so that killing it kills its whole process tree (a pip/npm launcher may
   start a second process): a process group on Linux, a Job Object on
   Windows (e.g. the `command-group` crate). Normal close, cancellation and
   the Unix termination signals above are guaranteed. A crash of the app
   itself is best effort on Linux; on Windows the Job Object is created with
   kill-on-close, so the children end with the app however it ended. A descendant
   that still holds the child's output pipes after the child ended is killed too,
   never left behind as an orphan.
10. **Installation.** The app runs `cargo` only after the user clicks "Install"
    in the dialog or "Install LiteParse" or "Retry" in the banner of a failed
    installation (§6d). The command line is fixed, so the dialog shows exactly
    what runs.

## 8. Architecture

One Cargo package, a library crate plus a thin binary:

```
src/
  main.rs          eframe bootstrap only
  lib.rs
  format.rs        OutputFormat: CLI value, file extension (labels live in i18n)
  settings.rs      Settings struct, defaults, validation/clamping, TOML load/save
  theme.rs         ThemeChoice, light and dark palettes, apply, contrast_ratio
  intake.rs        filter + dedupe + limit → (accepted, rejected)
  output_path.rs   unique destination path resolution
  engine/
    mod.rs         Converter trait, ConversionRequest, ConversionError
    lit.rs         LitConverter: builds args, spawns `lit`, maps errors
    search.rs      SearchPlaces: where `cargo` and `lit` are looked for
    setup.rs       detect `lit` among its candidates, check/pull the model
    install.rs     install_liteparse: `cargo install liteparse`, pinned version
  signals.rs       SIGTERM/SIGINT/SIGHUP (Unix) → flag polled by the UI
  queue.rs         FIFO job queue + bounded worker pool, emits JobEvents
  app_state.rs     UI-independent state: jobs, notices, reducers for events
  i18n.rs          Lang, Msg, translations (EN/FR), locale detection
  tour.rs          demo tour state machine + simulated job timeline (pure)
  ui/
    mod.rs         eframe::App impl, wires state ↔ widgets
    drop_zone.rs
    job_list.rs
    engine_banner.rs  engine status, install and retry buttons
    install_dialog.rs first-launch question "Install LiteParse?"
    settings_panel.rs
    menu.rs        ☰ popup: Settings / Help / Show demo
    help.rs        help window
    tour_overlay.rs  dim overlay, highlight, callout
docs/
  user-guide.en.md   user-guide.fr.md
  technical.en.md    technical.fr.md
  images/            screenshots: light and dark, English and French
README.md            README.fr.md
```

Key seams:

- `trait Converter: Send + Sync { fn convert(&self, req: &ConversionRequest, cancel: &CancelToken) -> Result<(), ConversionError>; }`
  The queue only knows this trait. Tests use a fake converter (configurable
  delay/result, records concurrency); production uses `LitConverter`.
- `fn build_args(req: &ConversionRequest) -> Vec<OsString>` is pure and
  unit-tested (the request already carries the job's snapshotted settings);
  `LitConverter` only spawns and waits.
- The queue runs on background threads and reports `JobEvent`s
  (`Started`, `Succeeded{output}`, `Failed{message}`) through a channel;
  the UI drains the channel each frame and calls `ctx.request_repaint()`
  from the worker side so updates appear without user input.
- `AppState` holds everything the screen shows and is updated by pure
  functions, so UI behaviour is tested without a window.

Dependencies (all permissive licences): `eframe`/`egui`, `rfd`, `serde`,
`toml`, `directories`, `thiserror`, `log` + `env_logger`, `open` (reveal
folder), `sys-locale`, `command-group`, `which` (find `lit` and `cargo`);
dev: `tempfile`, `egui_kittest`.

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
- **Installation:** the fake executable, copied under the name `cargo`,
  stands in for `cargo install`: tests check the exact arguments, the
  progress lines, the stderr tail of a failure, a missing `cargo`, and that a
  cancellation kills the whole process tree. UI tests drive the dialog,
  "Not now", the question waiting for the tour, a failed install with its
  retry, and closing the window during an install. Nothing runs the real
  `cargo install`.
- **Themes:** unit tests check both palettes and their contrast ratios (4.5:1
  for text, 3:1 for graphics); UI tests render the real screens in the light
  theme (and the drop zone in the dark one) and check the colours painted and
  the legibility of the text, and that the appearance choice is stored.
- **Screenshots:** an opt-in test (the `screenshots` feature, `#[ignore]`,
  needs a GPU or a software Vulkan driver) renders the real window to the four
  images of `docs/images`; `cargo test` and the CI compile it without running
  it.
- **Real `lit` (ignored by default):** `cargo test -- --ignored` runs one
  conversion with a real `lit` + model when installed (the model download
  hosts are not reachable from the design environment, so this runs on a
  developer machine).
- **Tour and i18n:** the tour state machine (next/back/skip/finish, seen
  flag, simulated rows by elapsed time) and locale detection are unit-tested.
  Translation completeness is guaranteed by the exhaustive `match`.
- **UI:** `egui_kittest` smoke test that the main screen renders the drop
  zone, dropdown, destination and menu button, and that the menu opens the
  settings panel, the help window and the tour.
- **CI (GitHub Actions):** matrix `ubuntu-latest` + `windows-latest`, with a
  read-only token (`permissions: contents: read`): `cargo fmt --check`,
  `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test --all-features`; release builds uploaded as artifacts (the
  upload fails if the binary is missing). No GTK package is installed: `rfd`
  uses the `xdg-desktop-portal` backend, with `zenity` as a runtime fallback.

## 9b. Documentation deliverables

Markdown, English and French, cross-linked at the top of each file
(`English | Français`):

| File | Content |
|---|---|
| `README.md` / `README.fr.md` | What it is, screenshot, features, install (Rust, app, `lit` offered by the app, model), quick start, FAQ, licence notes |
| `docs/user-guide.en.md` / `.fr.md` | Full user guide: install, first launch and tour, converting, formats, settings, troubleshooting, FAQ |
| `docs/technical.en.md` / `.fr.md` | Architecture, module map, `lit` integration, LiteParse installation, queue design, i18n, settings, themes, build on Windows/Ubuntu, testing, CI, release, contributing |
| `docs/images/main-window*.png` | Screenshots of the real window: light theme (`main-window.png`, `.fr.png`) as shown by the README and the guides, dark theme (`.dark.png`, `.dark.fr.png`) |

SEO/GEO rules for every page:
- H1 and the first sentence define the tool plainly ("a free, local desktop
  app that converts PDF to Markdown, text or JSON with LlamaIndex
  OCRia-nano, on Windows and Ubuntu").
- Question-shaped headings and a FAQ section with short, self-contained
  answers (quotable by AI answer engines).
- Fact tables (platforms, formats, defaults, licences), explicit names
  (OCRia-nano, LiteParse, LlamaIndex, egui), no marketing fluff.
- Descriptive link texts and image alt texts; one topic per section.
- French pages are written natively, not machine-literal.

## 10. Left to the builder

- Exact visual styling (spacing, icons), within the sketch in §5 and the
  palettes of §6e.
- Internal module boundaries below the seams in §8.
- How the fake `lit` test executable is built (e.g. a workspace test crate).
- Logging detail.

## 11. Calls made by the designer (not yet confirmed by the user)

- (Superseded: UI is bilingual EN/FR, confirmed by the user.)
- Demo tour = guided overlay + simulated conversion (confirmed by the user).
- The single settings button became a ☰ menu (Settings, Help, Show demo).
- "At once" limit counts waiting + running jobs (§7.2).
- Auto-start on drop, no Start button.
- Never overwrite: numbered suffix.
- Password kept in memory only.
- Closing the window kills running conversions, without a confirmation prompt.
- All job settings are snapshotted at add time; parallelism is read live.
- Recommended install path for `lit` is `cargo install liteparse`, which the
  app offers to run (§6d), pinned to the checked version with `--locked`.
- The install question is asked once, whichever button is clicked; "Not now"
  leaves the banner button in place.
- Light is the default theme; Dark and System are the choices next to it.
  System uses dark when the operating system does not say.
- No per-file retry or per-file password in this version.
- Long documents: the app always passes `--max-pages 100000`, because the
  default of `lit` (1000) would silently truncate a longer PDF.
- Markdown output: the app passes `--image-mode off`, because the placeholder
  image links would point to files that are never written.
