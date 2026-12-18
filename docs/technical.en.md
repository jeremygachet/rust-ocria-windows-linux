English | [Français](technical.fr.md)

# OCRia-nano Desktop technical guide

OCRia-nano Desktop is a free, local desktop app that converts PDF to Markdown, text or JSON with LlamaIndex OCRia-nano, on Windows and Ubuntu. It is written in Rust with [egui](https://github.com/emilk/egui) and calls the `lit` command-line tool of LiteParse for every conversion. This guide is for contributors: it describes the architecture, the integration with `lit`, the queue, the build and the tests. Users should read the [user guide](user-guide.en.md).

## How is the app organised?

One Cargo package holds a library crate and a thin binary:

| Part | Name |
|---|---|
| Package | `ocria-nano-desktop` |
| Library crate | `ocria_nano_desktop` |
| Binary | `ocria-nano-desktop` (`src/main.rs`, only the eframe bootstrap) |

All logic lives in the library, so tests reach it without a window. The data flows like this:

```
                       +---------------------------+
   drop / pick PDFs -> |  ui (egui)                |
                       |  show(ui, &mut UiModel)   |
                       |  draws, returns UiAction  |
                       +-------------+-------------+
                                     | UiAction
                                     v
                       +---------------------------+        +---------------------+
                       |  OcriaApp (eframe::App)   | -----> |  engine::setup      |
                       |  side effects, settings   |        |  detect lit, model  |
                       +------+-------------+------+        +---------------------+
                              | submit      ^ JobEvent
                              v             | (mpsc channel)
                       +-------------+------+------+
                       |  Queue: FIFO + worker     |
                       |  threads (one per job)    |
                       +-------------+-------------+
                                     | Converter::convert
                                     v
                       +---------------------------+
                       |  LitConverter             |
                       |  spawns `lit parse ...`   |
                       |  as a process group       |
                       +---------------------------+
```

Three seams keep the pieces testable:

- `Converter` is a trait with one method, `convert(&ConversionRequest, &CancelToken) -> Result<(), ConversionError>`. The queue knows only the trait. Tests use a fake converter; production uses `LitConverter`.
- `build_args(&ConversionRequest) -> Vec<OsString>` is a pure function. `LitConverter` only spawns the process and waits.
- `AppState` holds the job rows, the notice and the engine status, and changes through plain methods that need no window. `UiModel` wraps it with the settings, the open windows and the tour. `show(ui, &mut UiModel)` draws from it and returns `UiAction` values; apart from what the user edits in the settings window, it changes nothing. `OcriaApp` in `src/ui/app.rs` performs the side effects: queue, engine checks, LiteParse installation, model download, file dialogs and the settings file.

## Where is each module?

| Path | Role |
|---|---|
| `src/main.rs` | eframe bootstrap: logger, window size, X11 preference on Linux, `run_native`; declares `#![forbid(unsafe_code)]` |
| `src/lib.rs` | Module declarations, `#![forbid(unsafe_code)]`, crate version |
| `src/format.rs` | `OutputFormat`: command-line value and file extension |
| `src/settings.rs` | `Settings`, defaults, clamping, TOML load and save |
| `src/theme.rs` | `ThemeChoice`, the `Palette` of each theme, `apply`, WCAG `contrast_ratio` |
| `src/signals.rs` | `TerminationRequest` flag and `watch`: SIGTERM, SIGINT and SIGHUP (Unix) |
| `src/intake.rs` | Filter, deduplicate and limit dropped paths |
| `src/output_path.rs` | Collision-free output path |
| `src/engine/mod.rs` | `Converter` trait, `ConversionRequest`, `ConversionError`, `CancelToken` |
| `src/engine/process.rs` | `lit_command`, which builds every `lit` command; cancellable process-group runner, stderr tail |
| `src/engine/lit.rs` | `LitConverter` and `build_args` |
| `src/engine/search.rs` | `SearchPlaces`: where `cargo` and `lit` are looked for (the `PATH`, then the `bin` folders of cargo) |
| `src/engine/setup.rs` | Detect `lit` among its candidates, read the model status, pull the model |
| `src/engine/install.rs` | `install_liteparse`: runs `cargo install liteparse`; `LITEPARSE_VERSION`, `InstallError` |
| `src/queue.rs` | FIFO queue with a bounded set of running jobs |
| `src/app_state.rs` | UI-independent state and its reducers |
| `src/i18n.rs` | `Lang`, `Msg`, translations, locale detection |
| `src/tour.rs` | Demo tour state machine and simulated timeline |
| `src/ui/` | `mod.rs` (`show`, `UiModel`, `UiAction`), `app.rs` (`OcriaApp`), `drop_zone.rs`, `job_list.rs`, `engine_banner.rs`, `install_dialog.rs`, `settings_panel.rs`, `menu.rs`, `help.rs`, `dialog.rs`, `tour_overlay.rs` |
| `src/bin/fake_lit.rs` | Test-only stand-in for `lit` and, copied as `cargo`, for `cargo install`; built with the `fake-lit` feature |
| `tests/` | Integration tests and `tests/support/mod.rs` |

## How does the app call `lit`?

The app never builds a shell command. `build_args` returns a list of `OsString` values that go straight to the process, so paths with spaces, accents and parentheses reach `lit` byte for byte. The arguments are always:

```
lit parse <input> --format <markdown|text|json> -o <output>
    --ocr-backend ocria-nano --ocr-language <lang> --max-pages 100000
    [--image-mode off --keep-headers-footers] [--target-pages <pages>]
    [--password=<password>] -q
```

| Flag | Meaning |
|---|---|
| `--format` | `markdown`, `text` or `json`, from `OutputFormat::cli_value` |
| `-o <file>` | One output file. `lit` writes it once, at the end. |
| `--ocr-backend ocria-nano` | Always passed, so conversions work offline once the model is installed |
| `--ocr-language` | Setting `ocr_language`, `eng` by default. LiteParse 2.26.0 ignores it with the OCRia-nano backend, which picks the script of each line itself. |
| `--max-pages 100000` | Always passed. `lit parse` stops after 1000 pages by default and says nothing about the pages it dropped, so a longer PDF would end as Done with 1000 pages. 100000 is far above any real document. |
| `--image-mode off` | Passed only for Markdown. By default `lit` writes placeholder links such as `![](img_p1_1.png)` to image files that it creates only with `--extract-images`, so they would be broken links. Text and JSON output carry no such links, and do not get the flag. |
| `--keep-headers-footers` | Passed only for Markdown. By default `lit` drops text that looks alike at the top or bottom of several pages as a running header or footer, with exit code 0: a two-page scan titled "Facture numéro 2026-1" / "Facture numéro 2026-2" loses both titles. With the flag, real running headers and footers are kept too. Text and JSON output never drop this text, and do not get the flag. |
| `--target-pages` | Passed only when the setting is not empty |
| `--password=<value>` | Passed only when a password is set, as one `--password=<value>` argument: `lit`'s parser reads a separate value that starts with `-` as an unknown option |
| `-q` | Quiet |

The app never passes `--extract-images`, so `lit` writes the single output file and nothing else; the app extracts no images. These flags, and the values `off`, `placeholder` and `embed` of `--image-mode`, were checked against the LiteParse 2.26.0 source (`src/main.rs`, `src/models.rs` and `src/markdown_layout/classify.rs` of the `liteparse` crate).

### How does the app recognise LiteParse and the model?

- **Finding `lit`.** `lit_candidates` lists the programs that may be LiteParse, best first and each once: the configured file if it is a file (a configured path that does not exist is skipped, not an error), every `lit` on the `PATH`, in the order of the `PATH` (`SearchPlaces::find_all_on_path`, built on the `which` crate: LLVM's `lit` may come first and a LiteParse launcher later), then the `lit` in the `bin` folders of cargo, `CARGO_HOME/bin` before `~/.cargo/bin`. `detect_engine_in` probes them in that order and the first LiteParse wins. If none is, the result is `NotLiteParse` with the first program that ran, or `NotFound` when no program ran. A desktop launcher often starts the app without the shell's `PATH`, which is why the folders of cargo are searched too.
- **Starting `lit`.** `lit_command` in `src/engine/process.rs` builds every `lit` command: the queries, the pull and the conversion. On Windows, `npm i -g @llamaindex/liteparse` installs `lit.cmd`, a batch file that only a command shell can run. For that file `lit_command` runs `node` with `node_modules\@llamaindex\liteparse\dist\cli.js` from the folder of `lit.cmd`, using the `node.exe` next to it if there is one, else the `node` on the `PATH`. Any other `.cmd` or `.bat` file is refused and gives `NotFound`, so paths and the password never go through a shell. On Linux the `lit` of npm runs directly.
- **Where the places come from.** `SearchPlaces` holds the `PATH`, `CARGO_HOME` and the home folder as plain values, so the tests never touch the process environment. `OcriaApp` builds it once from the environment when it starts: a `PATH` changed afterwards is not seen, but the folders of cargo are listed again on every check.
- **Telling LiteParse from LLVM's `lit`.** `probe_lit` runs `lit --help` and requires one of the `LITEPARSE_HELP_MARKERS` in stdout: "OSS document parsing tool" (the cargo build) or "Fast, lightweight PDF and document parsing" (the npm package). It then runs `lit --version` and reads the version (`lit 2.26.0`, or `2.26.0` alone from npm, gives `2.26.0`). A program that cannot run gives `NotFound`, one without a marker gives `NotLiteParse`.
- **Model status.** `model_status` runs `lit models list` and passes stdout to `parse_models_list`. The model is ready (`Installed`, with its version) when a line starts with `ocria-nano@` and does not contain `(incomplete`. If every such line contains `(incomplete`, the status is `Incomplete`; anything else, or a failing `lit models list`, gives `Missing`.
- **Installing the model.** `pull_model` runs `lit models pull ocria-nano`, forwards each stderr line to the UI and returns the stderr tail as the error message on failure. `lit` downloads from `huggingface.co`, `github.com` and `api.nuget.org`; this is the only place where the app asks `lit` to download anything.
- **Installing LiteParse.** `install_liteparse` finds `cargo` with `SearchPlaces::find_cargo` (the `PATH`, then the folders of cargo) and runs `cargo install liteparse --version =2.26.0 --locked`. The arguments come from `install_args`, and `install_command_line` renders the same list for the dialog, so the user reads exactly what runs. The command is built without a shell and no text typed by the user reaches it. `install_command` also sets the working directory to the home folder of the user (`SearchPlaces::home`), because `cargo` and the `rustup` proxy read `.cargo/config.toml` and `rust-toolchain.toml` from the working directory upwards: the app may have been started from inside another Rust project, and the temp folder would not do either, since another user can write into `/tmp` and a planted `.cargo/config.toml` (a `build.rustc-wrapper`, a replaced `crates-io` source) or `rust-toolchain.toml` would be honoured, while `~/.cargo/config.toml` applies anyway. The temp folder is the fallback only when no home folder is known or it is not a folder. It also sets `CARGO_TERM_COLOR=never`, so that the progress line and the error tail hold no escape codes; the arguments do not change. `LITEPARSE_VERSION` is the version the flags of `build_args` were checked against; raise it only together with a check of those flags. Each stderr line of cargo goes to the UI as progress. The result is `Ok`, `InstallError::CargoMissing` (no `cargo` anywhere), `InstallError::Cancelled` (the process tree was killed) or `InstallError::Failed` with the last 20 stderr lines, or `cargo exited with <code>` when it printed none.
- **What the build downloads.** `cargo install` fetches the crates from the sparse registry of crates.io (`index.crates.io` and `static.crates.io`). The build scripts of two dependencies that LiteParse 2.26.0 locks also download from `github.com`: `liteparse-pdfium-sys` 1.19.0 a PDFium binary (checked against a SHA-256), and `tesseract-rs` 0.5.1 the sources of Leptonica and Tesseract plus OCR data files, which it then compiles with CMake and a C++ compiler. They cache these in `~/.cache/pdfium-rs` and `~/.tesseract-rs` (`%LOCALAPPDATA%\pdfium-rs` and `%APPDATA%\tesseract-rs` on Windows). This comes from reading those build scripts, not from the app, which neither controls nor tests it. Their `github.com` URLs are redirected by GitHub: archives to `codeload.github.com`, raw files to `raw.githubusercontent.com` and release assets to `objects.githubusercontent.com` (GitHub has also served them from `release-assets.githubusercontent.com`). These redirect hosts come from how GitHub behaves, not from an observed build, and the user guide lists them for firewalls. `cargo install` also compiles in a temporary `cargo-install*` folder (the default of its `--target-dir`) that it removes on a normal exit. Cancelling or closing the window kills the process group (a signal on Unix, the termination of the Job Object on Windows), so cargo cannot remove the folder and it can stay behind. The app does not clean it up, and the user guide says so.
- **No model, no conversion.** `AppState::can_convert` is true only when the engine status is `Ready`, and `add_files` accepts nothing otherwise.

### How are processes started and stopped?

`run_cancellable` in `src/engine/process.rs` starts every child, `lit parse`, `lit models pull` and `cargo install`, through the `command-group` crate: a process group on Linux, a Job Object on Windows. Killing the child therefore kills its whole tree, which matters because the npm and pip launchers of `lit` may start a second process. On Windows the child is also created without a console window, so a GUI app does not flash one for each conversion.

The runner redirects stdin to null, reads stdout and stderr on two threads, keeps the last 20 stderr lines in a ring buffer and polls `try_wait` every 50 ms. When the `CancelToken` is set it kills the group and waits. Once the process has ended, the runner waits at most 2 seconds for the pipes to close (200 ms after a cancellation, when the pipes close at once), so a descendant that keeps a pipe open cannot hang it. If a pipe is still open then, the runner kills the group, so that the descendant does not stay behind as an orphan, and returns the stdout read so far. A process that left the group on its own is out of reach of that kill. `LitConverter::convert` then maps the outcome:

| Outcome | Result |
|---|---|
| Cancelled | Delete the output file if present, `Cancelled` |
| Process did not start | `Spawn` |
| Non-zero exit | Delete the output file, `Failed { code, stderr_tail }` |
| Exit 0 but no output file | `MissingOutput` |

Closing the window and cancelling are guaranteed to clean up. So are the termination signals on Unix, as described next. If the app itself crashes, cleanup is best effort on Linux, while Windows still ends the children.

### What happens when the app receives SIGTERM, SIGINT or SIGHUP?

Only a normal window close runs `OcriaApp::on_exit`, which calls `queue.shutdown()` and kills the process groups. A signal left to its default action would end the app at once and leave a running `lit` behind, so on Unix the app turns these three signals into a normal close:

1. `OcriaApp::new` calls `signals::watch`. It registers SIGTERM, SIGINT and SIGHUP with the `signal-hook` crate, which offers a safe API (this crate stays free of `unsafe`).
2. A background thread, started by `watch`, wakes up on each signal. It sets the shared `TerminationRequest` flag and calls `ctx.request_repaint()`, because an idle window draws no frame that could notice the flag.
3. `OcriaApp::update` reads the flag on each frame and sends `ViewportCommand::Close`. eframe then closes the window and calls `on_exit`, exactly as for the close button.

`signal-hook` is a `cfg(unix)` dependency. A signal that cannot be caught, such as SIGKILL, still leaves a running `lit` behind on Linux; it ends by itself when its conversion ends.

On Windows a GUI app receives no such signals. Instead `spawn_group` creates each Job Object with `kill_on_drop(true)`, which sets `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: when the app process ends, however it ends (a crash, or the Task Manager killing it), Windows closes the job handle and ends every process in the job.

## How does the first-launch installation of LiteParse work?

Four pieces cooperate, and none of them runs `cargo` before the user clicks.

- `EngineStatus` carries the states: `LitMissing` (no `lit` at all), `InstallingLiteParse { last_line }`, `LiteParseInstallFailed { message }` and `CargoMissing`. `NotLiteParse` gets **Install LiteParse** and **Retry** as well, because the detection keeps the first LiteParse among the programs it finds and so installing cures it, but `is_to_ask` ignores it: there is no question for it, the click is the answer.
- `src/ui/install_dialog.rs` draws the question as an `egui::Modal`. `is_to_ask` holds when no tour is open, the engine status is `LitMissing` and `Settings::liteparse_install_asked` is false. The dialog only returns actions: `UiAction::InstallLiteParse` from **Install**, `UiAction::SkipLiteParseInstall` from **Not now** or Escape. A click beside the dialog decides nothing.
- `src/ui/engine_banner.rs` draws the other states. `LitMissing` and `NotLiteParse` get **Install LiteParse** and **Retry** (one helper, `install_liteparse_or_retry`); while installing, the banner shows a spinner, the last progress line and **Cancel**; after a failure it shows the stderr tail and **Retry**; `CargoMissing` shows the rustup link and **Retry**. On the last two, **Retry** sends `InstallLiteParse` again, because the user already validated the installation. The settings window reuses the same banners in its engine row.
- `OcriaApp::install_liteparse` does the work. It first calls `mark_install_asked`, which sets `liteparse_install_asked` and saves the settings, so that every answer settles the question for good. It then increments `engine_check`, because a detection still running would report a state that the installation is about to change, sets `InstallingLiteParse` and starts the thread `liteparse-install`. That thread calls `install_liteparse`, sends `Background::InstallProgress` for each stderr line and ends with `Background::InstallFinished`. On `Ok` or `Cancelled` the app runs `check_engine` and lets the detection say what is installed; `CargoMissing` and `Failed` become the matching `EngineStatus`. `UiAction::CancelLiteParseInstall` fires the token. `shutdown`, which runs when the window closes, stops the installation like it stops the model download. While one of them runs, a changed LiteParse path in the settings does not start a detection.

While the demo tour is open, `is_to_ask` is false and `OcriaApp::dispatch` ignores every action except `Tour(..)`, so the first launch shows the tour first and the question after it.

## How does the queue work?

`Queue` in `src/queue.rs` keeps one `Mutex` with a `Condvar` around this state:

- `waiting`: a `VecDeque` of jobs in submission order.
- `running`: a map from job id to its `CancelToken`.
- `reserved`: the set of output paths claimed by running jobs, stored in lower case so that `Report.md` and `report.md` count as one file (they are on Windows and macOS).
- `parallelism`, a `closed` flag and a count of live job threads, which `shutdown` waits on.
- `next_ticket` and `serving`, two counters that put the admission of the jobs in submission order (see below).

A private function, `pump()`, runs after each submit, each job end and each `set_parallelism`. While fewer jobs run than `parallelism`, it pops the front of `waiting`, takes a slot for the job and spawns one thread for it, with the next ticket number. `pump()` never touches the file system, so the caller of `submit` and `set_parallelism`, the UI thread, never waits for a disk.

The job thread first waits for its turn: jobs are admitted one at a time, in ticket order. Admission checks that the destination is still a directory; if not, it sends `Failed` with `JobError::DestinationMissing` and frees the slot. Otherwise it picks the output path with `next_free_path`, treating a path as taken when it exists on disk or sits in `reserved`, reserves it and sends `Started`. The file system is probed with no lock held, and only the job whose turn it is reserves a name, so the reservation needs no second check. Then the thread calls the converter. A converter that panics is reported as a failed job and does not block the slot. When the converter returns, the thread releases the reservation, removes the job from `running`, sends `Succeeded`, `Failed` or `Cancelled` and pumps again; then the `notify` closure is called once for each event emitted. A small guard counts each job thread and uncounts it when the thread ends, also when it unwinds, so `shutdown` never waits for a thread that is gone.

Consequences:

- Jobs start strictly in FIFO order, `Started` events and numbered names included, and never more than `parallelism` at once.
- Reserving the name when the job starts means two parallel jobs for `a/report.pdf` and `b/report.pdf` get `report.md` and `report (1).md`. The comparison ignores letter case, because `lit` only writes its output at the very end and the file system cannot be asked yet; on Linux this costs a harmless number in the rare case of two running jobs that differ only by case.
- One failing job does not stop the others.
- `set_parallelism` is the only setting the queue reads live. Everything else is snapshotted into the `JobSpec` when the file is added.
- `shutdown` drops waiting jobs, cancels running ones and returns when their threads have ended. A job that is still waiting for its admission is dropped without an event.
- A slow or unreachable network share delays the admission of the jobs queued behind it, since they wait for their turn, and `shutdown` waits for the file system call that is stuck, which no code can interrupt. The window stays responsive while converting, but closing the app can wait for a stuck share.

Intake is the exception to "no file system on the UI thread". `AppState::add_files` calls `intake`, which tests each dropped path (`is_dir`) and resolves it with `fs::canonicalize`, because the rows and the "files ignored" notice must exist as soon as the drop is handled. Dropping files from an unreachable network share can therefore freeze the window until the file system answers. Making intake asynchronous would change the contract of `add_files` for a rare case, so it is left as a known limitation.

Every event is followed by `notify()`. The UI passes a closure that calls `ctx.request_repaint()`, so the window updates without user input. The UI drains the event channel on each frame and applies each event to `AppState`.

## How does the interface language work?

All user-facing strings live in `src/i18n.rs`. `Lang` has the variants `En` and `Fr`. `Msg` is an enum of message keys. `t(lang, msg)` resolves a string with a single exhaustive `match` that returns the English and French text together:

```rust
let (en, fr) = match msg { /* every Msg variant */ };
match lang { Lang::En => en, Lang::Fr => fr }
```

A new `Msg` variant without both translations does not compile. Messages with values use small helpers such as `up_to_files`, `ignored_summary`, `tour_counter` and `lit_found`. The initial language comes from the system locale through the `sys-locale` crate: a locale equal to `fr`, or starting with `fr-` or `fr_`, selects French, in any letter case; everything else selects English. The settings window switches the language at runtime. Errors that come from `lit`, or from `cargo` during the installation, are shown as they are, in English, under a translated heading. The app's own errors have a message of their own: `ConversionError::LitUnavailable` (no `lit` known when a job starts) is translated by the job list, and so is the failure to start the download thread or the installation thread (`Msg::InstallThreadFailed` and `Msg::LiteParseThreadFailed`).

## How are settings stored?

`Settings` is serialised to TOML at `<config dir>/ocria-nano-desktop/settings.toml`, where `<config dir>` comes from `directories::BaseDirs::config_dir()` (`~/.config` on Linux, `%APPDATA%` on Windows). Loading never fails: it parses the file into a `toml::Table`, reads each field on its own with a fallback to the default, then calls `sanitized()` to clamp ranges. A bad `language` therefore does not reset `parallelism`. The password field is marked `#[serde(skip)]`, so it never reaches the file, and a password found in a hand-edited file is ignored. Two fields came with the installation and the themes: `theme`, a `ThemeChoice` that defaults to `light`, and `liteparse_install_asked`, a `bool` that defaults to `false`; both are read like the others, with a fallback to their default. Saving writes `settings.toml.tmp` next to the file and renames it over `settings.toml`, so a crash in the middle of a save cannot leave a truncated file (which would load as the defaults).

The settings window reports `UiAction::SettingsChanged` when an edit ends, not on every frame of a drag or every keystroke: when the mouse button is released, when a field loses the focus or Enter is pressed, and at once for a tick box, the language list or the appearance list. A valid text typed before an invalid ending is saved when the field is left. `OcriaApp` then writes the file, applies the theme, passes the new parallelism to the queue and checks `lit` again if its path changed.

## How do the themes work?

`src/theme.rs` holds three things. `ThemeChoice` is what the settings store: `Light` (the default), `Dark` or `System`, written to the TOML as `light`, `dark` or `system`; `ThemeChoice::ALL` gives the order of the list in the settings window. `Palette` lists every colour the app picks as documented constants, `Palette::LIGHT` and `Palette::DARK`, so no drawing code carries a colour of its own. `apply(ctx, choice)` installs the visuals built from both palettes with `Context::set_visuals_of`, then calls `set_theme` with the egui preference of the choice. `OcriaApp::with_places` calls it at startup and `settings_changed` after every edit, so a new choice shows at once.

`System` follows the operating system through egui, which uses dark when the system does not say. Drawing code asks `Palette::for_dark_mode(ui.visuals().dark_mode)`, so the drop zone and the colour of a finished row follow whichever theme is in use, `System` included.

The light palette is a white panel with a light blue drop zone: fill `#EAF3FF` and dashed border `#3B82F6`, which become `#D6E8FF` and `#1D4ED8` while files hover over the window or the pointer is on the zone. It also restyles the widgets of egui: blue-grey outlines on light controls and a blue selection. The dark palette keeps the dark visuals of egui and adds only the drop zone: fill `#1B222D` and border `#4C8DF6`, then `#1D2633` and `#7DB3FF`. A test ties the values it shares with egui to `Visuals::dark()`.

`contrast_ratio` computes the WCAG 2.x contrast ratio of two opaque colours. Unit tests in `src/theme.rs` require at least 4.5:1 for every text and background pair of both palettes and at least 3:1 for outlines and graphics. `tests/ui_theme.rs` renders the real screens with `egui_kittest` and holds the text and outlines that are actually drawn to the same limits: the main window, the banners, the settings and help windows and the tour callout in the light theme, and the drop zone in the dark theme.

## How do the file dialogs open?

The native dialogs of `rfd` block until they close, so each one runs on a thread of its own and answers through the channel of `OcriaApp`; one dialog is open at a time. `eframe::App::ui` receives the window as `eframe::Frame` and builds an empty `rfd::FileDialog` with `set_parent(&frame)` on every frame; each picker starts from a copy of it, so the dialog is a child of the app window: it opens in front of it and, where the platform has modal dialogs, blocks the window while it is open. `rfd` implements `Send` for `FileDialog`, so the crate needs no `unsafe`. `rfd` uses the parent on Windows and macOS and, on Linux, through the XDG desktop portal (the app asks for X11 when `DISPLAY` is set, so the handle is an X11 window).

## How does the demo tour work?

`src/tour.rs` is pure. `Tour` steps through four `TourStep` values (drop zone, format, destination, menu) with `Next`, `Back` and `Skip`. `simulated_states(elapsed)` returns the state of the three sample rows within a 5000 ms cycle. The overlay in `src/ui/tour_overlay.rs` only draws; it needs no process, file or network.

The overlay swallows the pointer only, so Tab and Enter could still activate the widgets under it. `OcriaApp::dispatch` therefore ignores every `UiAction` except `Tour(..)` while the tour is open (so even the menu's "Show demo" cannot restart it), and `add_files` refuses real files for the same reason.

## How do I build the app?

You need Rust 1.95 or later (the stable toolchain, edition 2024); `Cargo.toml` sets this minimum in `rust-version`.

**Ubuntu 22.04 and later.** Install the system libraries that the CI installs for egui's keyboard and X11 support:

```
sudo apt-get update
sudo apt-get install -y libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

No GTK package is needed, see "Why does the Ubuntu build need no GTK package?" below.

**Windows 10 and 11.** Install Rust with rustup and accept the Microsoft C++ build tools it asks for.

Then, on both systems:

```
cargo build --release
```

The binary is `target/release/ocria-nano-desktop`, or `ocria-nano-desktop.exe` on Windows. On Windows, release builds use the GUI subsystem, so no console window opens. Use `cargo install --path .` to install it into Cargo's `bin` folder. Set `RUST_LOG=debug` to see log output, since the app starts `env_logger`; on Windows, run a debug build (`cargo run`) for this, because a release build has no console.

To run the full app you also need `lit` and the model. The app offers to install both on its own, see the [user guide](user-guide.en.md).

## How do I run the tests?

The repository defines a Cargo alias in `.cargo/config.toml`: `cargo t` runs `cargo test --all-features`. The alias enables the `fake-lit` feature, which builds a test executable that stands in for `lit`.

| Layer | What it covers |
|---|---|
| Unit tests | Format, settings, intake, output paths, `build_args`, `AppState` reducers, i18n, tour |
| Queue tests | A fake `Converter` proves FIFO start order, the parallelism cap, failure isolation, name reservation (also after a failure), cancellation, live parallelism changes, that starting a job runs on the job thread, and that `shutdown` waits for the last `notify` of every thread |
| `LitConverter` tests | The `fake-lit` binary writes the output, fails on request or sleeps; the tests check unicode paths, the arguments `lit` receives, the last 20 stderr lines, missing output, spawn errors, cancellation in under 2 seconds and that a cancellation kills a grandchild process too |
| Setup tests | Detection of `lit` (candidates tried in the order configured file, `PATH`, folders of cargo), both LiteParse help texts, the `lit.cmd` of npm on Windows, an imitation of LLVM's `lit`, model states and the pull |
| Install tests | `fake-lit` copied as `cargo`: `tests/install.rs` checks the exact arguments, the progress lines, the stderr tail of a failure, a missing or unstartable `cargo`, and that a cancellation kills the whole process tree; `tests/ui_install.rs` drives `OcriaApp` through the dialog, **Not now**, the question waiting for the tour, a failed install and its retry, a missing `cargo`, cancelling and closing the window |
| Theme tests | `src/theme.rs` checks the palettes and their contrast ratios; `tests/ui_theme.rs` checks the colours painted by the real screens, the legibility of their text, the Appearance control in both languages and that a choice is stored and reported |
| UI tests | `egui_kittest` renders `show` from a `UiModel` and checks widgets, banner, menu, settings, help and tour; `ui_app.rs` also drives `OcriaApp` end to end with `fake-lit` |
| Signal test | `tests/termination_signal.rs` raises SIGTERM, SIGINT and SIGHUP inside its own process and checks that the flag is set and the UI is woken (Unix only); a frame test in `src/ui/app.rs` checks that the flag sends `ViewportCommand::Close` |
| Real `lit` | One test marked `#[ignore]` converts a sample PDF with a real `lit` and model when installed; it skips itself otherwise |

`fake-lit` is built from `src/bin/fake_lit.rs` and is never shipped. `tests/support/mod.rs` copies it into a temporary folder as `lit`, next to a `fake_lit.conf` file that selects its behaviour. To run the real conversion test on a machine that has `lit` and the model: `cargo test -- --ignored`.

Queue tests depend on timing. After changing `src/queue.rs`, run them several times in a row (Unix shell):

```
for i in 1 2 3 4 5; do cargo t queue || break; done
```

### How do I regenerate the screenshots?

The images in `docs/images` (`main-window.png`, `main-window.fr.png`, `main-window.dark.png` and `main-window.dark.fr.png`: light and dark theme, English and French) are drawn by an opt-in test. It renders the real window with `egui_kittest` and wgpu, so it needs a GPU or a software Vulkan driver (on Debian or Ubuntu: `apt-get install mesa-vulkan-drivers`). It lives in `tests/screenshots.rs`, behind the `screenshots` feature and marked `#[ignore]`: `cargo t` and the CI compile it but never run it. To rewrite the four images:

```
cargo test --features screenshots --test screenshots -- --ignored
```

`OCRIA_SCREENSHOT_DIR` writes them to another folder. Open every image before committing it: the window must be complete, the text readable, and the drop zone light blue on a white window in the light theme.

## What does the CI do?

`.github/workflows/ci.yml` runs on every push and pull request, on `ubuntu-latest` and `windows-latest`. Each job installs the Rust stable toolchain with rustfmt and clippy, restores the Cargo cache, installs the Ubuntu libraries listed above on Linux, then runs:

1. `cargo fmt --check`
2. `cargo clippy --all-targets --all-features -- -D warnings`
3. `cargo test --all-features`
4. `cargo build --release`

The release binary is uploaded as the artifact `ocria-nano-desktop-<os>`, and the upload fails if the file is missing (`if-no-files-found: error`). The workflow asks only for read access to the repository (`permissions: contents: read`).

## How do I make a release?

`.github/workflows/release.yml` builds the binaries and publishes them to a GitHub Release. To make a release:

1. Set `version` in `Cargo.toml` (and let `Cargo.lock` follow) and commit it on the commit you want to ship.
2. Push a tag named `v` plus that exact version, for example `git tag v0.1.0 && git push origin v0.1.0`. The workflow starts on tags that match `v*.*.*`, and on nothing else.

The workflow runs one job on `windows-latest` and one on `ubuntu-latest`; the first to fail stops the other (`fail-fast: true`). Each job installs the Rust stable toolchain, restores the Cargo cache, installs the Ubuntu libraries listed above on Linux, then:

1. checks that the tag equals `v` plus the first `version` of `Cargo.toml`; if not, the job fails before building, with the message `Tag <tag> != Cargo version v<version>`;
2. runs `cargo build --release --locked`, so the build uses the versions of `Cargo.lock`;
3. copies the binary to `ocria-nano-desktop-<tag>-windows-x86_64.exe` or `ocria-nano-desktop-<tag>-linux-x86_64` and writes the checksum next to it, with `sha256sum`, as the file of the same name plus `.sha256`;
4. publishes both files to the GitHub Release of the tag with `softprops/action-gh-release` (v3), which creates the release if it does not exist and generates its notes from the commits (`generate_release_notes: true`).

The workflow asks for write access to the repository contents (`permissions: contents: write`), which creating a release needs. The READMEs and the user guides send users to the Releases page. The binaries are not code-signed, and the project provides no installer (MSI or `.deb`) for now.

## How do I contribute?

- Write tests first: see the failing test fail for the right reason, then make it pass with the smallest change.
- Before each commit run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --all-features`. All three must pass without warnings.
- Do not use `unwrap()` or `expect()` outside tests and the bootstrap in `main.rs`, and do not write `unsafe` code; the library and the binary both declare `#![forbid(unsafe_code)]`.
- Write code, comments and commit messages in English. Every user-facing string goes through `i18n` with both an English and a French text.
- Do not skip or weaken a test to make a build pass.
- Update the English and the French documentation together when behaviour changes.

## Frequently asked questions

### Why does the app call the `lit` command instead of linking LiteParse?

Calling the CLI keeps the build light, lets the app follow LiteParse updates, and allows tests with a fake engine. Linking the `liteparse` crate would give one binary but a heavy native build (PDFium, ONNX Runtime, Tesseract) and an unverified API. The `Converter` trait isolates the choice, so a later swap does not touch the queue or the UI. Running the ONNX models directly was rejected because it would duplicate LiteParse.

### Why does the app pin the LiteParse version it installs?

The converter passes flags that were checked against the LiteParse 2.26.0 source (`--ocr-backend`, `--max-pages`, `--image-mode` and the others in the table above). A later release could rename or drop one. `LITEPARSE_VERSION` in `src/engine/install.rs` therefore pins the installation with `--version =2.26.0`, and `--locked` makes cargo use the dependency versions that the LiteParse crate published. Raise the constant only after re-checking every flag. The detection accepts a LiteParse of any version that is already on the computer: it checks the help text, not the version.

### Why does the app ask before it runs `cargo install`?

The command downloads and compiles for several minutes and writes into the cargo folders, the caches of the user and a temporary folder. The app therefore asks once, shows the command that will run and records the answer in `liteparse_install_asked`; nothing runs without a click, and the banner keeps the button for those who answered **Not now**. The command is fixed: the app builds no shell line, and tests pin both the text shown in the dialog and the arguments that `cargo` receives.

### How can the tests run without LiteParse or the model?

The `fake-lit` feature builds a small executable that answers `--help`, `--version`, `models list`, `models pull ocria-nano` and `parse` like `lit` does. A `fake_lit.conf` file next to it picks the help text (LiteParse from cargo or npm, or LLVM), the model state and the behaviour of the pull; `parse` reacts to the content of its input file (`FAIL`, `SLEEP`, `TREE` which sleeps after starting a grandchild process, `NOOUT`, anything else succeeds). The tests copy it to a temporary directory and point `LitConverter` or the setup functions at it. Copied as `cargo`, the same executable answers `install liteparse …` like `cargo install`: it writes its arguments to `cargo_install.args` and its working directory to `cargo_install.cwd`, prints cargo-like progress, and installs itself as `lit` next to itself; `install=fail` in `fake_lit.conf` makes it fail after 25 lines and `install=sleep` makes it wait with a grandchild process. Only the optional real-`lit` test needs the real tool.

### How do I add or change a user-facing string?

Add a variant to `Msg` in `src/i18n.rs` and fill both tuple elements in `t`. The compiler rejects the change until both languages exist. Add a test if the string has a helper with values.

### Why does the window go through X11 on Linux?

winit 0.30 reports dropped files on its X11 backend only; its Wayland backend has no drag-and-drop support. On Ubuntu's default Wayland session a native window would therefore ignore files dragged from the file manager. `prefer_x11` in `src/main.rs` (an `event_loop_builder` hook of `eframe::NativeOptions`) forces the X11 backend, which runs through XWayland, whenever `DISPLAY` is set. Without `DISPLAY` winit keeps its default and the app still opens, with click-to-browse only. The Wayland feature itself cannot be switched off in `Cargo.toml`: eframe's `accesskit` feature enables `winit/wayland` through `accesskit_winit`. The direct `winit` dependency, limited to Linux, exists only to import `EventLoopBuilderExtX11`.

### Why are the child processes started as groups?

A launcher script of `lit` can start another process. Killing only the launcher would leave the real parser running after the app closed. A process group on Linux and a Job Object on Windows make the kill reach the whole tree.

### Why does the Ubuntu build need no GTK package?

The file dialogs come from `rfd` 0.18 with its default backend, `xdg-portal`. At run time it asks `xdg-desktop-portal` for the pickers over D-Bus (it loads `libdbus` itself) and uses `zenity` instead if the portal is not available. Only the optional `gtk3` backend would link GTK, and `Cargo.lock` holds no `gtk` crate. The release binary links nothing but the C library; the windowing, OpenGL and font libraries are loaded at run time. That is why the CI list holds no `libgtk-3-dev`.
