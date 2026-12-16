//! Commands plugins run in the background, with `trail.spawn`.
//!
//! Each job is an async task holding a child process, so it costs no thread
//! while it waits and can be stopped. Its output comes back line by line as
//! `WorkerMsg::PluginJobOutput`, if the plugin asked, and its result as
//! `WorkerMsg::PluginJob`. This module also keeps how far a job says it has
//! got, for the status bar, and decides what becomes of jobs still running when
//! Trail closes: they are stopped, except those that asked to be waited for.
//! Running the command itself is `capture`'s part. See
//! `docs/plugin_api_plan.md` §4.7 and §6.6.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot, Semaphore};
use tokio::task::JoinHandle;

use crate::actions::progress;
use crate::plugin::capture::{self, Captured, Ended, Lines};
use crate::plugin::request::CommandSpec;
use crate::preview::provider::sanitize;
use crate::workers::WorkerMsg;

/// How many jobs run at once; further ones wait their turn.
pub const MAX_RUNNING: usize = 8;

/// How far a job has got, as its plugin says with `trail.progress`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JobProgress {
    /// How much is done, in whatever unit `total` is in.
    pub done: f64,
    /// How much there is to do. Without it there is no bar.
    pub total: Option<f64>,
    /// A few words beside the bar, or in place of it.
    pub text: Option<String>,
}

impl JobProgress {
    /// The percentage done, rounded down, when there is a total.
    fn percent(&self) -> Option<u64> {
        let total = self.total.filter(|total| *total > 0.0)?;
        Some((self.done / total * 100.0).clamp(0.0, 100.0) as u64)
    }
}

