//! Running a background job's command and collecting what it prints.
//!
//! [`run`] keeps the first part of each stream in a [`Captured`], and passes
//! the lines of stdout on through [`Lines`] as they arrive if the plugin wants
//! them. Both are owned by the caller, so a job stopped half-way still reports
//! what it had printed. See `docs/plugin_api_plan.md` §4.7.

use std::collections::VecDeque;
use std::path::Path;
use std::process::{ExitStatus, Stdio};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::time::{interval, MissedTickBehavior};

use crate::actions::progress::PROGRESS_EVERY;
use crate::plugin::request::{CommandSpec, JobResult};
use crate::workers::WorkerMsg;

/// How much of each output stream a job keeps. The rest is read and thrown
/// away, so the command never blocks on a full pipe.
pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

/// How many lines may wait to be passed on. Past it the oldest are dropped:
/// what matters about a running command is what it says now.
const MAX_WAITING_LINES: usize = 1_000;

/// A line longer than this is passed on in pieces, so output with no line ends
/// in it cannot grow without limit.
const MAX_LINE_BYTES: usize = 16 * 1024;

/// How a command ended.
#[derive(Debug)]
pub(crate) enum Ended {
    Exited(ExitStatus),
    /// It never ran, or Trail lost track of it. Holds why.
    Failed(String),
    Cancelled,
    TimedOut,
}

/// What a command has printed so far, up to [`MAX_OUTPUT_BYTES`] a stream.
#[derive(Debug, Default)]
pub(crate) struct Captured {
    stdout: Kept,
    stderr: Kept,
}

#[derive(Debug, Default)]
struct Kept {
    bytes: Vec<u8>,
    truncated: bool,
}

impl Kept {
    fn add(&mut self, chunk: &[u8]) {
        let room = MAX_OUTPUT_BYTES - self.bytes.len();
        self.bytes
            .extend_from_slice(&chunk[..chunk.len().min(room)]);
        self.truncated |= chunk.len() > room;
    }
}

impl Captured {
    /// The result to report for a command that `ended` this way.
    pub(crate) fn into_result(self, ended: Ended, dropped_lines: usize) -> JobResult {
        let mut result = JobResult {
            stdout: String::from_utf8_lossy(&self.stdout.bytes).into_owned(),
            stderr: String::from_utf8_lossy(&self.stderr.bytes).into_owned(),
            truncated: self.stdout.truncated || self.stderr.truncated,
            dropped_lines,
            ..JobResult::default()
        };
        match ended {
            Ended::Exited(status) => {
                result.ok = status.success();
                result.code = status.code();
            }
            Ended::Failed(reason) => result.stderr = reason,
            Ended::Cancelled => result.cancelled = true,
            Ended::TimedOut => result.timed_out = true,
        }
        result
    }
}

/// Splits stdout into lines and passes them on in batches, at most ten times a
/// second, without ever making the command wait.
#[derive(Debug)]
pub(crate) struct Lines {
    id: u64,
    tx: mpsc::Sender<WorkerMsg>,
    /// The line being read.
    partial: Vec<u8>,
    /// Whether the last byte was a carriage return, which has already ended
    /// the line that a line feed right after it belongs to.
    after_return: bool,
    waiting: VecDeque<String>,
    dropped: usize,
}

impl Lines {
    /// Lines for job `id`, passed on over `tx`.
    pub(crate) fn new(id: u64, tx: mpsc::Sender<WorkerMsg>) -> Self {
        Self {
            id,
            tx,
            partial: Vec::new(),
            after_return: false,
            waiting: VecDeque::new(),
            dropped: 0,
        }
    }

    /// Takes in what was just read. A carriage return ends a line too: it is
    /// how a command that draws its own progress starts the line again.
    fn add(&mut self, chunk: &[u8]) {
        for &byte in chunk {
            match byte {
                b'\n' if self.after_return => {}
                b'\n' | b'\r' => self.end_line(),
                _ => {
                    self.partial.push(byte);
                    if self.partial.len() >= MAX_LINE_BYTES {
                        self.end_line();
                    }
                }
            }
            self.after_return = byte == b'\r';
        }
    }

    fn end_line(&mut self) {
        let line = String::from_utf8_lossy(&self.partial).into_owned();
        self.partial.clear();
        if self.waiting.len() >= MAX_WAITING_LINES {
            self.waiting.pop_front();
            self.dropped += 1;
        }
        self.waiting.push_back(line);
    }

    fn take(&mut self) -> Option<WorkerMsg> {
        if self.waiting.is_empty() {
            return None;
        }
        let lines = self.waiting.drain(..).collect();
        Some(WorkerMsg::PluginJobOutput { id: self.id, lines })
    }

    /// Passes on what is waiting, or keeps it if the UI thread is busy.
    fn offer(&mut self) {
        let Some(message) = self.take() else {
            return;
        };
        // With the channel closed Trail is exiting, and nobody is listening.
        if let Err(TrySendError::Full(WorkerMsg::PluginJobOutput { lines, .. })) =
            self.tx.try_send(message)
        {
            self.waiting = lines.into();
        }
    }

    /// Passes on everything left, the last unfinished line included, and
    /// returns how many lines were dropped along the way.
    pub(crate) async fn finish(&mut self) -> usize {
        if !self.partial.is_empty() {
            self.end_line();
        }
        if let Some(message) = self.take() {
            let _ = self.tx.send(message).await;
        }
        self.dropped
    }
}

