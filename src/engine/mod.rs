//! Conversion engine: the [`Converter`] seam the queue depends on, and its
//! production implementation that drives the `lit` command-line tool.

pub mod install;
pub mod lit;
pub mod process;
pub mod search;
pub mod setup;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::format::OutputFormat;

/// Cooperative cancellation flag shared between a job and whoever may cancel it.
///
/// Clones share the same flag.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation; visible to every clone.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether [`cancel`](Self::cancel) was called on this token or any clone.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// One conversion, with the settings snapshotted when the job started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionRequest {
    /// The PDF to convert.
    pub input: PathBuf,
    /// The file to write; the engine never chooses it.
    pub output: PathBuf,
    /// Output format.
    pub format: OutputFormat,
    /// OCR language code, e.g. `eng`.
    pub ocr_language: String,
    /// Page ranges such as `1-5,10`; `None` (or empty) means every page.
    pub target_pages: Option<String>,
    /// Password of an encrypted PDF; never persisted.
    pub password: Option<String>,
}

/// Why a conversion did not produce its output file.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConversionError {
    /// The cancel token fired; the partial output was deleted.
    #[error("cancelled")]
    Cancelled,
    /// The `lit` process could not be started.
    #[error("could not start lit: {0}")]
    Spawn(String),
    /// No `lit` executable is known: the last engine check found none.
    ///
    /// A variant of its own, so that the job list can translate the reason.
    #[error("lit is not available")]
    LitUnavailable,
    /// `lit` ran and failed.
    #[error("lit exited with {code:?}")]
    Failed {
        /// Exit code, `None` when the process was killed by a signal.
        code: Option<i32>,
        /// The last stderr lines (at most 20), newline-separated.
        stderr_tail: String,
    },
    /// `lit` exited successfully but the output file does not exist.
    #[error("lit wrote no output")]
    MissingOutput,
}

/// Turns one PDF into one output file. The queue only knows this trait.
pub trait Converter: Send + Sync {
    /// Runs the conversion, blocking until it ends or `cancel` fires.
    fn convert(&self, req: &ConversionRequest, cancel: &CancelToken)
    -> Result<(), ConversionError>;
}
