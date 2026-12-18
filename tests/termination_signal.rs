//! The termination signals are caught and reported instead of ending the process.
//!
//! Alone in its own test binary: the handlers are process-wide.

#![cfg(unix)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use ocria_nano_desktop::signals;
use signal_hook::consts::signal::{SIGHUP, SIGINT, SIGTERM};

/// Generous upper bound for the signal thread to react on a loaded machine.
const PATIENCE: Duration = Duration::from_secs(20);

#[test]
fn sigterm_sigint_and_sighup_set_the_flag_and_wake_the_ui() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let request = signals::watch(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    })
    .expect("install the signal handlers");
    assert!(!request.is_requested());

    for (done, signal) in [SIGTERM, SIGINT, SIGHUP].into_iter().enumerate() {
        // Without a handler the default action of each of these signals would end this process.
        signal_hook::low_level::raise(signal).expect("raise the signal");
        let give_up = Instant::now() + PATIENCE;
        while wakes.load(Ordering::SeqCst) < done + 1 && Instant::now() < give_up {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            done + 1,
            "signal {signal} did not wake the UI"
        );
        assert!(
            request.is_requested(),
            "signal {signal} did not set the flag"
        );
    }
}