/// Runs `cmd` to completion in `cwd`, feeding it `stdin`. Dropping the future
/// kills the command.
///
/// Only the process started here is killed. One that a shell started in turn
/// can outlive it on Windows.
pub(crate) async fn run(
    cmd: &CommandSpec,
    shell: &str,
    cwd: &Path,
    stdin: Option<String>,
    captured: &mut Captured,
    lines: Option<&mut Lines>,
) -> Ended {
    let argv = match cmd {
        CommandSpec::Argv(argv) => argv.clone(),
        CommandSpec::Shell(line) => crate::actions::shell_exec::shell_argv(shell, line),
    };
    let Some((program, args)) = argv.split_first() else {
        return Ended::Failed("empty command".to_owned());
    };
    let child = tokio::process::Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(e) => return Ended::Failed(format!("could not start `{program}`: {e}")),
    };
    let feed = {
        let pipe = child.stdin.take().zip(stdin);
        async move {
            if let Some((mut pipe, text)) = pipe {
                // A command may stop reading before the end, as `head` does.
                let _ = pipe.write_all(text.as_bytes()).await;
            }
        }
    };
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (status, (), (), ()) = tokio::join!(
        child.wait(),
        feed,
        read(stdout, &mut captured.stdout, lines),
        read(stderr, &mut captured.stderr, None),
    );
    match status {
        Ok(status) => Ended::Exited(status),
        Err(e) => Ended::Failed(format!("lost track of `{program}`: {e}")),
    }
}

/// Reads `stream` to its end into `kept`, and into `lines` if given.
async fn read(
    stream: Option<impl AsyncRead + Unpin>,
    kept: &mut Kept,
    mut lines: Option<&mut Lines>,
) {
    let Some(mut stream) = stream else {
        return;
    };
    let mut chunk = vec![0u8; 8 * 1024];
    let mut tick = interval(PROGRESS_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            read = stream.read(&mut chunk) => match read {
                Ok(n @ 1..) => {
                    kept.add(&chunk[..n]);
                    if let Some(lines) = &mut lines {
                        lines.add(&chunk[..n]);
                    }
                }
                _ => return,
            },
            _ = tick.tick(), if lines.is_some() => {
                if let Some(lines) = &mut lines {
                    lines.offer();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn run_here(cmd: CommandSpec, stdin: Option<&str>) -> JobResult {
        let mut captured = Captured::default();
        let dir = std::env::temp_dir();
        let stdin = stdin.map(str::to_owned);
        let ended = run(&cmd, "", &dir, stdin, &mut captured, None).await;
        captured.into_result(ended, 0)
    }

    #[tokio::test]
    async fn a_missing_program_is_a_failed_result_not_a_panic() {
        let missing = CommandSpec::Argv(vec!["trail-no-such-program-exists".to_owned()]);
        let result = run_here(missing, None).await;
        assert!(!result.ok);
        assert_eq!(result.code, None);
        assert!(result.stderr.contains("could not start"));
    }

    #[tokio::test]
    async fn an_empty_argv_is_refused() {
        let result = run_here(CommandSpec::Argv(vec![]), None).await;
        assert!(!result.ok);
        assert_eq!(result.stderr, "empty command");
    }

    #[tokio::test]
    async fn a_shell_command_captures_stdout() {
        let result = run_here(CommandSpec::Shell("echo trail-job".to_owned()), None).await;
        assert!(result.ok, "{result:?}");
        assert_eq!(result.code, Some(0));
        assert!(result.stdout.contains("trail-job"));
        assert!(!result.truncated);
    }

    #[tokio::test]
    async fn a_command_is_fed_its_input() {
        let sort = CommandSpec::Argv(vec!["sort".to_owned()]);
        let result = run_here(sort, Some("pear\napple\n")).await;
        assert!(result.ok, "{result:?}");
        let lines: Vec<&str> = result.stdout.lines().collect();
        assert_eq!(lines, ["apple", "pear"]);
    }

    #[test]
    fn output_past_the_limit_is_dropped_and_said_so() {
        let mut kept = Kept::default();
        kept.add(&vec![b'x'; MAX_OUTPUT_BYTES]);
        assert!(!kept.truncated);
        kept.add(b"more");
        assert_eq!(kept.bytes.len(), MAX_OUTPUT_BYTES);
        assert!(kept.truncated);
    }

    #[tokio::test]
    async fn lines_end_at_line_feeds_and_carriage_returns() {
        let (tx, mut rx) = mpsc::channel(4);
        let mut lines = Lines::new(1, tx);
        lines.add(b"one\r");
        lines.add(b"\ntwo\n\n10%\r20%\rla");
        lines.add(b"st");
        assert_eq!(lines.finish().await, 0);
        let Some(WorkerMsg::PluginJobOutput { lines, .. }) = rx.recv().await else {
            panic!("no lines");
        };
        assert_eq!(lines, ["one", "two", "", "10%", "20%", "last"]);
    }

    #[tokio::test]
    async fn the_oldest_lines_go_when_nobody_is_reading() {
        let (tx, mut rx) = mpsc::channel(1);
        let mut lines = Lines::new(1, tx);
        lines.add(b"first\n");
        lines.offer();
        for n in 0..MAX_WAITING_LINES + 5 {
            lines.add(format!("{n}\n").as_bytes());
            lines.offer();
        }
        rx.recv().await;
        assert_eq!(lines.finish().await, 5);
        let Some(WorkerMsg::PluginJobOutput { lines, .. }) = rx.recv().await else {
            panic!("no lines");
        };
        assert_eq!(lines.first().unwrap(), "5");
    }
}
