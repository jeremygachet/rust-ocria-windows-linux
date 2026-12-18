//! FIFO job queue with a live-adjustable cap on concurrent conversions.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::engine::{CancelToken, ConversionError, ConversionRequest, Converter};
use crate::format::OutputFormat;
use crate::output_path::next_free_path;

/// Identifies one job; chosen by the caller of [`Queue::submit`], who keeps it unique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub u64);

/// Everything needed to run one job, snapshotted when the file was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobSpec {
    /// The PDF to convert.
    pub input: PathBuf,
    /// Folder that receives the output file.
    pub destination: PathBuf,
    /// Output format.
    pub format: OutputFormat,
    /// OCR language code, e.g. `eng`.
    pub ocr_language: String,
    /// Page ranges such as `1-5,10`; `None` means every page.
    pub target_pages: Option<String>,
    /// Password of an encrypted PDF.
    pub password: Option<String>,
}

/// Why a job failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobError {
    /// The destination is no longer a folder when the job came up.
    DestinationMissing,
    /// The converter failed.
    Conversion(ConversionError),
}

/// Progress report of a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobEvent {
    /// The job began; `output` is the reserved output path.
    Started { id: JobId, output: PathBuf },
    /// The job finished and wrote `output`.
    Succeeded { id: JobId, output: PathBuf },
    /// The job failed.
    Failed { id: JobId, error: JobError },
    /// The job was cancelled while running.
    Cancelled { id: JobId },
}

/// FIFO queue running at most `parallelism` conversions at once.
///
/// Every job runs on its own thread. The queue reports progress as [`JobEvent`]s on a channel
/// and calls the `notify` callback after each event, so a UI can wake up and drain the channel.
///
/// The queue methods never touch the file system: checking the destination and reserving the
/// output name (which may stall on an unreachable network share) happen on the job threads.
pub struct Queue {
    shared: Arc<Shared>,
}

