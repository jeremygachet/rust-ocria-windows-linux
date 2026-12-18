//! Runs a child process as a process group, so that cancelling it kills the
//! whole tree (a pip/npm launcher may start a second process).

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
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

/// The same wait after a cancellation, and after the group was killed because the pipes stayed
/// open: the pipes close as soon as the kill lands, so little is lost by not waiting longer.
const SHORT_DRAIN_GRACE: Duration = Duration::from_millis(200);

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

impl ProcessOutcome {
    /// What to tell the user about a process that failed: its last stderr lines, or its exit
    /// code when it printed none.
    pub fn failure_message(&self, program: &str) -> String {
        if self.stderr_tail.is_empty() {
            format!("{program} exited with {:?}", self.code)
        } else {
            self.stderr_tail.join("\n")
        }
    }
}

/// The command that starts the `lit` at `program`; the caller adds the arguments.
///
/// # Errors
///
/// Windows only: fails for a batch file that is not the launcher of the npm package. Starting one
/// would pass file paths and the PDF password through `cmd.exe`.
#[cfg(not(windows))]
pub fn lit_command(program: &Path) -> io::Result<Command> {
    Ok(Command::new(program))
}

/// The command that starts the `lit` at `program`; the caller adds the arguments.
///
/// On Windows `npm i -g @llamaindex/liteparse` installs launchers (`lit.cmd`, `lit.ps1`, `lit`)
/// that only a shell can start. This does what they do, without the shell: run the script of the
/// package with the `node.exe` next to the launcher, else with the one on the `PATH`.
///
/// # Errors
///
/// Fails for a batch file that is not the launcher of the npm package: starting one would pass
/// file paths and the PDF password through `cmd.exe`.
#[cfg(windows)]
pub fn lit_command(program: &Path) -> io::Result<Command> {
    let has_extension = |extension: &str| {
        program
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    };
    if has_extension("exe") {
        return Ok(Command::new(program));
    }
    let script = program.with_file_name(r"node_modules\@llamaindex\liteparse\dist\cli.js");
    if script.is_file() {
        let node = program.with_file_name("node.exe");
        let mut command = if node.is_file() {
            Command::new(node)
        } else {
            Command::new("node")
        };
        command.arg(script);
        return Ok(command);
    }
    if has_extension("cmd") || has_extension("bat") {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this batch file is not the launcher of the npm package @llamaindex/liteparse",
        ));
    }
    Ok(Command::new(program))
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
                // The state is unknown: do not leave the group behind, and reap it.
                let _ = child.kill();
                let _ = child.wait();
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
    let mut stdout = Vec::new();
    let mut collect = |grace: Duration| {
        let deadline = Instant::now() + grace;
        let stderr_closed = drain(&stderr_rx, deadline, |line| {
            push_line(&mut tail, line, &mut on_stderr_line);
        });
        let stdout_closed = drain(&stdout_rx, deadline, |chunk| stdout.extend(chunk));
        stderr_closed && stdout_closed
    };
    let drained = collect(if cancelled {
        SHORT_DRAIN_GRACE
    } else {
        PIPE_DRAIN_GRACE
    });
    // After a cancellation the group is already dead: a pipe still open belongs to a process
    // that left it, which no kill of the group can reach.
    if !drained && !cancelled {
        // A descendant outlived the process and still holds a pipe: it must not stay behind as
        // an orphan. Best effort, then take what the pipes still hold. The leader was already
        // reaped, so in theory its group id could have been reused within the short grace period;
        // that risk is accepted (the cancel path above kills before reaping and has no such risk).
        let _ = child.kill();
        collect(SHORT_DRAIN_GRACE);
    }

    Ok(ProcessOutcome {
        code: status.code(),
        success: status.success() && !cancelled,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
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

/// Hands every item `rx` yields to `on_item`, until `rx` disconnects or `deadline` passes.
///
/// Returns whether `rx` disconnected, that is whether its reader reached the end of its pipe.
fn drain<T>(rx: &Receiver<T>, deadline: Instant, mut on_item: impl FnMut(T)) -> bool {
    loop {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(item) => on_item(item),
            Err(RecvTimeoutError::Timeout) => return false,
            Err(RecvTimeoutError::Disconnected) => return true,
        }
    }
}

/// Reads all of stdout on a thread; the bytes arrive in chunks, as they are read.
///
/// Chunks, rather than one final buffer, so that what was read before a descendant kept the pipe
/// open is not lost.
fn read_stdout(pipe: Option<ChildStdout>) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        thread::spawn(move || {
            let mut buffer = [0_u8; 8192];
            loop {
                match pipe.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(buffer[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    // On a read error the bytes read so far are still worth reporting.
                    Err(_) => break,
                }
            }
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

#[cfg(test)]
mod outcome_tests {
    use super::*;

    fn failed(code: Option<i32>, stderr_tail: &[&str]) -> ProcessOutcome {
        ProcessOutcome {
            code,
            success: false,
            stdout: String::new(),
            stderr_tail: stderr_tail.iter().map(|line| (*line).to_owned()).collect(),
            cancelled: false,
        }
    }

    #[test]
    fn a_failure_is_explained_by_the_stderr_tail() {
        let outcome = failed(Some(101), &["Compiling x", "error: boom"]);
        assert_eq!(outcome.failure_message("cargo"), "Compiling x\nerror: boom");
    }

    #[test]
    fn a_silent_failure_is_explained_by_the_exit_code() {
        assert_eq!(
            failed(Some(3), &[]).failure_message("cargo"),
            "cargo exited with Some(3)"
        );
        assert_eq!(
            failed(None, &[]).failure_message("lit"),
            "lit exited with None"
        );
    }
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
    fn a_process_that_closes_stderr_early_is_still_waited_for() {
        let outcome = run_cancellable(
            sh("exec 2>&-; sleep 0.3; echo done"),
            &CancelToken::new(),
            |_| {},
        )
        .expect("sh runs");
        assert_eq!(outcome.stdout, "done\n");
        assert!(outcome.success);
        assert!(outcome.stderr_tail.is_empty());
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

    /// Cancels `token` after `after`, so that a regression that hangs a test fails it instead.
    fn cancel_after(token: &CancelToken, after: Duration) {
        let token = token.clone();
        std::thread::spawn(move || {
            std::thread::sleep(after);
            token.cancel();
        });
    }

    #[test]
    fn a_lot_of_output_on_both_pipes_does_not_deadlock() {
        // Each stream is far beyond a pipe buffer (64 KiB on Linux): a runner that read one
        // pipe at a time would block the child on the other one forever.
        let line = "0123456789012345678901234567890123456789";
        let script = format!("yes {line} | head -n 3000; yes {line} | head -n 3000 >&2");
        let cancel = CancelToken::new();
        cancel_after(&cancel, Duration::from_secs(30));

        let outcome = run_cancellable(sh(&script), &cancel, |_| {}).expect("sh runs");

        assert!(!outcome.cancelled, "the runner deadlocked");
        assert!(outcome.success);
        assert_eq!(outcome.stdout.len(), 3000 * (line.len() + 1));
        assert_eq!(outcome.stderr_tail.len(), STDERR_TAIL_LINES);
        assert!(outcome.stderr_tail.iter().all(|l| l == line));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_descendant_holding_a_pipe_is_killed_and_the_stdout_read_so_far_is_kept() {
        // The shell exits at once but leaves a `sleep` that keeps both pipes open: after the
        // drain grace the runner must neither wait for it nor leave it running.
        let script = "echo partial; sleep 30 & echo $!; exit 0";
        let began = Instant::now();

        let outcome = run_cancellable(sh(script), &CancelToken::new(), |_| {}).expect("sh runs");

        assert!(
            began.elapsed() < Duration::from_secs(20),
            "waited for the descendant"
        );
        assert!(outcome.success);
        assert!(!outcome.cancelled);
        assert!(
            outcome.stdout.starts_with("partial\n"),
            "stdout lost: {:?}",
            outcome.stdout
        );
        let pid: u32 = outcome
            .stdout
            .lines()
            .nth(1)
            .and_then(|line| line.parse().ok())
            .expect("descendant pid on stdout");
        let deadline = Instant::now() + Duration::from_secs(5);
        while is_running(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !is_running(pid),
            "the descendant outlived the runner (orphan)"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cancelling_does_not_wait_the_long_grace_for_a_process_that_escaped_the_group() {
        // `setsid` puts a `sleep` in its own session, out of reach of the group kill, and it
        // keeps the pipes open. It reports in only once it has left the group. The caller asked
        // to cancel: it must get control back quickly.
        let script = "setsid sh -c 'echo $$; echo escaped >&2; exec sleep 30' & wait";
        let cancel = CancelToken::new();
        let trigger = cancel.clone();
        let cancelled_at = std::cell::Cell::new(None);
        let outcome = run_cancellable(sh(script), &cancel, |line| {
            if line == "escaped" {
                cancelled_at.set(Some(Instant::now()));
                trigger.cancel();
            }
        })
        .expect("sh runs");
        let waited = cancelled_at.get().map(|at| at.elapsed());

        // Clean up the escapee before asserting anything.
        let pid = outcome.stdout.trim().parse::<u32>();
        if let Ok(pid) = pid {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
        assert!(outcome.cancelled);
        assert!(!outcome.success);
        assert!(
            pid.is_ok(),
            "stdout read so far is lost: {:?}",
            outcome.stdout
        );
        assert!(
            waited.is_some_and(|w| w < Duration::from_millis(1500)),
            "returned {waited:?} after the cancellation"
        );
    }
}
