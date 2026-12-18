//! Runs a child process as a process group, so that cancelling it kills the
//! whole tree (a pip/npm launcher may start a second process).

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};
use std::process::{ChildStderr, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use command_group::{CommandGroup, GroupChild};

use super::CancelToken;

/// How many of the last stderr lines an outcome keeps.
pub const STDERR_TAIL_LINES: usize = 20;

/// How often the cancel flag and the process state are checked.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// How long, once the process has ended, to wait for its pipes to close. A
/// descendant that outlives it and keeps a pipe open must not hang the caller.
const PIPE_DRAIN_GRACE: Duration = Duration::from_secs(2);

/// What a finished (or cancelled) child process left behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessOutcome {
    /// Exit code, `None` when the process was killed by a signal.
    pub code: Option<i32>,
    /// The process exited with code 0 and was not cancelled.
    pub success: bool,
    /// Everything written to stdout, lossily decoded as UTF-8.
    pub stdout: String,
    /// The last [`STDERR_TAIL_LINES`] stderr lines, oldest first.
    pub stderr_tail: Vec<String>,
    /// The process group was killed because `cancel` fired.
    pub cancelled: bool,
}

/// Runs `cmd` to completion as a process group and captures its output.
///
/// Stdin is closed. Each stderr line is passed to `on_stderr_line` as it
/// arrives (on the calling thread). When `cancel` fires the whole group is
/// killed, within one poll interval, and the outcome has `cancelled` set.
///
/// # Errors
///
/// Fails if the process cannot be spawned or its state cannot be read.
pub fn run_cancellable(
    mut cmd: Command,
    cancel: &CancelToken,
    mut on_stderr_line: impl FnMut(&str),
) -> io::Result<ProcessOutcome> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = spawn_group(&mut cmd)?;
    let stdout_rx = read_stdout(child.inner().stdout.take());
    let stderr_rx = read_stderr_lines(child.inner().stderr.take());

    let mut tail = VecDeque::with_capacity(STDERR_TAIL_LINES);
    let mut cancelled = false;
    let status = loop {
        while let Ok(line) = stderr_rx.try_recv() {
            push_line(&mut tail, line, &mut on_stderr_line);
        }
        if cancel.is_cancelled() {
            cancelled = true;
            // Best effort: the group may have exited on its own just now.
            let _ = child.kill();
            break child.wait()?;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                return Err(e);
            }
        }
        match stderr_rx.recv_timeout(POLL_INTERVAL) {
            Ok(line) => push_line(&mut tail, line, &mut on_stderr_line),
            Err(RecvTimeoutError::Timeout) => {}
            // stderr was closed early: keep polling the process at the same pace.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(POLL_INTERVAL),
        }
    };

    // The process is gone: collect what is left in the pipes.
    let deadline = Instant::now() + PIPE_DRAIN_GRACE;
    while let Ok(line) = stderr_rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
    {
        push_line(&mut tail, line, &mut on_stderr_line);
    }
    let stdout = stdout_rx
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .unwrap_or_default();

    Ok(ProcessOutcome {
        code: status.code(),
        success: status.success() && !cancelled,
        stdout,
        stderr_tail: tail.into(),
        cancelled,
    })
}

/// Spawns `cmd` as a process group (a Job Object on Windows).
#[cfg(not(windows))]
fn spawn_group(cmd: &mut Command) -> io::Result<GroupChild> {
    cmd.group_spawn()
}

/// Spawns `cmd` as a Job Object, without a console window, killed with the app.
#[cfg(windows)]
fn spawn_group(cmd: &mut Command) -> io::Result<GroupChild> {
    /// `CREATE_NO_WINDOW`: a GUI app must not flash a console for each child.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.group()
        .kill_on_drop(true)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

/// Keeps `line` as one of the last [`STDERR_TAIL_LINES`] and reports it.
fn push_line(tail: &mut VecDeque<String>, line: String, on_line: &mut impl FnMut(&str)) {
    on_line(&line);
    if tail.len() == STDERR_TAIL_LINES {
        tail.pop_front();
    }
    tail.push_back(line);
}

/// Reads all of stdout on a thread; the text arrives once the pipe closes.
fn read_stdout(pipe: Option<ChildStdout>) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            // On a read error the bytes read so far are still worth reporting.
            let _ = pipe.read_to_end(&mut bytes);
            let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
        });
    }
    rx
}

