//! [`OcriaApp`]: wires what [`show`](super::show) reports to the conversion queue, the engine
//! checks, the model download, the native file dialogs and the settings file.
//!
//! Everything slow runs on background threads that answer through a channel and wake the UI with
//! `request_repaint`, so the window never waits for them.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use egui::Ui;

use super::{UiAction, UiModel, show};
use crate::app_state::EngineStatus;
use crate::engine::install::{InstallError, install_liteparse};
use crate::engine::lit::LitConverter;
use crate::engine::search::SearchPlaces;
use crate::engine::setup::{LitStatus, ModelStatus, PullError, detect_engine_in, pull_model};
use crate::engine::{CancelToken, ConversionError, ConversionRequest, Converter};
use crate::i18n::{Msg, t};
use crate::queue::{JobEvent, Queue};
use crate::settings::Settings;
use crate::signals::{self, TerminationRequest};
use crate::theme;
use crate::tour::{Tour, TourEvent, TourOutcome};

/// How long the notice about refused files stays on screen.
const NOTICE_DURATION: Duration = Duration::from_secs(6);

/// An answer from a background thread.
enum Background {
    /// [`detect_engine`] finished; `check` numbers the request so that outdated answers are dropped.
    EngineChecked {
        check: u64,
        lit: LitStatus,
        model: ModelStatus,
    },
    /// A progress line of `lit models pull`.
    PullProgress(String),
    /// `lit models pull` ended.
    PullFinished(Result<(), PullError>),
    /// A progress line of `cargo install liteparse`.
    InstallProgress(String),
    /// `cargo install liteparse` ended.
    InstallFinished(Result<(), InstallError>),
    /// The file picker closed; empty when it was cancelled.
    FilesPicked(Vec<PathBuf>),
    /// The folder picker closed; `None` when it was cancelled.
    DestinationPicked(Option<PathBuf>),
    /// The picker of the `lit` executable closed; `None` when it was cancelled.
    LitPicked(Option<PathBuf>),
}

/// Sends answers to the UI thread and wakes it up.
#[derive(Clone)]
struct Mailbox {
    sender: Sender<Background>,
    ctx: egui::Context,
}

