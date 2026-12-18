//! UI-independent application state: the job list, the ignored-files notice and the engine status.
//!
//! Everything the screen shows lives in [`AppState`], which is updated by plain methods so that
//! the behaviour is tested without a window.

use std::path::PathBuf;

use crate::engine::setup::{LitStatus, ModelStatus};
use crate::intake::intake;
use crate::queue::{JobError, JobEvent, JobId, JobSpec};
use crate::settings::Settings;

/// Where a row of the job list stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobState {
    /// Accepted, waiting for a free slot.
    Waiting,
    /// Running; `output` is the reserved output path.
    Converting { output: PathBuf },
    /// Finished; `output` was written.
    Done { output: PathBuf },
    /// Failed; the output is not available.
    Failed { error: JobError },
}

impl JobState {
    /// Whether the job reached a final outcome (done or failed).
    fn is_finished(&self) -> bool {
        matches!(self, JobState::Done { .. } | JobState::Failed { .. })
    }
}

/// One line of the job list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobRow {
    /// Identifies the job in queue events.
    pub id: JobId,
    /// Canonical path of the PDF.
    pub input: PathBuf,
    /// Current state.
    pub state: JobState,
}

/// How many dropped paths the last intake refused, per reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IgnoredNotice {
    /// Not a regular `.pdf` file.
    pub not_pdf: usize,
    /// Already waiting or running, or repeated in the same drop.
    pub duplicates: usize,
    /// Beyond the "max files at once" limit.
    pub over_limit: usize,
}

/// Whether the conversion engine (`lit` and its model) is usable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum EngineStatus {
    /// Detection is under way.
    #[default]
    Checking,
    /// No `lit` executable was found.
    LitMissing,
    /// LiteParse is being installed with `cargo install`; `last_line` is the latest progress line.
    InstallingLiteParse { last_line: String },
    /// The LiteParse installation failed; `message` holds the last lines `cargo` printed.
    LiteParseInstallFailed { message: String },
    /// LiteParse cannot be installed because `cargo` (Rust) was not found.
    CargoMissing,
    /// An executable named `lit` exists but is not LiteParse.
    NotLiteParse,
    /// LiteParse is there, the OCRia-nano model is not installed.
    ModelMissing,
    /// The model download was interrupted.
    ModelIncomplete,
    /// The model is being downloaded; `last_line` is the latest progress line.
    Installing { last_line: String },
    /// The model download failed.
    InstallFailed { message: String },
    /// Ready to convert; `version` is the LiteParse version.
    Ready { version: String },
}

/// Everything the main window shows.
#[derive(Debug, Default)]
pub struct AppState {
    /// Job rows, oldest first.
    pub jobs: Vec<JobRow>,
    /// Outcome of the last drop, `None` when nothing was refused.
    pub notice: Option<IgnoredNotice>,
    /// Status of the conversion engine.
    pub engine: EngineStatus,
    /// Identifier of the next job.
    next_id: u64,
}

impl AppState {
    /// Accepts the PDFs among `paths`, adds a waiting row for each and returns the jobs to submit.
    ///
    /// Nothing is accepted (and the state stays untouched) while the engine is not ready. Each
    /// [`JobSpec`] snapshots `settings`, so later changes do not affect jobs already added.
    pub fn add_files(&mut self, paths: &[PathBuf], settings: &Settings) -> Vec<(JobId, JobSpec)> {
        if !self.can_convert() {
            return Vec::new();
        }
        let result = intake(paths, &self.active_inputs(), settings.max_files);
        let (not_pdf, duplicates, over_limit) = result.counts();
        self.notice = (not_pdf + duplicates + over_limit > 0).then_some(IgnoredNotice {
            not_pdf,
            duplicates,
            over_limit,
        });

        let mut submitted = Vec::with_capacity(result.accepted.len());
        for input in result.accepted {
            let id = JobId(self.next_id);
            self.next_id += 1;
            self.jobs.push(JobRow {
                id,
                input: input.clone(),
                state: JobState::Waiting,
            });
            submitted.push((id, spec_for(input, settings)));
        }
        submitted
    }

