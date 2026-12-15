//! Commands plugins run in the background, with `trail.spawn`.
//!
//! Each job is an async task holding a child process, so it costs no thread
//! while it waits and can be stopped by dropping it. Its result comes back as
//! `WorkerMsg::PluginJob`. This module also decides what becomes of jobs still
//! running when Trail closes: they are stopped, except those that asked to be
//! waited for. See `docs/plugin_api_plan.md` §4.7 and §6.6.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinHandle;

use crate::plugin::request::{CommandSpec, JobResult};
use crate::workers::WorkerMsg;

/// How many jobs run at once; further ones wait their turn.
pub const MAX_RUNNING: usize = 8;

/// How much of each output stream a job keeps. The rest is read and thrown
/// away, so the command never blocks on a full pipe.
pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

/// A job that has been started and has not reported.
#[derive(Debug)]
struct Job {
    id: u64,
    plugin: String,
    command: String,
    wait_on_exit: bool,
    task: JoinHandle<()>,
}

/// The jobs plugins have running.
#[derive(Debug)]
pub struct Jobs {
    running: Vec<Job>,
    slots: Arc<Semaphore>,
}

impl Default for Jobs {
    fn default() -> Self {
        Self {
            running: Vec::new(),
            slots: Arc::new(Semaphore::new(MAX_RUNNING)),
        }
    }
}

/// What to run, as [`Jobs::start`] takes it.
#[derive(Debug)]
pub struct JobSpec {
    /// The id handed to Lua, which keys the `on_exit` callback.
    pub id: u64,
    /// The plugin that asked.
    pub plugin: String,
    /// The command.
    pub cmd: CommandSpec,
    /// `[general] shell`, for a command given as a string.
    pub shell: String,
    /// Where to run it.
    pub cwd: PathBuf,
    /// Whether closing Trail waits for it.
    pub wait_on_exit: bool,
}

impl Jobs {
    /// Starts `spec`, reporting on `tx` when it ends.
    ///
    /// # Errors
    ///
    /// Returns a message when there is no async runtime to run it on, which
    /// only happens in a test that never started one.
    pub fn start(&mut self, spec: JobSpec, tx: mpsc::Sender<WorkerMsg>) -> Result<(), String> {
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| "no async runtime to run the job on".to_owned())?;
        let slots = Arc::clone(&self.slots);
        let command = describe(&spec.cmd);
        let (id, plugin, wait_on_exit) = (spec.id, spec.plugin, spec.wait_on_exit);
        let (cmd, shell, cwd) = (spec.cmd, spec.shell, spec.cwd);
        let task = runtime.spawn(async move {
            // The semaphore is never closed, so this only fails if that changes;
            // running without a slot is then better than losing the job.
            let _slot = slots.acquire_owned().await.ok();
            let result = run(&cmd, &shell, &cwd).await;
            // A closed channel means Trail is exiting: nobody is waiting.
            let _ = tx.send(WorkerMsg::PluginJob { id, result }).await;
        });
        self.running.push(Job {
            id,
            plugin,
            command,
            wait_on_exit,
            task,
        });
        Ok(())
    }

    /// Forgets job `id`, which has reported.
    pub fn finished(&mut self, id: u64) {
        self.running.retain(|job| job.id != id);
    }

    /// Stops every job that did not ask to be waited for, and says which are
    /// left, one line each, for the shell to show while Trail waits.
    pub fn stop_for_exit(&mut self) -> Vec<String> {
        self.running.retain(|job| {
            if !job.wait_on_exit {
                job.task.abort();
            }
            job.wait_on_exit && !job.task.is_finished()
        });
        self.running
            .iter()
            .map(|job| {
                format!(
                    "plugin {} is still running `{}` (Ctrl-c stops it)",
                    job.plugin, job.command
                )
            })
            .collect()
    }

    /// Waits for the jobs [`Jobs::stop_for_exit`] left running.
    pub async fn wait_for_rest(&mut self) {
        for job in self.running.drain(..) {
            // An error means the task was aborted or panicked: over either way.
            let _ = job.task.await;
        }
    }
}

/// The command as one short line, safe to print.
fn describe(cmd: &CommandSpec) -> String {
    const MAX_CHARS: usize = 60;
    let text = match cmd {
        CommandSpec::Argv(argv) => argv.join(" "),
        CommandSpec::Shell(line) => line.clone(),
    };
    let text = crate::preview::provider::sanitize(&text);
    if text.chars().count() <= MAX_CHARS {
        return text;
    }
    let mut short: String = text.chars().take(MAX_CHARS - 1).collect();
    short.push('…');
    short
}