impl Mailbox {
    fn send(&self, message: Background) {
        // A closed channel means the app is gone: nobody needs the answer.
        if self.sender.send(message).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

/// The `lit` executable found by the last engine check, shared with the conversion threads.
#[derive(Clone, Default)]
struct LitProgram(Arc<Mutex<Option<PathBuf>>>);

impl LitProgram {
    fn get(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, program: Option<PathBuf>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = program;
    }
}

impl Converter for LitProgram {
    fn convert(
        &self,
        request: &ConversionRequest,
        cancel: &CancelToken,
    ) -> Result<(), ConversionError> {
        match self.get() {
            Some(program) => LitConverter::new(program).convert(request, cancel),
            None => Err(ConversionError::LitUnavailable),
        }
    }
}

/// A background thread that can be stopped: the model download or the LiteParse installation.
struct Worker {
    cancel: CancelToken,
    thread: JoinHandle<()>,
}

impl Worker {
    /// Cancels the work and waits until the thread ended.
    fn stop(self) {
        self.cancel.cancel();
        // A panicking thread has nothing left to clean up.
        let _ = self.thread.join();
    }
}

/// The application: the screen model, the conversion queue and the background work around them.
pub struct OcriaApp {
    model: UiModel,
    queue: Queue,
    job_events: Receiver<JobEvent>,
    inbox: Receiver<Background>,
    mailbox: Mailbox,
    lit_program: LitProgram,
    settings_path: Option<PathBuf>,
    /// Number of the latest engine check; answers carrying another number are outdated.
    engine_check: u64,
    /// The `lit_path` setting the latest engine check used.
    checked_lit_path: Option<PathBuf>,
    /// The running `lit models pull`.
    pull: Option<Worker>,
    /// The running `cargo install liteparse`.
    liteparse_install: Option<Worker>,
    /// Where `cargo` and `lit` are looked for.
    places: SearchPlaces,
    dialog_open: bool,
    /// An empty dialog that already belongs to the application window, refreshed every frame.
    ///
    /// Each picker starts from a copy, so it opens in front of the window and blocks it. Without
    /// a window (the tests) it is a plain dialog.
    dialog_parent: rfd::FileDialog,
    /// When the notice about refused files goes away; `None` while there is no such notice.
    notice_expires: Option<Instant>,
    /// Set by SIGTERM, SIGINT and SIGHUP; never set when nothing listens for them.
    termination: TerminationRequest,
}

impl OcriaApp {
    /// Loads the settings from the OS config directory, applies their theme, starts the engine
    /// check and makes the termination signals close the window.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings_path = Settings::default_path();
        let settings = settings_path
            .as_deref()
            .map(Settings::load_from)
            .unwrap_or_default();
        let mut app = Self::with_settings(cc.egui_ctx.clone(), settings, settings_path);
        let ctx = cc.egui_ctx.clone();
        match signals::watch(move || ctx.request_repaint()) {
            Ok(request) => app.termination = request,
            Err(error) => log::warn!("cannot listen for the termination signals: {error}"),
        }
        app
    }

    /// Like [`new`](Self::new) with the settings and their file given.
    pub fn with_settings(
        ctx: egui::Context,
        settings: Settings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        Self::with_places(ctx, settings, settings_path, SearchPlaces::from_env())
    }

    /// Like [`with_settings`](Self::with_settings) with the places where `cargo` and `lit` are
    /// looked for given, instead of those of the process.
    pub fn with_places(
        ctx: egui::Context,
        settings: Settings,
        settings_path: Option<PathBuf>,
        places: SearchPlaces,
    ) -> Self {
        theme::apply(&ctx, settings.theme);
        let lit_program = LitProgram::default();
        let notify: Arc<dyn Fn() + Send + Sync> = {
            let ctx = ctx.clone();
            Arc::new(move || ctx.request_repaint())
        };
        let (queue, job_events) =
            Queue::new(Arc::new(lit_program.clone()), settings.parallelism, notify);
        let (sender, inbox) = mpsc::channel();
        let mut app = Self {
            model: UiModel::new(settings),
            queue,
            job_events,
            inbox,
            mailbox: Mailbox { sender, ctx },
            lit_program,
            settings_path,
            engine_check: 0,
            checked_lit_path: None,
            pull: None,
            liteparse_install: None,
            places,
            dialog_open: false,
            dialog_parent: rfd::FileDialog::new(),
            notice_expires: None,
            termination: TerminationRequest::default(),
        };
        app.check_engine();
        // The tour runs on the first launch, and again whenever the user asks for it.
        if !app.model.settings.demo_tour_seen {
            app.start_tour();
        }
        app
    }

    /// What the screen shows.
    pub fn model(&self) -> &UiModel {
        &self.model
    }

    /// What the screen shows, for callers that edit it (tests, the settings window).
    pub fn model_mut(&mut self) -> &mut UiModel {
        &mut self.model
    }

    /// Runs one frame: takes in what the background threads reported, draws, applies the actions.
    pub fn update(&mut self, ui: &mut Ui) {
        self.receive();
        if self.termination.is_requested() {
            // A normal close, so that `on_exit` stops the running `lit` processes.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(left) = self.expire_notice(Instant::now()) {
            // Nothing else wakes an idle window up to take the notice away.
            ui.ctx().request_repaint_after(left);
        }
        let actions = show(ui, &mut self.model);
        if !actions.is_empty() {
            // The effects of an action appear in the next frame, so make sure there is one.
            ui.ctx().request_repaint();
        }
        for action in actions {
            self.dispatch(action);
        }
    }

    /// Does what `action` asks for.
    ///
    /// While the demo tour is open only its own buttons count: the overlay blocks the pointer, not
    /// the keyboard, so Tab and Enter can still activate the widgets below it (the menu's "Show
    /// demo" included, which would silently restart the tour).
    pub fn dispatch(&mut self, action: UiAction) {
        if self.model.tour.is_some() && !matches!(action, UiAction::Tour(_)) {
            return;
        }
        match action {
            UiAction::AddFiles(paths) => self.add_files(&paths),
            UiAction::BrowseFiles => self.browse_files(),
            UiAction::ChooseDestination => self.choose_destination(),
            UiAction::ChooseLitPath => self.choose_lit_path(),
            UiAction::SetFormat(format) => {
                self.model.settings.output_format = format;
                self.save_settings();
            }
            UiAction::ClearFinished => self.model.state.clear_finished(),
            UiAction::RevealOutput(output) => reveal(&output),
            UiAction::InstallModel => self.install_model(),
            UiAction::InstallLiteParse => self.install_liteparse(),
            // "Not now" settles the question as well: it is never asked again.
            UiAction::SkipLiteParseInstall => self.mark_install_asked(),
            UiAction::CancelLiteParseInstall => self.cancel_liteparse_install(),
            UiAction::RecheckEngine => self.check_engine(),
            UiAction::OpenSettings => self.model.settings_open = true,
            UiAction::OpenHelp => self.model.help_open = true,
            UiAction::StartTour => self.start_tour(),
            UiAction::Tour(event) => self.tour_event(event),
            UiAction::SettingsChanged => self.settings_changed(),
        }
    }

    /// Cancels the running conversions, the model download and the LiteParse installation and
    /// waits until they ended. Safe to call more than once.
    pub fn shutdown(&mut self) {
        if let Some(pull) = self.pull.take() {
            pull.stop();
        }
        if let Some(install) = self.liteparse_install.take() {
            install.stop();
        }
        self.queue.shutdown();
    }

    /// Applies the queue events and the background answers received since the last frame.
    fn receive(&mut self) {
        while let Ok(event) = self.job_events.try_recv() {
            self.model.state.apply(event);
        }
        while let Ok(message) = self.inbox.try_recv() {
            self.handle(message);
        }
    }

    fn handle(&mut self, message: Background) {
        match message {
            Background::EngineChecked { check, lit, model } => {
                if check == self.engine_check {
                    self.lit_program.set(match &lit {
                        LitStatus::Found { program, .. } => Some(program.clone()),
                        _ => None,
                    });
                    self.model.state.set_engine(lit, model);
                }
            }
            Background::PullProgress(line) => {
                if let EngineStatus::Installing { last_line } = &mut self.model.state.engine {
                    *last_line = line;
                }
            }
            Background::PullFinished(result) => {
                if let Some(pull) = self.pull.take() {
                    // The thread sent this as its last act.
                    let _ = pull.thread.join();
                }
                match result {
                    Ok(()) => self.check_engine(),
                    Err(error) => {
                        self.model.state.engine = EngineStatus::InstallFailed {
                            message: error.message,
                        };
                    }
                }
            }
            Background::InstallProgress(line) => {
                let line = line.trim();
                if let EngineStatus::InstallingLiteParse { last_line } =
                    &mut self.model.state.engine
                    && !line.is_empty()
                {
                    line.clone_into(last_line);
                }
            }
            Background::InstallFinished(result) => {
                if let Some(install) = self.liteparse_install.take() {
                    // The thread sent this as its last act.
                    let _ = install.thread.join();
                }
                match result {
                    // Either way, what is installed now is for the detection to say.
                    Ok(()) | Err(InstallError::Cancelled) => self.check_engine(),
                    Err(InstallError::CargoMissing) => {
                        self.model.state.engine = EngineStatus::CargoMissing;
                    }
                    Err(InstallError::Failed { message }) => {
                        self.model.state.engine = EngineStatus::LiteParseInstallFailed { message };
                    }
                }
            }
            Background::FilesPicked(paths) => {
                self.dialog_open = false;
                self.add_files(&paths);
            }
            Background::DestinationPicked(folder) => {
                self.dialog_open = false;
                if let Some(folder) = folder {
                    self.model.settings.destination = folder;
                    self.save_settings();
                }
            }
            Background::LitPicked(file) => {
                self.dialog_open = false;
                if let Some(file) = file {
                    self.model.settings.lit_path = Some(file);
                    self.settings_changed();
                }
            }
        }
    }

    fn add_files(&mut self, paths: &[PathBuf]) {
        // Real files never mix with the simulated batch of the tour.
        if self.model.tour.is_some() {
            return;
        }
        for (id, spec) in self.model.state.add_files(paths, &self.model.settings) {
            self.queue.submit(id, spec);
        }
        self.notice_expires = self
            .model
            .state
            .notice
            .map(|_| Instant::now() + NOTICE_DURATION);
    }

    /// Removes the notice about refused files once it was shown long enough.
    ///
    /// Returns how long it still has to stay, `None` when there is no notice.
    fn expire_notice(&mut self, now: Instant) -> Option<Duration> {
        let expires = self.notice_expires?;
        match expires.checked_duration_since(now) {
            Some(left) if !left.is_zero() => Some(left),
            _ => {
                self.model.state.notice = None;
                self.notice_expires = None;
                None
            }
        }
    }

    /// Starts detecting `lit` and the model on a worker thread.
    fn check_engine(&mut self) {
        self.engine_check += 1;
        self.checked_lit_path = self.model.settings.lit_path.clone();
        self.model.state.engine = EngineStatus::Checking;
        let check = self.engine_check;
        let configured = self.model.settings.lit_path.clone();
        let places = self.places.clone();
        let mailbox = self.mailbox.clone();
        let started = spawn("engine-check", move || {
            let (lit, model) = detect_engine_in(configured.as_deref(), &places);
            mailbox.send(Background::EngineChecked { check, lit, model });
        });
        if started.is_none() {
            // Nothing could be detected: the banner offers the retry instead of "Checking…" forever.
            self.model
                .state
                .set_engine(LitStatus::NotFound, ModelStatus::Missing);
        }
    }

    /// Starts `lit models pull ocria-nano` on a worker thread.
    fn install_model(&mut self) {
        if self.pull.is_some() {
            return;
        }
        let Some(program) = self.lit_program.get() else {
            return;
        };
        // A check that is still running would report a state the download is about to change.
        self.engine_check += 1;
        self.model.state.engine = EngineStatus::Installing {
            last_line: String::new(),
        };
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let mailbox = self.mailbox.clone();
        let thread = spawn("model-pull", move || {
            let result = pull_model(&program, &token, |line| {
                mailbox.send(Background::PullProgress(line.to_owned()));
            });
            mailbox.send(Background::PullFinished(result));
        });
        match thread {
            Some(thread) => self.pull = Some(Worker { cancel, thread }),
            None => {
                self.model.state.engine = EngineStatus::InstallFailed {
                    message: t(self.model.settings.language, Msg::InstallThreadFailed).into(),
                };
            }
        }
    }

    /// Starts `cargo install liteparse …` on a worker thread.
    ///
    /// Only the user's click gets here (the dialog of the first launch or the banner button), so
    /// it also settles the question: it is never asked again.
    fn install_liteparse(&mut self) {
        self.mark_install_asked();
        if self.liteparse_install.is_some() {
            return;
        }
        // A check that is still running would report a state the installation is about to change.
        self.engine_check += 1;
        self.model.state.engine = EngineStatus::InstallingLiteParse {
            last_line: String::new(),
        };
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let places = self.places.clone();
        let mailbox = self.mailbox.clone();
        let thread = spawn("liteparse-install", move || {
            let result = install_liteparse(&places, &token, |line| {
                mailbox.send(Background::InstallProgress(line.to_owned()));
            });
            mailbox.send(Background::InstallFinished(result));
        });
        match thread {
            Some(thread) => self.liteparse_install = Some(Worker { cancel, thread }),
            None => {
                self.model.state.engine = EngineStatus::LiteParseInstallFailed {
                    message: t(self.model.settings.language, Msg::LiteParseThreadFailed).into(),
                };
            }
        }
    }

    /// Remembers, on disk too, that the user was asked about installing LiteParse.
    fn mark_install_asked(&mut self) {
        if !self.model.settings.liteparse_install_asked {
            self.model.settings.liteparse_install_asked = true;
            self.save_settings();
        }
    }

    /// Stops the running LiteParse installation, if any; its thread then reports the end.
    fn cancel_liteparse_install(&self) {
        if let Some(install) = &self.liteparse_install {
            install.cancel.cancel();
        }
    }

    fn browse_files(&mut self) {
        self.open_dialog(|dialog| {
            let picked = dialog.add_filter("PDF", &["pdf", "PDF"]).pick_files();
            Background::FilesPicked(picked.unwrap_or_default())
        });
    }

    fn choose_destination(&mut self) {
        let start = self.model.settings.destination.clone();
        self.open_dialog(move |dialog| {
            let folder = dialog.set_directory(start).pick_folder();
            Background::DestinationPicked(folder)
        });
    }

    fn choose_lit_path(&mut self) {
        let start = self
            .model
            .settings
            .lit_path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        self.open_dialog(move |mut dialog| {
            if let Some(folder) = start {
                dialog = dialog.set_directory(folder);
            }
            Background::LitPicked(dialog.pick_file())
        });
    }

    /// Runs a native dialog on its own thread so that the window keeps drawing; one at a time.
    ///
    /// `pick` receives the dialog to configure and show.
    fn open_dialog(&mut self, pick: impl FnOnce(rfd::FileDialog) -> Background + Send + 'static) {
        if self.dialog_open {
            return;
        }
        let mailbox = self.mailbox.clone();
        let dialog = self.dialog_parent.clone();
        self.dialog_open = spawn("file-dialog", move || mailbox.send(pick(dialog))).is_some();
    }

    /// Opens the demo tour on its first step.
    fn start_tour(&mut self) {
        // The windows could cover the widgets the tour points at.
        self.model.settings_open = false;
        self.model.help_open = false;
        self.model.tour = Some((Tour::default(), Instant::now()));
    }

    fn tour_event(&mut self, event: TourEvent) {
        let Some((tour, _)) = &mut self.model.tour else {
            return;
        };
        if tour.handle(event) == TourOutcome::Finished {
            self.model.tour = None;
            self.model.settings.demo_tour_seen = true;
            self.save_settings();
        }
    }

    /// Saves, applies the new theme and parallelism and detects `lit` again if its path changed.
    fn settings_changed(&mut self) {
        self.save_settings();
        theme::apply(&self.mailbox.ctx, self.model.settings.theme);
        self.queue.set_parallelism(self.model.settings.parallelism);
        let lit_path_changed = self.model.settings.lit_path != self.checked_lit_path;
        // While the model downloads or LiteParse installs, that work decides what happens next.
        if lit_path_changed && self.pull.is_none() && self.liteparse_install.is_none() {
            self.check_engine();
        }
    }

    fn save_settings(&self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        if let Err(error) = self.model.settings.save_to(path) {
            log::warn!("cannot save the settings to {}: {error}", path.display());
        }
    }
}

impl Drop for OcriaApp {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl eframe::App for OcriaApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // `rfd` keeps the window handle inside the dialog and implements `Send` for it, so the
        // dialog can be built here and shown on its own thread without any `unsafe` of ours.
        self.dialog_parent = rfd::FileDialog::new().set_parent(&*frame);
        self.update(ui);
    }