    /// Applies a queue event to the matching row; a cancelled job leaves the list.
    pub fn apply(&mut self, event: JobEvent) {
        match event {
            JobEvent::Started { id, output } => self.set_state(id, JobState::Converting { output }),
            JobEvent::Succeeded { id, output } => self.set_state(id, JobState::Done { output }),
            JobEvent::Failed { id, error } => self.set_state(id, JobState::Failed { error }),
            JobEvent::Cancelled { id } => self.jobs.retain(|row| row.id != id),
        }
    }

    /// Removes the rows that are done or failed.
    pub fn clear_finished(&mut self) {
        self.jobs.retain(|row| !row.state.is_finished());
    }

    /// Whether at least one row is done or failed.
    pub fn has_finished(&self) -> bool {
        self.jobs.iter().any(|row| row.state.is_finished())
    }

    /// Inputs of the rows that are waiting or converting.
    pub fn active_inputs(&self) -> Vec<PathBuf> {
        self.jobs
            .iter()
            .filter(|row| !row.state.is_finished())
            .map(|row| row.input.clone())
            .collect()
    }

    /// Whether files can be added, that is the engine is ready.
    pub fn can_convert(&self) -> bool {
        matches!(self.engine, EngineStatus::Ready { .. })
    }

    /// Derives the engine status from the detection results.
    pub fn set_engine(&mut self, lit: LitStatus, model: ModelStatus) {
        self.engine = match (lit, model) {
            (LitStatus::NotFound, _) => EngineStatus::LitMissing,
            (LitStatus::NotLiteParse(_), _) => EngineStatus::NotLiteParse,
            (LitStatus::Found { version, .. }, ModelStatus::Installed { .. }) => {
                EngineStatus::Ready { version }
            }
            (LitStatus::Found { .. }, ModelStatus::Missing) => EngineStatus::ModelMissing,
            (LitStatus::Found { .. }, ModelStatus::Incomplete) => EngineStatus::ModelIncomplete,
        };
    }

    /// Sets the state of the row `id`; an unknown id (already removed) is ignored.
    fn set_state(&mut self, id: JobId, state: JobState) {
        if let Some(row) = self.jobs.iter_mut().find(|row| row.id == id) {
            row.state = state;
        }
    }
}

/// The conversion request for `input`, with the current `settings` copied into it.
fn spec_for(input: PathBuf, settings: &Settings) -> JobSpec {
    JobSpec {
        input,
        destination: settings.destination.clone(),
        format: settings.output_format,
        ocr_language: settings.ocr_language.clone(),
        target_pages: non_empty(&settings.target_pages),
        password: non_empty(&settings.password),
    }
}