impl Queue {
    /// Creates a queue and the receiver of its events.
    ///
    /// `parallelism` is clamped to at least 1. `notify` runs on whichever thread produced the
    /// event, after the event was sent and with no internal lock held; it must neither block nor
    /// panic (a panic while a job is being admitted would leave its slot taken for good).
    pub fn new(
        converter: Arc<dyn Converter>,
        parallelism: usize,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> (Queue, Receiver<JobEvent>) {
        let (events, receiver) = mpsc::channel();
        let shared = Shared {
            state: Mutex::new(Inner {
                waiting: VecDeque::new(),
                running: HashMap::new(),
                reserved: HashSet::new(),
                parallelism: parallelism.max(1),
                closed: false,
                workers: 0,
                next_ticket: 0,
                serving: 0,
                emitted: 0,
                events,
            }),
            idle: Condvar::new(),
            turn: Condvar::new(),
            converter,
            notify,
        };
        (
            Queue {
                shared: Arc::new(shared),
            },
            receiver,
        )
    }

    /// Adds a job at the back of the queue; it starts as soon as a slot is free.
    ///
    /// Ignored once [`shutdown`](Self::shutdown) was called.
    pub fn submit(&self, id: JobId, spec: JobSpec) {
        self.shared.update(|shared, inner| {
            if !inner.closed {
                inner.waiting.push_back((id, spec));
                pump(shared, inner);
            }
        });
    }

    /// Changes the concurrency cap (at least 1).
    ///
    /// Raising it starts waiting jobs at once; lowering it never interrupts a running job, it
    /// only delays the next starts.
    pub fn set_parallelism(&self, n: usize) {
        self.shared.update(|shared, inner| {
            inner.parallelism = n.max(1);
            pump(shared, inner);
        });
    }

    /// Drops the waiting jobs, cancels the running ones and waits until their threads ended.
    ///
    /// Cancelled jobs report [`JobEvent::Cancelled`]; dropped jobs, and jobs that were still
    /// being admitted, report nothing. Safe to call more than once.
    pub fn shutdown(&self) {
        let mut inner = self.shared.lock();
        inner.closed = true;
        inner.waiting.clear();
        for cancel in inner.running.values() {
            cancel.cancel();
        }
        // Job threads waiting for their turn must see `closed` and give up.
        self.shared.turn.notify_all();
        let _idle = self
            .shared
            .idle
            .wait_while(inner, |inner| inner.workers > 0)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

/// State shared between the [`Queue`] handle and the job threads.
struct Shared {
    state: Mutex<Inner>,
    /// Signalled when a job thread has completely finished.
    idle: Condvar,
    /// Signalled when the next job may be admitted, and by `shutdown`.
    turn: Condvar,
    converter: Arc<dyn Converter>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

struct Inner {
    /// Accepted jobs not started yet, oldest first.
    waiting: VecDeque<(JobId, JobSpec)>,
    /// Jobs holding a slot (being admitted or converting), with the token that cancels them.
    running: HashMap<JobId, CancelToken>,
    /// [`reservation_key`]s of the output paths of running jobs, so that parallel jobs never
    /// pick the same name. Only the job whose turn it is adds to it.
    reserved: HashSet<String>,
    parallelism: usize,
    /// Set by `shutdown`: nothing starts any more.
    closed: bool,
    /// Job threads that have not finished yet (their last `notify` included).
    workers: usize,
    /// Turn number handed to the next job thread.
    next_ticket: u64,
    /// Turn number of the job that is admitted next: jobs are admitted one at a time, in the
    /// order their threads were created, which is the order of submission.
    serving: u64,
    /// Events sent since the last `Shared::update` flushed the notifications.
    emitted: usize,
    events: Sender<JobEvent>,
}

impl Inner {
    /// Sends `event`. Called under the lock, so events keep the order of the state changes.
    fn emit(&mut self, event: JobEvent) {
        // A closed receiver means nobody listens any more: the queue still drains normally.
        let _ = self.events.send(event);
        self.emitted += 1;
    }

    /// Frees the slot and the reserved output path of a job that ended.
    fn release(&mut self, id: JobId, output: &Path) {
        self.running.remove(&id);
        self.reserved.remove(&reservation_key(output));
    }
}

/// Key under which an output path is reserved: the path in lower case.
///
/// Windows and macOS file systems treat `Report.md` and `report.md` as one file, and `lit`
/// only writes its output at the very end, so two running jobs must not hold names that differ
/// only by case. On a case-sensitive file system this costs a harmless numeric suffix.
fn reservation_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        // The state stays consistent even if a thread panicked while holding the lock.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `change` under the lock, then calls `notify` once per event it emitted.
    fn update<R>(self: &Arc<Self>, change: impl FnOnce(&Arc<Self>, &mut Inner) -> R) -> R {
        let (result, emitted) = {
            let mut inner = self.lock();
            let result = change(self, &mut inner);
            (result, std::mem::take(&mut inner.emitted))
        };
        for _ in 0..emitted {
            (self.notify)();
        }
        result
    }
}

/// Counts a job thread as alive until it is dropped, also when the thread unwinds (a panicking
/// `notify`, say), so that `shutdown` can never wait for a thread that is gone.
struct WorkerGuard(Arc<Shared>);

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        self.0.lock().workers -= 1;
        // Only now, with the thread's last `notify` done, may `shutdown` consider it gone.
        self.0.idle.notify_all();
    }
}

/// Gives a thread to waiting jobs, oldest first, while a slot is free.
fn pump(shared: &Arc<Shared>, inner: &mut Inner) {
    while !inner.closed && inner.running.len() < inner.parallelism {
        let Some((id, spec)) = inner.waiting.pop_front() else {
            break;
        };
        start(shared, inner, id, spec);
    }
}

/// Takes a slot for the job and runs it on its own thread, which admits it and converts it.
fn start(shared: &Arc<Shared>, inner: &mut Inner, id: JobId, spec: JobSpec) {
    let cancel = CancelToken::new();
    let ticket = inner.next_ticket;
    let (worker, token) = (Arc::clone(shared), cancel.clone());
    let spawned = thread::Builder::new()
        .name(format!("convert-{}", id.0))
        .spawn(move || {
            let alive = WorkerGuard(worker);
            run_job(&alive.0, ticket, id, spec, &token);
        });
    match spawned {
        Ok(_) => {
            inner.next_ticket += 1;
            inner.workers += 1;
            inner.running.insert(id, cancel);
        }
        Err(error) => inner.emit(JobEvent::Failed {
            id,
            error: JobError::Conversion(ConversionError::Spawn(error.to_string())),
        }),
    }
}

/// Body of a job thread: get admitted, convert, report, free the slot and start the next job.
fn run_job(shared: &Arc<Shared>, ticket: u64, id: JobId, spec: JobSpec, cancel: &CancelToken) {
    let Some(output) = admit(shared, ticket, id, &spec) else {
        return;
    };
    let request = ConversionRequest {
        input: spec.input,
        output,
        format: spec.format,
        ocr_language: spec.ocr_language,
        target_pages: spec.target_pages,
        password: spec.password,
    };
    // A panicking converter must not leave the slot taken forever (shutdown would hang).
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        shared.converter.convert(&request, cancel)
    }))
    .unwrap_or_else(|_| {
        Err(ConversionError::Failed {
            code: None,
            stderr_tail: "the converter panicked".into(),
        })
    });

    shared.update(|shared, inner| {
        inner.release(id, &request.output);
        inner.emit(match result {
            Ok(()) => JobEvent::Succeeded {
                id,
                output: request.output.clone(),
            },
            Err(ConversionError::Cancelled) => JobEvent::Cancelled { id },
            Err(error) => JobEvent::Failed {
                id,
                error: JobError::Conversion(error),
            },
        });
        pump(shared, inner);
    });
}

