//! Termination signals: SIGTERM, SIGINT and SIGHUP close the window like its close button.
//!
//! Only a normal close runs `OcriaApp::on_exit`, which stops the running `lit` process groups. A
//! signal left to its default action would end the app at once and leave them running. On Unix the
//! signals are therefore turned into a flag that the UI polls every frame. Windows has no such
//! signals for a GUI app: its `lit` processes live in Job Objects that Windows ends together with
//! the app, however it ended.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether a termination signal arrived. Clones share the flag.
#[derive(Clone, Debug, Default)]
pub struct TerminationRequest(Arc<AtomicBool>);

impl TerminationRequest {
    /// Whether the app was asked to terminate.
    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// Records the request; visible to every clone.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Starts listening for SIGTERM, SIGINT and SIGHUP.
///
/// Each signal sets the returned flag, then calls `wake` on a background thread: an idle window
/// draws no frame, so something has to ask for one that notices the flag.
///
/// # Errors
///
/// Fails if the signal handlers cannot be installed or their thread cannot be started.
#[cfg(unix)]
pub fn watch(wake: impl Fn() + Send + 'static) -> io::Result<TerminationRequest> {
    use signal_hook::consts::signal::{SIGHUP, SIGINT, SIGTERM};
    use signal_hook::iterator::Signals;
    use std::thread;

    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP])?;
    let request = TerminationRequest::default();
    let flag = request.clone();
    thread::Builder::new()
        .name("termination-signals".to_owned())
        .spawn(move || {
            for _signal in signals.forever() {
                flag.request();
                wake();
            }
        })?;
    Ok(request)
}

/// Windows: nothing to listen for (see the module documentation); the flag is never set.
#[cfg(not(unix))]
pub fn watch(_wake: impl Fn() + Send + 'static) -> io::Result<TerminationRequest> {
    Ok(TerminationRequest::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_termination_is_requested_by_default() {
        assert!(!TerminationRequest::default().is_requested());
    }

    #[test]
    fn a_request_is_seen_by_every_clone() {
        let request = TerminationRequest::default();
        let clone = request.clone();

        clone.request();

        assert!(request.is_requested());
    }
}