/// `None` for an empty string, otherwise the text itself.
fn non_empty(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ConversionError;
    use crate::format::OutputFormat;
    use std::fs;
    use std::path::Path;

    fn ready() -> AppState {
        AppState {
            engine: EngineStatus::Ready {
                version: "2.26.0".into(),
            },
            ..AppState::default()
        }
    }

    fn touch(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, b"%PDF-1.4").expect("write test file");
        fs::canonicalize(path).expect("canonicalize test file")
    }

    fn settings_with(max_files: usize) -> Settings {
        Settings {
            max_files,
            destination: PathBuf::from("/out"),
            ..Settings::default()
        }
    }

    fn row(id: u64, state: JobState) -> JobRow {
        JobRow {
            id: JobId(id),
            input: PathBuf::from(format!("/in/{id}.pdf")),
            state,
        }
    }

    #[test]
    fn engine_defaults_to_checking_and_blocks_conversion() {
        let state = AppState::default();
        assert_eq!(state.engine, EngineStatus::Checking);
        assert!(!state.can_convert());
        assert!(state.jobs.is_empty());
        assert_eq!(state.notice, None);
    }

    #[test]
    fn add_files_snapshots_settings_into_each_spec() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "b.pdf");
        let mut settings = Settings {
            output_format: OutputFormat::Json,
            destination: PathBuf::from("/out"),
            ocr_language: "fra+eng".into(),
            target_pages: "1-3".into(),
            password: "secret".into(),
            max_files: 10,
            ..Settings::default()
        };
        let mut state = ready();

        let jobs = state.add_files(&[a.clone(), b.clone()], &settings);

        // Changing the settings afterwards must not touch the specs already handed out.
        settings.output_format = OutputFormat::Text;
        settings.destination = PathBuf::from("/elsewhere");
        settings.password = "other".into();
        assert_eq!(
            jobs,
            vec![
                (
                    JobId(0),
                    JobSpec {
                        input: a.clone(),
                        destination: PathBuf::from("/out"),
                        format: OutputFormat::Json,
                        ocr_language: "fra+eng".into(),
                        target_pages: Some("1-3".into()),
                        password: Some("secret".into()),
                    }
                ),
                (
                    JobId(1),
                    JobSpec {
                        input: b.clone(),
                        destination: PathBuf::from("/out"),
                        format: OutputFormat::Json,
                        ocr_language: "fra+eng".into(),
                        target_pages: Some("1-3".into()),
                        password: Some("secret".into()),
                    }
                ),
            ]
        );
        assert_eq!(
            state.jobs,
            vec![
                JobRow {
                    id: JobId(0),
                    input: a,
                    state: JobState::Waiting
                },
                JobRow {
                    id: JobId(1),
                    input: b,
                    state: JobState::Waiting
                },
            ]
        );
        assert_eq!(state.notice, None);
    }

    #[test]
    fn empty_target_pages_and_password_become_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let settings = Settings {
            target_pages: String::new(),
            password: String::new(),
            ..settings_with(10)
        };
        let mut state = ready();

        let jobs = state.add_files(&[a], &settings);

        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].1.target_pages, None);
        assert_eq!(jobs[0].1.password, None);
    }

    #[test]
    fn job_ids_keep_increasing_across_calls() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "b.pdf");
        let settings = settings_with(10);
        let mut state = ready();

        let first = state.add_files(&[a], &settings);
        let second = state.add_files(&[b], &settings);

        assert_eq!(first[0].0, JobId(0));
        assert_eq!(second[0].0, JobId(1));
    }

    #[test]
    fn limit_counts_active_rows_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        let pdfs: Vec<PathBuf> = (0..5)
            .map(|i| touch(dir.path(), &format!("f{i}.pdf")))
            .collect();
        let mut state = ready();
        state.jobs = (0..3)
            .map(|i| {
                row(
                    100 + i,
                    JobState::Done {
                        output: "x.md".into(),
                    },
                )
            })
            .collect();

        let jobs = state.add_files(&pdfs, &settings_with(2));

        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].1.input, pdfs[0]);
        assert_eq!(jobs[1].1.input, pdfs[1]);
        assert_eq!(state.jobs.len(), 5, "3 finished rows + 2 new rows");
        assert_eq!(
            state.notice,
            Some(IgnoredNotice {
                not_pdf: 0,
                duplicates: 0,
                over_limit: 3
            })
        );
    }

    #[test]
    fn notice_counts_every_rejection_reason() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "b.pdf");
        let c = touch(dir.path(), "c.pdf");
        let note = touch(dir.path(), "note.txt");
        let mut state = ready();
        let settings = settings_with(2);

        // `a` then `a` again (duplicate), a text file, `b`, then `c` beyond the limit of 2.
        let jobs = state.add_files(&[a.clone(), a.clone(), note, b.clone(), c], &settings);

        assert_eq!(
            jobs.iter()
                .map(|(_, spec)| spec.input.clone())
                .collect::<Vec<_>>(),
            vec![a, b]
        );
        assert_eq!(
            state.notice,
            Some(IgnoredNotice {
                not_pdf: 1,
                duplicates: 1,
                over_limit: 1
            })
        );
    }

    #[test]
    fn notice_is_cleared_by_a_clean_drop() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let note = touch(dir.path(), "note.txt");
        let b = touch(dir.path(), "b.pdf");
        let mut state = ready();
        let settings = settings_with(10);

        state.add_files(&[a, note], &settings);
        assert!(state.notice.is_some());
        state.add_files(&[b], &settings);

        assert_eq!(state.notice, None);
    }

    #[test]
    fn active_rows_reject_duplicates() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let mut state = ready();
        let settings = settings_with(10);
        state.add_files(std::slice::from_ref(&a), &settings);

        let jobs = state.add_files(&[a], &settings);

        assert!(jobs.is_empty());
        assert_eq!(state.jobs.len(), 1);
        assert_eq!(
            state.notice,
            Some(IgnoredNotice {
                not_pdf: 0,
                duplicates: 1,
                over_limit: 0
            })
        );
    }

    #[test]
    fn a_pdf_whose_earlier_row_finished_can_be_added_again() {
        let dir = tempfile::tempdir().expect("tempdir");
        let done = touch(dir.path(), "done.pdf");
        let failed = touch(dir.path(), "failed.pdf");
        let settings = settings_with(10);
        let mut state = ready();
        let first = state.add_files(&[done.clone(), failed.clone()], &settings);
        state.apply(JobEvent::Succeeded {
            id: first[0].0,
            output: PathBuf::from("/out/done.md"),
        });
        state.apply(JobEvent::Failed {
            id: first[1].0,
            error: JobError::DestinationMissing,
        });

        let again = state.add_files(&[done.clone(), failed.clone()], &settings);

        assert_eq!(
            again
                .iter()
                .map(|(_, spec)| spec.input.clone())
                .collect::<Vec<_>>(),
            vec![done, failed]
        );
        assert_eq!(state.jobs.len(), 4, "2 finished rows + 2 new rows");
        assert_eq!(state.notice, None);
    }

    #[test]
    fn nothing_is_accepted_unless_the_engine_is_ready() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let not_ready = [
            EngineStatus::Checking,
            EngineStatus::LitMissing,
            EngineStatus::NotLiteParse,
            EngineStatus::ModelMissing,
            EngineStatus::ModelIncomplete,
            EngineStatus::Installing {
                last_line: "10%".into(),
            },
            EngineStatus::InstallFailed {
                message: "network unreachable".into(),
            },
            EngineStatus::InstallingLiteParse {
                last_line: "Compiling liteparse".into(),
            },
            EngineStatus::LiteParseInstallFailed {
                message: "error: failed to compile".into(),
            },
            EngineStatus::CargoMissing,
        ];
        for engine in not_ready {
            let mut state = AppState {
                engine: engine.clone(),
                ..AppState::default()
            };

            let jobs = state.add_files(std::slice::from_ref(&a), &settings_with(10));

            assert!(jobs.is_empty(), "{engine:?} must not accept files");
            assert!(state.jobs.is_empty(), "{engine:?} must not add rows");
            assert!(!state.can_convert(), "{engine:?}");
        }
    }

    #[test]
    fn apply_moves_a_row_through_started_and_succeeded() {
        let mut state = ready();
        state.jobs = vec![row(0, JobState::Waiting), row(1, JobState::Waiting)];

        state.apply(JobEvent::Started {
            id: JobId(0),
            output: PathBuf::from("/out/0.md"),
        });
        assert_eq!(
            state.jobs[0].state,
            JobState::Converting {
                output: PathBuf::from("/out/0.md")
            }
        );
        assert_eq!(state.jobs[1].state, JobState::Waiting);

        state.apply(JobEvent::Succeeded {
            id: JobId(0),
            output: PathBuf::from("/out/0.md"),
        });
        assert_eq!(
            state.jobs[0].state,
            JobState::Done {
                output: PathBuf::from("/out/0.md")
            }
        );
        assert_eq!(state.jobs[1].state, JobState::Waiting);
    }

    #[test]
    fn apply_failed_keeps_the_error() {
        let mut state = ready();
        state.jobs = vec![row(0, JobState::Waiting), row(1, JobState::Waiting)];

        // A job can fail without ever starting (destination gone) or after starting.
        state.apply(JobEvent::Failed {
            id: JobId(0),
            error: JobError::DestinationMissing,
        });
        state.apply(JobEvent::Started {
            id: JobId(1),
            output: PathBuf::from("/out/1.md"),
        });
        let error = JobError::Conversion(ConversionError::MissingOutput);
        state.apply(JobEvent::Failed {
            id: JobId(1),
            error: error.clone(),
        });

        assert_eq!(
            state.jobs[0].state,
            JobState::Failed {
                error: JobError::DestinationMissing
            }
        );
        assert_eq!(state.jobs[1].state, JobState::Failed { error });
    }

    #[test]
    fn apply_cancelled_removes_the_row() {
        let mut state = ready();
        state.jobs = vec![
            row(0, JobState::Waiting),
            row(
                1,
                JobState::Converting {
                    output: "/out/1.md".into(),
                },
            ),
            row(2, JobState::Waiting),
        ];

        state.apply(JobEvent::Cancelled { id: JobId(1) });

        assert_eq!(
            state.jobs.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![JobId(0), JobId(2)]
        );
    }

    #[test]
    fn apply_ignores_unknown_jobs() {
        let mut state = ready();
        state.jobs = vec![row(0, JobState::Waiting)];

        state.apply(JobEvent::Succeeded {
            id: JobId(99),
            output: PathBuf::from("/out/99.md"),
        });
        state.apply(JobEvent::Cancelled { id: JobId(99) });

        assert_eq!(state.jobs, vec![row(0, JobState::Waiting)]);
    }

    #[test]
    fn clear_finished_keeps_waiting_and_converting() {
        let mut state = ready();
        state.jobs = vec![
            row(
                0,
                JobState::Done {
                    output: "0.md".into(),
                },
            ),
            row(1, JobState::Waiting),
            row(
                2,
                JobState::Failed {
                    error: JobError::DestinationMissing,
                },
            ),
            row(
                3,
                JobState::Converting {
                    output: "3.md".into(),
                },
            ),
        ];
        assert!(state.has_finished());

        state.clear_finished();

        assert_eq!(
            state.jobs.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![JobId(1), JobId(3)]
        );
        assert!(!state.has_finished());
    }

    #[test]
    fn has_finished_is_false_without_done_or_failed_rows() {
        let mut state = ready();
        assert!(!state.has_finished());
        state.jobs = vec![
            row(0, JobState::Waiting),
            row(
                1,
                JobState::Converting {
                    output: "1.md".into(),
                },
            ),
        ];
        assert!(!state.has_finished());
    }

    #[test]
    fn active_inputs_lists_waiting_and_converting_rows() {
        let mut state = ready();
        state.jobs = vec![
            row(
                0,
                JobState::Done {
                    output: "0.md".into(),
                },
            ),
            row(1, JobState::Waiting),
            row(
                2,
                JobState::Converting {
                    output: "2.md".into(),
                },
            ),
            row(
                3,
                JobState::Failed {
                    error: JobError::DestinationMissing,
                },
            ),
        ];

        assert_eq!(
            state.active_inputs(),
            vec![PathBuf::from("/in/1.pdf"), PathBuf::from("/in/2.pdf")]
        );
    }

    #[test]
    fn set_engine_maps_detection_results() {
        let found = || LitStatus::Found {
            program: PathBuf::from("/usr/bin/lit"),
            version: "2.26.0".into(),
        };
        let cases = [
            (
                LitStatus::NotFound,
                ModelStatus::Installed {
                    version: "1.5.2".into(),
                },
                EngineStatus::LitMissing,
            ),
            (
                LitStatus::NotLiteParse(PathBuf::from("/usr/bin/lit")),
                ModelStatus::Installed {
                    version: "1.5.2".into(),
                },
                EngineStatus::NotLiteParse,
            ),
            (
                found(),
                ModelStatus::Installed {
                    version: "1.5.2".into(),
                },
                // The LiteParse version, not the model version.
                EngineStatus::Ready {
                    version: "2.26.0".into(),
                },
            ),
            (found(), ModelStatus::Missing, EngineStatus::ModelMissing),
            (
                found(),
                ModelStatus::Incomplete,
                EngineStatus::ModelIncomplete,
            ),
        ];
        for (lit, model, expected) in cases {
            let mut state = AppState::default();

            state.set_engine(lit.clone(), model.clone());

            assert_eq!(state.engine, expected, "{lit:?} + {model:?}");
        }
    }

    #[test]
    fn set_engine_ready_enables_conversion() {
        let mut state = AppState::default();

        state.set_engine(
            LitStatus::Found {
                program: PathBuf::from("lit"),
                version: "2.26.0".into(),
            },
            ModelStatus::Installed {
                version: "1.5.2".into(),
            },
        );

        assert!(state.can_convert());
    }
}