/// Runs `cmd` to completion in `cwd`. Dropping the future kills the command.
///
/// Only the process started here is killed. One that a shell started in turn
/// can outlive it on Windows.
async fn run(cmd: &CommandSpec, shell: &str, cwd: &Path) -> JobResult {
    let argv = match cmd {
        CommandSpec::Argv(argv) => argv.clone(),
        CommandSpec::Shell(line) => crate::actions::shell_exec::shell_argv(shell, line),
    };
    let Some((program, args)) = argv.split_first() else {
        return JobResult::failed("empty command".to_owned());
    };
    let child = tokio::process::Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(e) => return JobResult::failed(format!("could not start `{program}`: {e}")),
    };
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (status, out, err) = tokio::join!(child.wait(), read_capped(stdout), read_capped(stderr));
    match status {
        Ok(status) => JobResult {
            ok: status.success(),
            code: status.code(),
            stdout: String::from_utf8_lossy(&out.0).into_owned(),
            stderr: String::from_utf8_lossy(&err.0).into_owned(),
            truncated: out.1 || err.1,
        },
        Err(e) => JobResult::failed(format!("lost track of `{program}`: {e}")),
    }
}

/// Reads `stream` to its end, keeping the first [`MAX_OUTPUT_BYTES`]. Returns
/// what was kept and whether anything was not.
async fn read_capped(stream: Option<impl AsyncRead + Unpin>) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let mut truncated = false;
    let Some(mut stream) = stream else {
        return (kept, truncated);
    };
    let mut chunk = vec![0u8; 8 * 1024];
    while let Ok(n @ 1..) = stream.read(&mut chunk).await {
        let room = MAX_OUTPUT_BYTES - kept.len();
        kept.extend_from_slice(&chunk[..n.min(room)]);
        truncated |= n > room;
    }
    (kept, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn run_here(cmd: CommandSpec) -> JobResult {
        run(&cmd, "", &std::env::temp_dir()).await
    }

    #[tokio::test]
    async fn a_missing_program_is_a_failed_result_not_a_panic() {
        let missing = CommandSpec::Argv(vec!["trail-no-such-program-exists".to_owned()]);
        let result = run_here(missing).await;
        assert!(!result.ok);
        assert_eq!(result.code, None);
        assert!(result.stderr.contains("could not start"));
    }

    #[tokio::test]
    async fn an_empty_argv_is_refused() {
        let result = run_here(CommandSpec::Argv(vec![])).await;
        assert!(!result.ok);
        assert_eq!(result.stderr, "empty command");
    }

    #[tokio::test]
    async fn a_shell_command_captures_stdout() {
        let result = run_here(CommandSpec::Shell("echo trail-job".to_owned())).await;
        assert!(result.ok, "{result:?}");
        assert_eq!(result.code, Some(0));
        assert!(result.stdout.contains("trail-job"));
        assert!(!result.truncated);
    }

    #[tokio::test]
    async fn output_past_the_limit_is_dropped_and_said_so() {
        let long = vec![b'x'; MAX_OUTPUT_BYTES + 10];
        let (kept, truncated) = read_capped(Some(long.as_slice())).await;
        assert_eq!(kept.len(), MAX_OUTPUT_BYTES);
        assert!(truncated);
        let exact = vec![b'x'; MAX_OUTPUT_BYTES];
        assert!(!read_capped(Some(exact.as_slice())).await.1);
    }

    /// A command that outlives any test that forgets to stop it.
    fn slow() -> CommandSpec {
        CommandSpec::Argv(if cfg!(windows) {
            ["ping", "-n", "60", "127.0.0.1"].map(str::to_owned).into()
        } else {
            ["sleep", "60"].map(str::to_owned).into()
        })
    }

    fn spec(id: u64, cmd: CommandSpec, wait_on_exit: bool) -> JobSpec {
        JobSpec {
            id,
            plugin: "test".to_owned(),
            cmd,
            shell: String::new(),
            cwd: std::env::temp_dir(),
            wait_on_exit,
        }
    }

    #[tokio::test]
    async fn closing_stops_jobs_except_those_that_asked_to_finish() {
        let (tx, mut rx) = mpsc::channel(4);
        let mut jobs = Jobs::default();
        jobs.start(spec(1, slow(), false), tx.clone()).unwrap();
        let quick = CommandSpec::Shell("echo done".to_owned());
        jobs.start(spec(2, quick, true), tx).unwrap();

        let lines = jobs.stop_for_exit();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("plugin test") && lines[0].contains("echo done"));

        let started = std::time::Instant::now();
        jobs.wait_for_rest().await;
        assert!(started.elapsed().as_secs() < 30, "the slow job was stopped");
        assert!(matches!(
            rx.recv().await,
            Some(WorkerMsg::PluginJob { id: 2, .. })
        ));
    }
}