/// Admits the job once every earlier job was admitted: checks that the destination is still a
/// folder, reserves the output path and announces [`JobEvent::Started`], or fails the job with
/// [`JobError::DestinationMissing`].
///
/// Admission is one job at a time, in submission order, so `Started` events and numbered names
/// follow that order. The file system is probed with no lock held, because it can be slow (a
/// network share): that delays the admission of the later jobs, never a caller of the queue.
/// Returns the reserved path, or `None` when the job ended here or the queue was shut down.
fn admit(shared: &Arc<Shared>, ticket: u64, id: JobId, spec: &JobSpec) -> Option<PathBuf> {
    let reserved = {
        let inner = shared.lock();
        let inner = shared
            .turn
            .wait_while(inner, |inner| !inner.closed && inner.serving != ticket)
            .unwrap_or_else(PoisonError::into_inner);
        if inner.closed {
            return None;
        }
        inner.reserved.clone()
    };

    // Nobody else reserves a path during our turn, and a path released meanwhile only costs a
    // harmless numeric suffix: the snapshot is enough to pick a path that is still free.
    let output = spec.destination.is_dir().then(|| {
        let stem = spec.input.file_stem().unwrap_or(OsStr::new("output"));
        next_free_path(
            &spec.destination,
            stem,
            spec.format.extension(),
            |candidate| candidate.exists() || reserved.contains(&reservation_key(candidate)),
        )
    });

    shared.update(|shared, inner| {
        if inner.closed {
            return None;
        }
        inner.serving += 1;
        shared.turn.notify_all();
        let Some(output) = output else {
            inner.running.remove(&id);
            inner.emit(JobEvent::Failed {
                id,
                error: JobError::DestinationMissing,
            });
            pump(shared, inner);
            return None;
        };
        inner.reserved.insert(reservation_key(&output));
        inner.emit(JobEvent::Started {
            id,
            output: output.clone(),
        });
        Some(output)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{CancelToken, ConversionRequest};
    use std::collections::HashSet;
    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    /// Generous upper bound for anything that should happen "soon" on a loaded machine.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// Duration of a job that must still be running when the test is done with it (shutdown
    /// cancels it at once).
    const LONG_JOB_MS: u64 = 60_000;

    /// Converter double: sleeps `delay` (honouring cancellation), then writes the output or fails.
    #[derive(Default)]
    struct FakeConverter {
        delay: Duration,
        fail_inputs: HashSet<PathBuf>,
        current: AtomicUsize,
        max_seen: AtomicUsize,
        started: Mutex<Vec<PathBuf>>,
    }

    impl FakeConverter {
        fn new(delay_ms: u64) -> Self {
            Self {
                delay: Duration::from_millis(delay_ms),
                ..Self::default()
            }
        }

        fn failing(delay_ms: u64, fail_inputs: &[&Path]) -> Self {
            Self {
                fail_inputs: fail_inputs.iter().map(|p| p.to_path_buf()).collect(),
                ..Self::new(delay_ms)
            }
        }

        fn max_seen(&self) -> usize {
            self.max_seen.load(Ordering::SeqCst)
        }

        fn started(&self) -> Vec<PathBuf> {
            self.started.lock().unwrap().clone()
        }

        fn run(
            &self,
            req: &ConversionRequest,
            cancel: &CancelToken,
        ) -> Result<(), ConversionError> {
            let deadline = Instant::now() + self.delay;
            while Instant::now() < deadline {
                if cancel.is_cancelled() {
                    return Err(ConversionError::Cancelled);
                }
                thread::sleep(Duration::from_millis(10));
            }
            if self.fail_inputs.contains(&req.input) {
                return Err(ConversionError::Failed {
                    code: Some(2),
                    stderr_tail: "boom".into(),
                });
            }
            fs::write(&req.output, "converted").map_err(|e| ConversionError::Spawn(e.to_string()))
        }
    }

    impl Converter for FakeConverter {
        fn convert(
            &self,
            req: &ConversionRequest,
            cancel: &CancelToken,
        ) -> Result<(), ConversionError> {
            self.started.lock().unwrap().push(req.input.clone());
            let now = self.current.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_seen.fetch_max(now, Ordering::SeqCst);
            let result = self.run(req, cancel);
            self.current.fetch_sub(1, Ordering::SeqCst);
            result
        }
    }

    struct PanickingConverter;

    impl Converter for PanickingConverter {
        fn convert(&self, _: &ConversionRequest, _: &CancelToken) -> Result<(), ConversionError> {
            panic!("converter bug");
        }
    }

    fn no_notify() -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(|| {})
    }

    fn queue_of(converter: &Arc<FakeConverter>, parallelism: usize) -> (Queue, Receiver<JobEvent>) {
        Queue::new(
            Arc::clone(converter) as Arc<dyn Converter>,
            parallelism,
            no_notify(),
        )
    }

    fn spec(input: &Path, destination: &Path) -> JobSpec {
        JobSpec {
            input: input.to_path_buf(),
            destination: destination.to_path_buf(),
            format: OutputFormat::Markdown,
            ocr_language: "eng".into(),
            target_pages: None,
            password: None,
        }
    }

    fn is_terminal(event: &JobEvent) -> bool {
        !matches!(event, JobEvent::Started { .. })
    }

    /// Receives events until `terminal` of them are Succeeded/Failed/Cancelled.
    fn collect(rx: &Receiver<JobEvent>, terminal: usize) -> Vec<JobEvent> {
        let deadline = Instant::now() + PATIENCE;
        let mut events = Vec::new();
        while events.iter().filter(|e| is_terminal(e)).count() < terminal {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(event) => events.push(event),
                Err(_) => panic!("timed out; got only {events:?}"),
            }
        }
        events
    }

    fn started_ids(events: &[JobEvent]) -> Vec<u64> {
        events
            .iter()
            .filter_map(|e| match e {
                JobEvent::Started { id, .. } => Some(id.0),
                _ => None,
            })
            .collect()
    }

    fn succeeded_outputs(events: &[JobEvent]) -> Vec<PathBuf> {
        events
            .iter()
            .filter_map(|e| match e {
                JobEvent::Succeeded { output, .. } => Some(output.clone()),
                _ => None,
            })
            .collect()
    }

    fn started_outputs(events: &[JobEvent]) -> Vec<(u64, PathBuf)> {
        events
            .iter()
            .filter_map(|e| match e {
                JobEvent::Started { id, output } => Some((id.0, output.clone())),
                _ => None,
            })
            .collect()
    }

    /// Runs `queue.shutdown()` on another thread so that a hang fails the test instead of
    /// blocking it.
    fn shutdown_within_patience(queue: Queue) {
        let (done_tx, done) = mpsc::channel();
        thread::spawn(move || {
            queue.shutdown();
            let _ = done_tx.send(());
        });
        done.recv_timeout(PATIENCE).expect("shutdown hung");
    }

    #[test]
    fn starts_in_fifo_order() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(20));
        let (queue, rx) = queue_of(&converter, 1);
        let inputs: Vec<PathBuf> = (1..=5)
            .map(|n| dir.path().join(format!("job{n}.pdf")))
            .collect();
        for (n, input) in (1..).zip(&inputs) {
            queue.submit(JobId(n), spec(input, dir.path()));
        }

        let events = collect(&rx, 5);

        assert_eq!(converter.started(), inputs);
        assert_eq!(started_ids(&events), vec![1, 2, 3, 4, 5]);
        queue.shutdown();
    }

    #[test]
    fn never_exceeds_parallelism() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(250));
        let (queue, rx) = queue_of(&converter, 2);
        for n in 1..=6 {
            let input = dir.path().join(format!("job{n}.pdf"));
            queue.submit(JobId(n), spec(&input, dir.path()));
        }

        collect(&rx, 6);

        assert_eq!(converter.max_seen(), 2);
        queue.shutdown();
    }

    #[test]
    fn raising_parallelism_applies_to_next_starts() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(500));
        let (queue, rx) = queue_of(&converter, 1);
        for n in 1..=4 {
            let input = dir.path().join(format!("job{n}.pdf"));
            queue.submit(JobId(n), spec(&input, dir.path()));
        }
        let first = rx.recv_timeout(PATIENCE).unwrap();
        assert!(matches!(first, JobEvent::Started { id: JobId(1), .. }));

        queue.set_parallelism(3);
        collect(&rx, 4);

        assert_eq!(converter.max_seen(), 3);
        queue.shutdown();
    }

    #[test]
    fn raising_parallelism_starts_the_waiting_jobs_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(LONG_JOB_MS));
        let (queue, rx) = queue_of(&converter, 1);
        for n in 1..=4 {
            let input = dir.path().join(format!("job{n}.pdf"));
            queue.submit(JobId(n), spec(&input, dir.path()));
        }
        let first = rx.recv_timeout(PATIENCE).unwrap();
        assert!(matches!(first, JobEvent::Started { id: JobId(1), .. }));

        queue.set_parallelism(3);

        let second = rx.recv_timeout(PATIENCE).unwrap();
        let third = rx.recv_timeout(PATIENCE).unwrap();
        assert!(
            matches!(second, JobEvent::Started { id: JobId(2), .. }),
            "got {second:?}"
        );
        assert!(
            matches!(third, JobEvent::Started { id: JobId(3), .. }),
            "got {third:?}"
        );
        queue.shutdown();
    }

    #[test]
    fn parallelism_is_clamped_to_at_least_one() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(20));
        let (queue, rx) = queue_of(&converter, 0);
        queue.set_parallelism(0);
        for n in 1..=3 {
            let input = dir.path().join(format!("job{n}.pdf"));
            queue.submit(JobId(n), spec(&input, dir.path()));
        }

        collect(&rx, 3);

        assert_eq!(converter.max_seen(), 1);
        queue.shutdown();
    }

    #[test]
    fn failure_does_not_stop_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let inputs: Vec<PathBuf> = (1..=3)
            .map(|n| dir.path().join(format!("job{n}.pdf")))
            .collect();
        let converter = Arc::new(FakeConverter::failing(10, &[inputs[1].as_path()]));
        let (queue, rx) = queue_of(&converter, 1);
        for (n, input) in (1..).zip(&inputs) {
            queue.submit(JobId(n), spec(input, dir.path()));
        }

        let events = collect(&rx, 3);

        assert_eq!(
            events,
            vec![
                JobEvent::Started {
                    id: JobId(1),
                    output: dir.path().join("job1.md")
                },
                JobEvent::Succeeded {
                    id: JobId(1),
                    output: dir.path().join("job1.md")
                },
                JobEvent::Started {
                    id: JobId(2),
                    output: dir.path().join("job2.md")
                },
                JobEvent::Failed {
                    id: JobId(2),
                    error: JobError::Conversion(ConversionError::Failed {
                        code: Some(2),
                        stderr_tail: "boom".into(),
                    }),
                },
                JobEvent::Started {
                    id: JobId(3),
                    output: dir.path().join("job3.md")
                },
                JobEvent::Succeeded {
                    id: JobId(3),
                    output: dir.path().join("job3.md")
                },
            ]
        );
        queue.shutdown();
    }

    #[test]
    fn missing_destination_fails_only_that_job() {
        let dir = tempfile::tempdir().unwrap();
        let doomed = dir.path().join("doomed");
        fs::create_dir(&doomed).unwrap();
        let converter = Arc::new(FakeConverter::new(300));
        let (queue, rx) = queue_of(&converter, 1);
        // Job 1 keeps the queue busy while job 2's destination disappears.
        queue.submit(JobId(1), spec(&dir.path().join("one.pdf"), dir.path()));
        queue.submit(JobId(2), spec(&dir.path().join("two.pdf"), &doomed));
        queue.submit(JobId(3), spec(&dir.path().join("three.pdf"), dir.path()));
        fs::remove_dir(&doomed).unwrap();

        let events = collect(&rx, 3);

        assert_eq!(
            events,
            vec![
                JobEvent::Started {
                    id: JobId(1),
                    output: dir.path().join("one.md")
                },
                JobEvent::Succeeded {
                    id: JobId(1),
                    output: dir.path().join("one.md")
                },
                JobEvent::Failed {
                    id: JobId(2),
                    error: JobError::DestinationMissing
                },
                JobEvent::Started {
                    id: JobId(3),
                    output: dir.path().join("three.md")
                },
                JobEvent::Succeeded {
                    id: JobId(3),
                    output: dir.path().join("three.md")
                },
            ]
        );
        assert_eq!(
            converter.started(),
            vec![dir.path().join("one.pdf"), dir.path().join("three.pdf")]
        );
        queue.shutdown();
    }

    #[test]
    fn destination_that_is_a_file_counts_as_missing() {
        let dir = tempfile::tempdir().unwrap();
        let not_a_folder = dir.path().join("plain.txt");
        fs::write(&not_a_folder, "x").unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let (queue, rx) = queue_of(&converter, 1);
        queue.submit(JobId(1), spec(&dir.path().join("one.pdf"), &not_a_folder));

        let events = collect(&rx, 1);

        assert_eq!(
            events,
            vec![JobEvent::Failed {
                id: JobId(1),
                error: JobError::DestinationMissing
            }]
        );
        queue.shutdown();
    }

    #[test]
    fn same_stem_from_two_folders_gets_distinct_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, out) = (
            dir.path().join("a"),
            dir.path().join("b"),
            dir.path().join("out"),
        );
        for folder in [&a, &b, &out] {
            fs::create_dir(folder).unwrap();
        }
        let converter = Arc::new(FakeConverter::new(300));
        let (queue, rx) = queue_of(&converter, 2);
        queue.submit(JobId(1), spec(&a.join("report.pdf"), &out));
        queue.submit(JobId(2), spec(&b.join("report.pdf"), &out));

        let events = collect(&rx, 2);

        let outputs: HashSet<PathBuf> = succeeded_outputs(&events).into_iter().collect();
        let expected: HashSet<PathBuf> = [out.join("report.md"), out.join("report (1).md")]
            .into_iter()
            .collect();
        assert_eq!(outputs, expected);
        assert!(outputs.iter().all(|p| p.exists()));
        assert_eq!(converter.max_seen(), 2, "the jobs must have overlapped");
        queue.shutdown();
    }

    #[test]
    fn parallel_jobs_with_the_same_stem_are_numbered_in_submission_order() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        let converter = Arc::new(FakeConverter::new(200));
        let (queue, rx) = queue_of(&converter, 3);
        for (n, folder) in (1..).zip(["a", "b", "c"]) {
            fs::create_dir(dir.path().join(folder)).unwrap();
            let input = dir.path().join(folder).join("report.pdf");
            queue.submit(JobId(n), spec(&input, &out));
        }

        let events = collect(&rx, 3);

        assert_eq!(
            started_outputs(&events),
            vec![
                (1, out.join("report.md")),
                (2, out.join("report (1).md")),
                (3, out.join("report (2).md")),
            ]
        );
        assert_eq!(converter.max_seen(), 3, "the jobs must have overlapped");
        queue.shutdown();
    }

    #[test]
    fn a_failed_job_releases_its_output_name() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, out) = (
            dir.path().join("a"),
            dir.path().join("b"),
            dir.path().join("out"),
        );
        for folder in [&a, &b, &out] {
            fs::create_dir(folder).unwrap();
        }
        let failing = a.join("report.pdf");
        let converter = Arc::new(FakeConverter::failing(10, &[failing.as_path()]));
        let (queue, rx) = queue_of(&converter, 1);
        queue.submit(JobId(1), spec(&failing, &out));
        queue.submit(JobId(2), spec(&b.join("report.pdf"), &out));

        let events = collect(&rx, 2);

        // The failed job wrote nothing, so its name is free again for the next job.
        assert_eq!(
            started_outputs(&events),
            vec![(1, out.join("report.md")), (2, out.join("report.md"))]
        );
        assert_eq!(succeeded_outputs(&events), vec![out.join("report.md")]);
        queue.shutdown();
    }

    #[test]
    fn outputs_differing_only_by_case_are_distinct() {
        // `Report.md` and `report.md` are one file on Windows and macOS, and lit only writes its
        // output at the very end, so the reservation must not tell them apart by case.
        let dir = tempfile::tempdir().unwrap();
        let (a, b, out) = (
            dir.path().join("a"),
            dir.path().join("b"),
            dir.path().join("out"),
        );
        for folder in [&a, &b, &out] {
            fs::create_dir(folder).unwrap();
        }
        let converter = Arc::new(FakeConverter::new(300));
        let (queue, rx) = queue_of(&converter, 2);
        queue.submit(JobId(1), spec(&a.join("Report.pdf"), &out));
        queue.submit(JobId(2), spec(&b.join("report.pdf"), &out));

        let events = collect(&rx, 2);

        let outputs = succeeded_outputs(&events);
        let folded: HashSet<String> = outputs
            .iter()
            .map(|p| p.to_string_lossy().to_lowercase())
            .collect();
        assert_eq!(folded.len(), 2, "both jobs got the same file: {outputs:?}");
        assert_eq!(converter.max_seen(), 2, "the jobs must have overlapped");
        queue.shutdown();
    }

    #[test]
    fn existing_file_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("report.md"), "keep").unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let (queue, rx) = queue_of(&converter, 1);
        queue.submit(JobId(1), spec(&dir.path().join("report.pdf"), dir.path()));

        let events = collect(&rx, 1);

        assert_eq!(
            succeeded_outputs(&events),
            vec![dir.path().join("report (1).md")]
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("report.md")).unwrap(),
            "keep"
        );
        queue.shutdown();
    }

    #[test]
    fn output_extension_follows_the_job_format() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let (queue, rx) = queue_of(&converter, 1);
        let mut json = spec(&dir.path().join("data.pdf"), dir.path());
        json.format = OutputFormat::Json;
        queue.submit(JobId(1), json);

        let events = collect(&rx, 1);

        assert_eq!(
            succeeded_outputs(&events),
            vec![dir.path().join("data.json")]
        );
        queue.shutdown();
    }

    #[test]
    fn shutdown_cancels_running_and_drops_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(5_000));
        let (queue, rx) = queue_of(&converter, 1);
        for n in 1..=3 {
            let input = dir.path().join(format!("job{n}.pdf"));
            queue.submit(JobId(n), spec(&input, dir.path()));
        }
        let first = rx.recv_timeout(PATIENCE).unwrap();
        assert!(matches!(first, JobEvent::Started { id: JobId(1), .. }));

        let began = Instant::now();
        queue.shutdown();

        assert!(
            began.elapsed() < Duration::from_secs(2),
            "took {:?}",
            began.elapsed()
        );
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            vec![JobEvent::Cancelled { id: JobId(1) }]
        );
        assert!(
            rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "no event for dropped jobs"
        );
        assert_eq!(converter.started(), vec![dir.path().join("job1.pdf")]);
    }

    #[test]
    fn submit_after_shutdown_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let (queue, rx) = queue_of(&converter, 1);
        queue.shutdown();

        queue.submit(JobId(1), spec(&dir.path().join("late.pdf"), dir.path()));

        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        assert!(converter.started().is_empty());
    }

    #[test]
    fn panicking_converter_fails_the_job_and_the_queue_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let (queue, rx) = Queue::new(Arc::new(PanickingConverter), 1, no_notify());
        queue.submit(JobId(1), spec(&dir.path().join("a.pdf"), dir.path()));
        queue.submit(JobId(2), spec(&dir.path().join("b.pdf"), dir.path()));

        let events = collect(&rx, 2);

        let failed: Vec<u64> = events
            .iter()
            .filter_map(|e| match e {
                JobEvent::Failed {
                    id,
                    error: JobError::Conversion(_),
                } => Some(id.0),
                _ => None,
            })
            .collect();
        assert_eq!(failed, vec![1, 2]);
        queue.shutdown(); // must not hang on the dead workers
    }

    #[test]
    fn notify_called_for_each_event() {
        let dir = tempfile::tempdir().unwrap();
        let doomed = dir.path().join("doomed");
        let inputs: Vec<PathBuf> = (1..=3)
            .map(|n| dir.path().join(format!("job{n}.pdf")))
            .collect();
        let converter = Arc::new(FakeConverter::failing(10, &[inputs[1].as_path()]));
        let notified = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&notified);
        let (queue, rx) = Queue::new(
            Arc::clone(&converter) as Arc<dyn Converter>,
            2,
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        queue.submit(JobId(1), spec(&inputs[0], dir.path()));
        queue.submit(JobId(2), spec(&inputs[1], dir.path()));
        queue.submit(JobId(3), spec(&inputs[2], &doomed));

        let mut events = collect(&rx, 3);
        queue.shutdown(); // returns only once every worker, notify included, is done
        events.extend(rx.try_iter());

        assert_eq!(
            events.len(),
            2 + 2 + 1,
            "2 Started, 2 terminal results, 1 DestinationMissing"
        );
        assert_eq!(notified.load(Ordering::SeqCst), events.len());
    }

    #[test]
    fn shutdown_waits_for_the_last_notify_of_every_job_thread() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let notified = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&notified);
        let (queue, rx) = Queue::new(
            Arc::clone(&converter) as Arc<dyn Converter>,
            2,
            Arc::new(move || {
                // A sluggish callback: the events are long sent when it counts them.
                thread::sleep(Duration::from_millis(100));
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        queue.submit(JobId(1), spec(&dir.path().join("a.pdf"), dir.path()));
        queue.submit(JobId(2), spec(&dir.path().join("b.pdf"), dir.path()));

        let mut events = collect(&rx, 2);
        queue.shutdown();
        events.extend(rx.try_iter());

        assert_eq!(events.len(), 2 + 2);
        assert_eq!(
            notified.load(Ordering::SeqCst),
            events.len(),
            "shutdown returned while a job thread was still notifying"
        );
    }

    #[test]
    fn a_panicking_notify_does_not_wedge_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {
            // Only the job threads panic, so that the caller's thread stays alive.
            let on_job_thread = thread::current()
                .name()
                .is_some_and(|name| name.starts_with("convert-"));
            assert!(!on_job_thread, "notify bug");
        });
        let (queue, _rx) = Queue::new(Arc::clone(&converter) as Arc<dyn Converter>, 1, notify);
        queue.submit(JobId(1), spec(&dir.path().join("a.pdf"), dir.path()));

        shutdown_within_patience(queue); // the job thread died unwinding out of `notify`
    }

    #[test]
    fn starting_jobs_never_runs_on_the_callers_thread() {
        // Probing the destination and the output names can stall on a network share, so it must
        // not happen on the caller's thread (the UI). The thread that produces an event is the
        // one that calls `notify`, and it is also the one that probed.
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(LONG_JOB_MS));
        let threads = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&threads);
        let (queue, rx) = Queue::new(
            Arc::clone(&converter) as Arc<dyn Converter>,
            1,
            Arc::new(move || {
                let name = thread::current().name().unwrap_or_default().to_owned();
                recorder.lock().unwrap().push(name);
            }),
        );
        queue.submit(JobId(1), spec(&dir.path().join("a.pdf"), dir.path()));
        queue.submit(JobId(2), spec(&dir.path().join("b.pdf"), dir.path()));
        queue.submit(
            JobId(3),
            spec(&dir.path().join("c.pdf"), &dir.path().join("missing")),
        );
        let first = rx.recv_timeout(PATIENCE).unwrap();
        assert!(matches!(first, JobEvent::Started { id: JobId(1), .. }));

        queue.set_parallelism(3); // starts jobs 2 and 3 from this thread
        let second = rx.recv_timeout(PATIENCE).unwrap();
        let third = rx.recv_timeout(PATIENCE).unwrap();
        queue.shutdown();

        assert!(matches!(second, JobEvent::Started { id: JobId(2), .. }));
        assert_eq!(
            third,
            JobEvent::Failed {
                id: JobId(3),
                error: JobError::DestinationMissing
            }
        );
        let threads = threads.lock().unwrap().clone();
        assert!(
            !threads.is_empty() && threads.iter().all(|name| name.starts_with("convert-")),
            "events were produced on {threads:?}"
        );
    }

    #[test]
    fn a_dropped_receiver_does_not_wedge_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let converter = Arc::new(FakeConverter::new(10));
        let (queue, rx) = queue_of(&converter, 1);
        drop(rx);

        queue.submit(JobId(1), spec(&dir.path().join("a.pdf"), dir.path()));
        queue.submit(JobId(2), spec(&dir.path().join("b.pdf"), dir.path()));

        queue.shutdown(); // must neither panic nor hang
    }
}