    fn on_exit(&mut self) {
        self.shutdown();
        self.save_settings();
    }
}

/// Shows the folder that holds `output` in the system file manager.
fn reveal(output: &Path) {
    let folder = output.parent().unwrap_or(output);
    if let Err(error) = open::that_detached(folder) {
        log::warn!("cannot open {}: {error}", folder.display());
    }
}

/// Runs `work` on a new named thread; `None` (after logging) if the thread cannot be created.
fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> Option<JoinHandle<()>> {
    match thread::Builder::new().name(name.to_owned()).spawn(work) {
        Ok(handle) => Some(handle),
        Err(error) => {
            log::error!("cannot start the {name} thread: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{JobRow, JobState};
    use crate::format::OutputFormat;
    use crate::queue::JobId;
    use crate::theme::ThemeChoice;

    /// An app whose own engine check can no longer answer: the tests send the answers themselves.
    fn app_without_engine_check() -> OcriaApp {
        // A first launch opens the demo tour, which ignores dropped files.
        let settings = Settings {
            demo_tour_seen: true,
            ..Settings::default()
        };
        let mut app = OcriaApp::with_places(
            egui::Context::default(),
            settings,
            None,
            SearchPlaces::default(),
        );
        // `with_places` started check number 1. Renumber, so that its answer is outdated.
        app.engine_check = 10;
        app.model.state.engine = EngineStatus::Checking;
        app
    }

    /// A finished job, which only `ClearFinished` removes.
    fn finished_row() -> JobRow {
        JobRow {
            id: JobId(1),
            input: PathBuf::from("/in/a.pdf"),
            state: JobState::Done {
                output: PathBuf::from("/out/a.md"),
            },
        }
    }

    fn lit_found() -> LitStatus {
        LitStatus::Found {
            program: PathBuf::from("/usr/bin/lit"),
            version: "2.26.0".into(),
        }
    }

    fn model_installed() -> ModelStatus {
        ModelStatus::Installed {
            version: "1.5.2".into(),
        }
    }

    /// An app with a ready engine that has a text file to refuse.
    fn app_with_a_refused_file() -> (OcriaApp, tempfile::TempDir) {
        let mut app = app_without_engine_check();
        app.model.state.engine = EngineStatus::Ready {
            version: "2.26.0".into(),
        };
        let dir = tempfile::tempdir().expect("tempdir");
        let note = dir.path().join("note.txt");
        std::fs::write(&note, "not a PDF").expect("write the file");
        app.add_files(&[note]);
        (app, dir)
    }

    #[test]
    fn the_ignored_notice_stays_for_a_while() {
        let before = Instant::now();
        let (mut app, _dir) = app_with_a_refused_file();
        assert!(app.model.state.notice.is_some());

        let almost_over = before + NOTICE_DURATION - Duration::from_millis(1);
        let left = app.expire_notice(almost_over);

        assert!(app.model.state.notice.is_some());
        assert!(left.is_some_and(|left| left <= NOTICE_DURATION), "{left:?}");
    }

    #[test]
    fn the_ignored_notice_goes_away_when_its_time_is_up() {
        let (mut app, _dir) = app_with_a_refused_file();

        let left = app.expire_notice(Instant::now() + NOTICE_DURATION);

        assert_eq!(app.model.state.notice, None);
        assert_eq!(left, None);
    }

    /// An app with a ready engine and an open demo tour, and a folder with a PDF and a text file.
    fn app_touring_with_files() -> (OcriaApp, tempfile::TempDir, Vec<PathBuf>) {
        let mut app = app_without_engine_check();
        app.model.state.engine = EngineStatus::Ready {
            version: "2.26.0".into(),
        };
        app.dispatch(UiAction::StartTour);
        let dir = tempfile::tempdir().expect("tempdir");
        let files = ["a.pdf", "note.txt"].map(|name| {
            let path = dir.path().join(name);
            std::fs::write(&path, "content").expect("write the file");
            path
        });
        (app, dir, files.to_vec())
    }

    #[test]
    fn files_picked_during_the_tour_are_ignored() {
        let (mut app, _dir, files) = app_touring_with_files();
        app.dialog_open = true;
        app.mailbox.send(Background::FilesPicked(files));

        app.receive();

        // The picker is over, but the real files never mix with the simulated batch.
        assert!(!app.dialog_open);
        assert!(app.model.state.jobs.is_empty());
        assert_eq!(app.model.state.notice, None);
        assert_eq!(app.expire_notice(Instant::now()), None);
        app.shutdown();
    }

    #[test]
    fn a_tour_only_obeys_its_own_buttons() {
        let (mut app, _dir, files) = app_touring_with_files();
        let before = app.model.settings.clone();
        app.model.state.jobs.push(finished_row());

        // Tab and Enter reach the widgets below the overlay, which blocks the pointer only.
        for action in [
            UiAction::AddFiles(files),
            UiAction::SetFormat(OutputFormat::Json),
            UiAction::ChooseDestination,
            UiAction::ClearFinished,
            UiAction::OpenSettings,
            UiAction::OpenHelp,
            UiAction::SettingsChanged,
            UiAction::InstallLiteParse,
            UiAction::SkipLiteParseInstall,
            UiAction::CancelLiteParseInstall,
        ] {
            app.dispatch(action);
        }

        assert_eq!(app.model.settings, before);
        assert!(app.liteparse_install.is_none());
        assert!(!app.dialog_open);
        assert!(!app.model.settings_open && !app.model.help_open);
        assert_eq!(app.model.state.jobs, vec![finished_row()]);
        assert!(app.model.tour.is_some());
        app.shutdown();
    }

    #[test]
    fn the_tour_buttons_still_work_and_the_other_actions_come_back_after_it() {
        let (mut app, _dir, _files) = app_touring_with_files();

        app.dispatch(UiAction::Tour(TourEvent::Next));
        assert!(app.model.tour.is_some());
        app.dispatch(UiAction::Tour(TourEvent::Skip));
        assert!(app.model.tour.is_none());

        app.dispatch(UiAction::SetFormat(OutputFormat::Json));
        app.dispatch(UiAction::OpenHelp);
        assert_eq!(app.model.settings.output_format, OutputFormat::Json);
        assert!(app.model.help_open);
        app.shutdown();
    }

    #[test]
    fn a_clean_drop_removes_the_notice_and_its_timer() {
        let (mut app, dir) = app_with_a_refused_file();
        let pdf = dir.path().join("a.pdf");
        std::fs::write(&pdf, "%PDF-1.4").expect("write the file");

        app.add_files(&[pdf]);

        assert_eq!(app.model.state.notice, None);
        assert_eq!(app.expire_notice(Instant::now()), None);
        app.shutdown();
    }

    #[test]
    fn a_conversion_without_a_known_lit_says_so_in_a_typed_error() {
        let request = ConversionRequest {
            input: PathBuf::from("/in/a.pdf"),
            output: PathBuf::from("/out/a.md"),
            format: OutputFormat::Markdown,
            ocr_language: "eng".into(),
            target_pages: None,
            password: None,
        };

        let result = LitProgram::default().convert(&request, &CancelToken::new());

        // The text of the error is the job list's to translate, not this thread's.
        assert_eq!(result, Err(ConversionError::LitUnavailable));
    }

    #[test]
    fn a_new_app_starts_by_checking_the_engine() {
        // The harness of the integration tests draws a frame on creation, which may already take
        // in the answer of a fast check: this is the only place where the first state is certain.
        let app = OcriaApp::with_places(
            egui::Context::default(),
            Settings::default(),
            None,
            SearchPlaces::default(),
        );

        assert_eq!(app.model.state.engine, EngineStatus::Checking);
        assert_eq!(app.engine_check, 1);
    }

    #[test]
    fn the_latest_engine_answer_is_applied() {
        let mut app = app_without_engine_check();
        app.mailbox.send(Background::EngineChecked {
            check: 10,
            lit: lit_found(),
            model: model_installed(),
        });

        app.receive();

        assert_eq!(
            app.model.state.engine,
            EngineStatus::Ready {
                version: "2.26.0".into()
            }
        );
        assert_eq!(app.lit_program.get(), Some(PathBuf::from("/usr/bin/lit")));
    }

    #[test]
    fn an_outdated_engine_answer_is_dropped() {
        let mut app = app_without_engine_check();
        app.mailbox.send(Background::EngineChecked {
            check: 9,
            lit: lit_found(),
            model: model_installed(),
        });

        app.receive();

        assert_eq!(app.model.state.engine, EngineStatus::Checking);
        assert_eq!(app.lit_program.get(), None);
    }

    #[test]
    fn a_chosen_lit_program_is_stored_saved_and_detected() {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings_path = dir.path().join("settings.toml");
        let settings = Settings {
            demo_tour_seen: true,
            ..Settings::default()
        };
        let mut app = OcriaApp::with_places(
            egui::Context::default(),
            settings,
            Some(settings_path.clone()),
            SearchPlaces::default(),
        );
        app.engine_check = 10;
        let lit = dir.path().join("lit");
        app.dialog_open = true;
        app.mailbox.send(Background::LitPicked(Some(lit.clone())));

        app.receive();

        assert!(!app.dialog_open);
        assert_eq!(app.model.settings.lit_path, Some(lit.clone()));
        assert_eq!(
            Settings::load_from(&settings_path).lit_path,
            Some(lit.clone())
        );
        // `lit` is looked for again, at its new place.
        assert_eq!(app.engine_check, 11);
        assert_eq!(app.checked_lit_path, Some(lit));
        app.shutdown();
    }

    /// An app on `ctx` whose settings choose `theme`, saved in a file inside `dir`.
    fn app_with_theme(
        ctx: &egui::Context,
        theme: ThemeChoice,
        dir: &tempfile::TempDir,
    ) -> (OcriaApp, PathBuf) {
        let settings_path = dir.path().join("settings.toml");
        let settings = Settings {
            theme,
            demo_tour_seen: true,
            ..Settings::default()
        };
        let app = OcriaApp::with_places(
            ctx.clone(),
            settings,
            Some(settings_path.clone()),
            SearchPlaces::default(),
        );
        (app, settings_path)
    }

    #[test]
    fn a_new_app_applies_the_theme_of_the_settings() {
        let dir = tempfile::tempdir().expect("tempdir");
        for (theme, dark) in [(ThemeChoice::Light, false), (ThemeChoice::Dark, true)] {
            let ctx = egui::Context::default();
            let (mut app, _) = app_with_theme(&ctx, theme, &dir);

            assert_eq!(ctx.global_style().visuals.dark_mode, dark, "{theme:?}");
            app.shutdown();
        }
    }

    #[test]
    fn choosing_another_theme_applies_it_at_once_and_saves_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let ctx = egui::Context::default();
        let (mut app, settings_path) = app_with_theme(&ctx, ThemeChoice::Light, &dir);
        assert!(!ctx.global_style().visuals.dark_mode);

        app.model.settings.theme = ThemeChoice::Dark;
        app.dispatch(UiAction::SettingsChanged);

        assert!(ctx.global_style().visuals.dark_mode);
        assert_eq!(Settings::load_from(&settings_path).theme, ThemeChoice::Dark);

        app.model.settings.theme = ThemeChoice::System;
        app.dispatch(UiAction::SettingsChanged);
        // egui falls back to dark while the system does not say.
        assert_eq!(
            ctx.options(|o| o.theme_preference),
            egui::ThemePreference::System
        );
        assert_eq!(
            Settings::load_from(&settings_path).theme,
            ThemeChoice::System
        );

        app.model.settings.theme = ThemeChoice::Light;
        app.dispatch(UiAction::SettingsChanged);
        assert!(!ctx.global_style().visuals.dark_mode);
        app.shutdown();
    }

    #[test]
    fn asking_for_the_tour_again_does_not_restart_it() {
        let (mut app, _dir, _files) = app_touring_with_files();
        app.dispatch(UiAction::Tour(TourEvent::Next));
        let step = app.model.tour.as_ref().map(|(tour, _)| tour.position());
        assert_eq!(step, Some((2, 4)));

        app.dispatch(UiAction::StartTour);

        let step = app.model.tour.as_ref().map(|(tour, _)| tour.position());
        assert_eq!(step, Some((2, 4)));
        app.shutdown();
    }

    #[test]
    fn starting_the_tour_closes_the_windows_that_would_hide_what_it_shows() {
        let mut app = app_without_engine_check();
        app.model.settings_open = true;
        app.model.help_open = true;

        app.dispatch(UiAction::StartTour);

        assert!(app.model.tour.is_some());
        assert!(!app.model.settings_open);
        assert!(!app.model.help_open);
        app.shutdown();
    }

    #[test]
    fn a_cancelled_lit_picker_changes_nothing() {
        let mut app = app_without_engine_check();
        app.dialog_open = true;
        app.mailbox.send(Background::LitPicked(None));

        app.receive();

        assert!(!app.dialog_open);
        assert_eq!(app.model.settings.lit_path, None);
        assert_eq!(app.engine_check, 10);
        assert_eq!(app.model.state.engine, EngineStatus::Checking);
    }

    /// Runs one frame of `app` and returns the commands it sent to the window.
    fn commands_of_a_frame(app: &mut OcriaApp) -> Vec<egui::ViewportCommand> {
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            app.update(ui);
        });
        // Nothing paints these frames: egui insists that the texture uploads are dealt with.
        output.textures_delta.clear();
        output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .clone()
    }

    #[test]
    fn a_termination_request_closes_the_window_so_that_lit_is_stopped() {
        let mut app = app_without_engine_check();
        assert!(!commands_of_a_frame(&mut app).contains(&egui::ViewportCommand::Close));

        app.termination.request();

        assert!(commands_of_a_frame(&mut app).contains(&egui::ViewportCommand::Close));
        app.shutdown();
    }

    #[test]
    fn starting_the_download_outdates_a_running_engine_check() {
        let mut app = app_without_engine_check();
        let program = PathBuf::from("/nonexistent/lit");
        app.lit_program.set(Some(program.clone()));
        app.install_model();
        // The answer of the check that was running when the download started.
        app.mailbox.send(Background::EngineChecked {
            check: 10,
            lit: lit_found(),
            model: model_installed(),
        });

        app.receive();

        assert!(!app.model.state.can_convert());
        assert_eq!(app.lit_program.get(), Some(program));
        app.shutdown();
    }

    /// An app that looks for programs in `places` only, whose own engine check can no longer
    /// answer, and whose settings file is in the returned folder.
    fn app_in(places: SearchPlaces) -> (OcriaApp, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = Settings {
            demo_tour_seen: true,
            ..Settings::default()
        };
        let settings_path = Some(dir.path().join("settings.toml"));
        let mut app =
            OcriaApp::with_places(egui::Context::default(), settings, settings_path, places);
        app.engine_check = 10;
        app.model.state.engine = EngineStatus::LitMissing;
        (app, dir)
    }

    fn saved_settings(dir: &tempfile::TempDir) -> Settings {
        Settings::load_from(&dir.path().join("settings.toml"))
    }

    /// Takes in what the background threads report until `done` holds.
    fn receive_until(app: &mut OcriaApp, done: impl Fn(&OcriaApp) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            app.receive();
            if done(app) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "timed out; {:?}",
                app.model.state.engine
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn not_now_is_remembered_and_installs_nothing() {
        let (mut app, dir) = app_in(SearchPlaces::default());
        assert!(!saved_settings(&dir).liteparse_install_asked);

        app.dispatch(UiAction::SkipLiteParseInstall);

        assert!(app.model.settings.liteparse_install_asked);
        assert!(saved_settings(&dir).liteparse_install_asked);
        assert!(app.liteparse_install.is_none());
        assert_eq!(app.model.state.engine, EngineStatus::LitMissing);
        assert_eq!(app.engine_check, 10);
    }

    #[test]
    fn validating_remembers_the_answer_and_starts_the_install() {
        let (mut app, dir) = app_in(SearchPlaces::default());

        app.dispatch(UiAction::InstallLiteParse);

        assert!(app.model.settings.liteparse_install_asked);
        assert!(saved_settings(&dir).liteparse_install_asked);
        assert!(app.liteparse_install.is_some());
        // The state changes at once; a check that was running would report an outdated state.
        assert_eq!(
            app.model.state.engine,
            EngineStatus::InstallingLiteParse {
                last_line: String::new()
            }
        );
        assert_eq!(app.engine_check, 11);
        app.shutdown();
    }

    #[test]
    fn without_cargo_the_install_ends_in_its_own_state() {
        let (mut app, _dir) = app_in(SearchPlaces::default());

        app.dispatch(UiAction::InstallLiteParse);
        receive_until(&mut app, |app| {
            !matches!(
                app.model.state.engine,
                EngineStatus::InstallingLiteParse { .. }
            )
        });

        assert_eq!(app.model.state.engine, EngineStatus::CargoMissing);
        assert!(app.liteparse_install.is_none());
        app.shutdown();
    }

    #[test]
    fn a_running_install_is_not_started_twice() {
        let (mut app, _dir) = app_in(SearchPlaces::default());

        app.dispatch(UiAction::InstallLiteParse);
        app.dispatch(UiAction::InstallLiteParse);

        assert_eq!(app.engine_check, 11);
        app.shutdown();
    }

    #[test]
    fn the_answer_of_an_engine_check_that_ran_during_the_install_is_dropped() {
        let (mut app, _dir) = app_in(SearchPlaces::default());
        app.dispatch(UiAction::InstallLiteParse);
        app.mailbox.send(Background::EngineChecked {
            check: 10,
            lit: lit_found(),
            model: model_installed(),
        });

        app.receive();

        assert!(!app.model.state.can_convert());
        assert_eq!(app.lit_program.get(), None);
        app.shutdown();
    }

    fn installing() -> EngineStatus {
        EngineStatus::InstallingLiteParse {
            last_line: String::new(),
        }
    }

    #[test]
    fn the_last_cargo_line_is_the_progress_line() {
        let (mut app, _dir) = app_in(SearchPlaces::default());
        app.model.state.engine = installing();

        for line in [
            "   Compiling serde v1.0.0",
            "",
            "  Compiling liteparse v2.26.0  ",
        ] {
            app.mailbox.send(Background::InstallProgress(line.into()));
        }
        app.receive();

        // Cargo indents its status words; a blank line says nothing.
        assert_eq!(
            app.model.state.engine,
            EngineStatus::InstallingLiteParse {
                last_line: "Compiling liteparse v2.26.0".into()
            }
        );
    }

    #[test]
    fn a_late_progress_line_does_not_change_another_state() {
        let (mut app, _dir) = app_in(SearchPlaces::default());

        app.mailbox
            .send(Background::InstallProgress("Compiling x".into()));
        app.receive();

        assert_eq!(app.model.state.engine, EngineStatus::LitMissing);
    }

    #[test]
    fn a_finished_install_checks_the_engine_again() {
        for result in [Ok(()), Err(InstallError::Cancelled)] {
            let (mut app, _dir) = app_in(SearchPlaces::default());
            app.model.state.engine = installing();
            app.mailbox
                .send(Background::InstallFinished(result.clone()));

            app.receive();

            assert_eq!(app.engine_check, 11, "{result:?}");
            assert_eq!(app.model.state.engine, EngineStatus::Checking, "{result:?}");
            app.shutdown();
        }
    }

    #[test]
    fn a_failed_install_keeps_what_cargo_said() {
        let (mut app, _dir) = app_in(SearchPlaces::default());
        app.model.state.engine = installing();
        app.mailbox
            .send(Background::InstallFinished(Err(InstallError::Failed {
                message: "error: failed to compile".into(),
            })));

        app.receive();

        assert_eq!(
            app.model.state.engine,
            EngineStatus::LiteParseInstallFailed {
                message: "error: failed to compile".into()
            }
        );
    }

    #[test]
    fn cancelling_without_an_install_changes_nothing() {
        let (mut app, _dir) = app_in(SearchPlaces::default());

        app.dispatch(UiAction::CancelLiteParseInstall);

        assert_eq!(app.model.state.engine, EngineStatus::LitMissing);
        assert_eq!(app.engine_check, 10);
    }

    #[test]
    fn a_new_lit_path_does_not_interrupt_the_install() {
        let (mut app, _dir) = app_in(SearchPlaces::default());
        app.dispatch(UiAction::InstallLiteParse);
        app.model.settings.lit_path = Some(PathBuf::from("/opt/lit"));

        app.dispatch(UiAction::SettingsChanged);

        // The installation decides what happens next, as the model download does.
        assert_eq!(app.engine_check, 11);
        assert!(matches!(
            app.model.state.engine,
            EngineStatus::InstallingLiteParse { .. } | EngineStatus::CargoMissing
        ));
        app.shutdown();
    }
}