/// A job that has been started and has not reported.
#[derive(Debug)]
pub struct Job {
    /// The id `trail.spawn` returned.
    pub id: u64,
    /// The plugin that started it.
    pub plugin: String,
    /// What the status bar calls it; without one it is not shown.
    pub title: Option<String>,
    /// When it was started.
    pub started: Instant,
    progress: JobProgress,
    command: String,
    wait_on_exit: bool,
    /// Asks the task to stop the command. `None` once asked.
    cancel: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl Job {
    /// The job as the status bar shows it, in at most `width` columns if it
    /// can: `uploading ▕████░░░░░░▏ 42% · 3 files`. `None` without a title.
    pub fn describe(&self, width: usize) -> Option<String> {
        let title = sanitize(self.title.as_deref()?);
        let text = self.progress.text.as_deref().map(sanitize);
        let percent = self.progress.percent();
        Some(progress::lay_out(&title, percent, text.as_slice(), width))
    }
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

/// What `trail.spawn` was given.
#[derive(Debug, Clone, PartialEq)]
pub struct JobSpec {
    /// The id handed to Lua, which keys the `on_exit` callback.
    pub id: u64,
    /// The command.
    pub cmd: CommandSpec,
    /// Where to run it; the current directory when `None`.
    pub cwd: Option<String>,
    /// What the status bar calls it.
    pub title: Option<String>,
    /// Whether the plugin wants the lines of stdout as they arrive.
    pub wants_output: bool,
    /// Text to feed the command.
    pub stdin: Option<String>,
    /// How long it may run.
    pub timeout: Option<Duration>,
    /// Whether closing Trail waits for it, instead of stopping it.
    pub wait_on_exit: bool,
}

impl Jobs {
    /// Starts `spec` for `plugin` in `cwd`, reporting on `tx`. A command given
    /// as a string goes through `shell`, the `[general] shell` value.
    ///
    /// # Errors
    ///
    /// Returns a message when there is no async runtime to run it on, which
    /// only happens in a test that never started one.
    pub fn start(
        &mut self,
        spec: JobSpec,
        plugin: &str,
        shell: String,
        cwd: PathBuf,
        tx: mpsc::Sender<WorkerMsg>,
    ) -> Result<(), String> {
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| "no async runtime to run the job on".to_owned())?;
        let slots = Arc::clone(&self.slots);
        let (cancel, cancelled) = oneshot::channel::<()>();
        let job = |task| Job {
            id: spec.id,
            plugin: plugin.to_owned(),
            title: spec.title.clone().filter(|t| !t.trim().is_empty()),
            started: Instant::now(),
            progress: JobProgress::default(),
            command: describe(&spec.cmd),
            wait_on_exit: spec.wait_on_exit,
            cancel: Some(cancel),
            task,
        };
        let (id, cmd, stdin, timeout) =
            (spec.id, spec.cmd.clone(), spec.stdin.clone(), spec.timeout);
        let mut lines = spec.wants_output.then(|| Lines::new(id, tx.clone()));
        let task = runtime.spawn(async move {
            let mut captured = Captured::default();
            let work = async {
                // The semaphore is never closed, so this only fails if that
                // changes; running without a slot is then better than losing
                // the job.
                let _slot = slots.acquire_owned().await.ok();
                let run = capture::run(&cmd, &shell, &cwd, stdin, &mut captured, lines.as_mut());
                match timeout {
                    Some(limit) => tokio::time::timeout(limit, run)
                        .await
                        .unwrap_or(Ended::TimedOut),
                    None => run.await,
                }
            };
            // Leaving `work` behind drops the command, which stops it. An error
            // means the sender went without asking, so there is no cancelling.
            let asked = async {
                if cancelled.await.is_err() {
                    std::future::pending::<()>().await;
                }
            };
            let ended = tokio::select! {
                ended = work => ended,
                () = asked => Ended::Cancelled,
            };
            let dropped_lines = match &mut lines {
                Some(lines) => lines.finish().await,
                None => 0,
            };
            let result = captured.into_result(ended, dropped_lines);
            // A closed channel means Trail is exiting: nobody is waiting.
            let _ = tx.send(WorkerMsg::PluginJob { id, result }).await;
        });
        self.running.push(job(task));
        Ok(())
    }

    /// The jobs that have not ended, oldest first.
    pub fn running(&self) -> &[Job] {
        &self.running
    }

    /// Stops job `id` if `plugin` started it and it is still running. Its
    /// `on_exit` is told. One that has just ended is left alone, which is why
    /// this reports nothing.
    pub fn cancel(&mut self, plugin: &str, id: u64) {
        let job = self.find(plugin, id);
        if let Some(cancel) = job.and_then(|job| job.cancel.take()) {
            // An error means the job has just ended by itself.
            let _ = cancel.send(());
        }
    }

    /// Records how far job `id` has got, if `plugin` started it. Returns
    /// whether the status bar shows it.
    pub fn set_progress(&mut self, plugin: &str, id: u64, progress: JobProgress) -> bool {
        match self.find(plugin, id) {
            Some(job) => {
                job.progress = progress;
                job.title.is_some()
            }
            None => false,
        }
    }

    fn find(&mut self, plugin: &str, id: u64) -> Option<&mut Job> {
        self.running
            .iter_mut()
            .find(|job| job.id == id && job.plugin == plugin)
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
    ///
    /// The channel they report on must be closed by then, or have room: nothing
    /// reads it any more.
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
    let text = sanitize(&text);
    if text.chars().count() <= MAX_CHARS {
        return text;
    }
    let mut short: String = text.chars().take(MAX_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::request::JobResult;

    /// A command that outlives any test that forgets to stop it.
    fn slow() -> CommandSpec {
        CommandSpec::Argv(if cfg!(windows) {
            ["ping", "-n", "60", "127.0.0.1"].map(str::to_owned).into()
        } else {
            ["sleep", "60"].map(str::to_owned).into()
        })
    }

    fn spec(id: u64, cmd: CommandSpec) -> JobSpec {
        JobSpec {
            id,
            cmd,
            cwd: None,
            title: None,
            wants_output: false,
            stdin: None,
            timeout: None,
            wait_on_exit: false,
        }
    }

    fn start(jobs: &mut Jobs, spec: JobSpec, tx: &mpsc::Sender<WorkerMsg>) {
        let cwd = std::env::temp_dir();
        jobs.start(spec, "test", String::new(), cwd, tx.clone())
            .unwrap();
    }

    async fn result(rx: &mut mpsc::Receiver<WorkerMsg>) -> JobResult {
        let wait = Duration::from_secs(30);
        match tokio::time::timeout(wait, rx.recv()).await {
            Ok(Some(WorkerMsg::PluginJob { result, .. })) => result,
            other => panic!("no result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn closing_stops_jobs_except_those_that_asked_to_finish() {
        let (tx, _rx) = mpsc::channel(4);
        let mut jobs = Jobs::default();
        start(&mut jobs, spec(1, slow()), &tx);
        let mut quick = spec(2, CommandSpec::Shell("echo done".to_owned()));
        quick.wait_on_exit = true;
        start(&mut jobs, quick, &tx);

        let lines = jobs.stop_for_exit();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("plugin test") && lines[0].contains("echo done"));

        let started = Instant::now();
        jobs.wait_for_rest().await;
        assert!(started.elapsed().as_secs() < 30, "the slow job was stopped");
        assert!(jobs.running().is_empty());
    }

    #[tokio::test]
    async fn a_cancelled_job_stops_and_says_so() {
        let (tx, mut rx) = mpsc::channel(4);
        let mut jobs = Jobs::default();
        start(&mut jobs, spec(1, slow()), &tx);
        jobs.cancel("somebody else", 1);
        assert!(
            jobs.running()[0].cancel.is_some(),
            "only the plugin that started it can"
        );
        jobs.cancel("test", 1);
        let result = result(&mut rx).await;
        assert!(result.cancelled && !result.ok && !result.timed_out);
    }

    #[tokio::test]
    async fn a_job_past_its_timeout_is_stopped() {
        let (tx, mut rx) = mpsc::channel(4);
        let mut jobs = Jobs::default();
        let mut job = spec(1, slow());
        job.timeout = Some(Duration::from_millis(100));
        start(&mut jobs, job, &tx);
        let result = result(&mut rx).await;
        assert!(result.timed_out && !result.ok && !result.cancelled);
    }

    #[tokio::test]
    async fn a_job_is_shown_by_its_title_and_progress() {
        let (tx, _rx) = mpsc::channel(4);
        let mut jobs = Jobs::default();
        start(&mut jobs, spec(1, slow()), &tx);
        assert_eq!(jobs.running()[0].describe(80), None, "silent by default");

        let mut titled = spec(2, slow());
        titled.title = Some("uploading".to_owned());
        start(&mut jobs, titled, &tx);
        assert_eq!(jobs.running()[1].describe(80).unwrap(), "uploading");
        let mut progress = JobProgress {
            done: 1.0,
            total: Some(4.0),
            text: Some("a.txt".to_owned()),
        };
        assert!(jobs.set_progress("test", 2, progress.clone()));
        assert_eq!(
            jobs.running()[1].describe(80).unwrap(),
            "uploading ▕██░░░░░░░░▏ 25% · a.txt"
        );
        assert_eq!(jobs.running()[1].describe(14).unwrap(), "uploading 25%");
        progress.total = None;
        jobs.set_progress("test", 2, progress);
        assert_eq!(jobs.running()[1].describe(80).unwrap(), "uploading · a.txt");
    }
}