/// Reads stderr line by line on a thread; lines arrive until the pipe closes.
fn read_stderr_lines(pipe: Option<ChildStderr>) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    if let Some(pipe) = pipe {
        thread::spawn(move || {
            for chunk in BufReader::new(pipe).split(b'\n') {
                let Ok(bytes) = chunk else { break };
                let line = String::from_utf8_lossy(&bytes);
                if tx.send(line.trim_end_matches('\r').to_owned()).is_err() {
                    break;
                }
            }
        });
    }
    rx
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;
    use std::time::{Duration, Instant};

    fn sh(script: &str) -> Command {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(script);
        cmd
    }

    #[test]
    fn captures_stdout_and_exit_code() {
        let outcome = run_cancellable(sh("echo hello; exit 0"), &CancelToken::new(), |_| {})
            .expect("sh runs");
        assert_eq!(outcome.stdout, "hello\n");
        assert_eq!(outcome.code, Some(0));
        assert!(outcome.success);
        assert!(!outcome.cancelled);
    }

    #[test]
    fn reports_a_non_zero_exit_code() {
        let outcome = run_cancellable(sh("exit 3"), &CancelToken::new(), |_| {}).expect("sh runs");
        assert_eq!(outcome.code, Some(3));
        assert!(!outcome.success);
        assert!(!outcome.cancelled);
    }

    #[test]
    fn reports_every_stderr_line_and_keeps_the_last_twenty() {
        let script = "i=1; while [ $i -le 25 ]; do echo \"line $i\" >&2; i=$((i+1)); done";
        let mut seen = Vec::new();
        let outcome = run_cancellable(sh(script), &CancelToken::new(), |line| {
            seen.push(line.to_owned());
        })
        .expect("sh runs");
        assert_eq!(seen.len(), 25);
        assert_eq!(seen[0], "line 1");
        assert_eq!(outcome.stderr_tail.len(), STDERR_TAIL_LINES);
        assert_eq!(outcome.stderr_tail[0], "line 6");
        assert_eq!(outcome.stderr_tail[19], "line 25");
    }

    #[test]
    fn missing_program_is_an_io_error() {
        let result = run_cancellable(
            Command::new("/definitely/not/a/program"),
            &CancelToken::new(),
            |_| {},
        );
        assert!(result.is_err());
    }

    /// True while the process exists and is not a zombie.
    #[cfg(target_os = "linux")]
    fn is_running(pid: u32) -> bool {
        match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => !stat
                .rsplit(')')
                .next()
                .unwrap_or_default()
                .trim_start()
                .starts_with('Z'),
            Err(_) => false,
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cancel_kills_the_whole_process_group() {
        // The shell starts a background `sleep` (a grandchild), prints its pid on
        // stdout, then signals readiness on stderr and waits for it.
        let script = "sleep 30 & echo $!; echo ready >&2; wait";
        let cancel = CancelToken::new();
        let trigger = cancel.clone();
        let outcome = run_cancellable(sh(script), &cancel, |line| {
            if line == "ready" {
                trigger.cancel();
            }
        })
        .expect("sh runs");
        assert!(outcome.cancelled);
        assert!(!outcome.success);
        let pid: u32 = outcome
            .stdout
            .trim()
            .parse()
            .expect("grandchild pid on stdout");
        let deadline = Instant::now() + Duration::from_secs(5);
        while is_running(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!is_running(pid), "the grandchild survived the cancellation");
    }
}
