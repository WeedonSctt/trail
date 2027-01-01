//! Async worker pool: `WorkerMsg` enum, spawn/dispatch helpers, mpsc plumbing.
//!
//! The terminal panel's session threads report on the same channel
//! (`TerminalOutput`, `TerminalExited`), though they are OS threads rather than
//! pool tasks — see `crate::terminal::session`.
//!
//! Workers do anything that could be slow (git status, filesystem watching,
//! syntax highlighting, image decoding) and report results back to the UI
//! thread over a single `mpsc` channel drained once per UI tick.
//!
//! Architecture contract (§4 of `trail_architecture.md`):
//! - Every task sends its result as a `WorkerMsg` over the shared `Sender`.
//! - Every `WorkerMsg::Preview` / `WorkerMsg::ImageMeta` carries the
//!   `generation` it was spawned for; `merge()` compares it against
//!   `state.preview.generation` and drops the message if they don't match.
//! - Workers never touch `ratatui`/`crossterm` state directly.

pub mod fswatch;
pub mod git;
pub mod git_log;
pub mod highlight;
pub mod image_decode;

// Re-export the git cache type so callers don't need to reach into the git
// submodule directly.
pub use git::GitCache;

use std::path::PathBuf;

use tokio::sync::mpsc;

use crate::app::state::{AppState, GitDirState, GitFileStatus};
use crate::preview::provider::PreviewContent;

// ── Channel helpers ───────────────────────────────────────────────────────────

/// Creates the bounded `(Sender, Receiver)` pair used between the worker pool
/// and the UI thread.
///
/// The bound of 64 is generous enough to absorb short bursts (e.g. rapid
/// navigation through a large directory) without blocking worker tasks, while
/// still providing back-pressure if the UI thread falls behind.
pub fn channel() -> (mpsc::Sender<WorkerMsg>, mpsc::Receiver<WorkerMsg>) {
    mpsc::channel(64)
}

// ── WorkerMsg ─────────────────────────────────────────────────────────────────

/// All messages that worker tasks can send back to the UI thread.
///
/// The single-enum design (one channel, one receiver) was decided in the
/// implementation plan's Decision Log over per-domain channels, to keep the
/// event loop `select!` simple and avoid priority inversion.
#[derive(Debug)]
pub enum WorkerMsg {
    /// A job a plugin started with `trail.spawn` has finished.
    ///
    /// Not generation-guarded: a job belongs to the plugin that started it,
    /// not to the selection, and the plugin's callback decides whether the
    /// result is still relevant.
    PluginJob {
        /// The id `trail.spawn` returned.
        id: u64,
        /// What the command produced.
        result: crate::plugin::request::JobResult,
    },

    /// A job that a plugin wants the output of has printed some lines. Sent at
    /// most about ten times a second.
    PluginJobOutput {
        /// The id `trail.spawn` returned.
        id: u64,
        /// Complete lines of its stdout, in order.
        lines: Vec<String>,
    },

    /// Git repository state for `path` has been computed.
    ///
    /// `file_statuses` maps entry filenames to their git status for the
    /// current directory. Both fields are `None` when the path is not inside
    /// a git repository.
    Git {
        /// The directory this result is for.
        path: PathBuf,
        /// Repository-level state (branch, dirty flag); `None` outside a repo.
        state: Option<GitDirState>,
        /// Per-file status map: filename → `GitFileStatus`.
        file_statuses: Vec<(String, GitFileStatus)>,
    },

    /// The filesystem watcher detected a change in `path` after the debounce
    /// window elapsed.
    FsChanged {
        /// The directory where changes were detected.
        path: PathBuf,
    },

    /// An async preview result is ready.
    ///
    /// `generation` must match `state.preview.generation` or the message is
    /// dropped by `merge()` — this is the generation-guard invariant.
    ///
    /// The path this preview is for (additional staleness guard).
    #[allow(dead_code)]
    Preview {
        /// The generation counter at the time the preview was requested.
        generation: u64,
        /// The path this preview is for (additional staleness guard).
        path: PathBuf,
        /// The rendered content.
        content: PreviewContent,
        /// Whether the file continues past the loaded content, because the
        /// worker stopped at `[preview] max_lines`.
        truncated: bool,
        /// Whether the worker found the file to be text, or `None` when it never
        /// got far enough to tell.
        ///
        /// Cached on the matching entry by [`merge`] even when the preview
        /// itself is stale: it is a fact about the file, not about the selection,
        /// and it is what spares the next preview of that entry a worker round
        /// trip.
        is_text: Option<bool>,
    },

    /// Image metadata (dimensions, format) is ready.
    ///
    /// Like `Preview`, guarded by `generation`.
    #[allow(dead_code)]
    ImageMeta {
        /// The generation counter at the time the metadata request was made.
        generation: u64,
        /// The path this metadata is for.
        path: PathBuf,
        /// The rendered metadata content.
        content: PreviewContent,
    },

    /// A terminal panel shell produced output.
    ///
    /// Carries no data: the output is already in the session's screen. At most
    /// one is in flight per session until the next frame is drawn.
    TerminalOutput {
        /// The session that produced it.
        id: u64,
    },

    /// A terminal panel shell exited.
    TerminalExited {
        /// The session that exited.
        id: u64,
        /// Its exit code, when the platform reported one.
        code: Option<u32>,
    },

    /// A background copy or move got further. Sent at most about ten times a
    /// second, so a fast copy cannot flood the channel.
    TransferProgress {
        /// The transfer job.
        id: u64,
        /// Entries, files and bytes done, against the job's totals.
        progress: crate::actions::progress::Progress,
    },

    /// A background copy or move finished.
    TransferDone {
        /// What became of each entry.
        report: crate::actions::transfer::TransferReport,
    },

    /// A background delete got further. Throttled like [`Self::TransferProgress`].
    DeleteProgress {
        /// The delete job.
        id: u64,
        /// Items gone, against the job's total.
        progress: crate::actions::deletion::DeleteProgress,
    },

    /// A background delete finished.
    DeleteDone {
        /// What became of each entry.
        report: crate::actions::deletion::DeleteReport,
    },

    /// The git view's lookup of one entry's last commit finished.
    GitEntry {
        /// The entry looked up.
        path: std::path::PathBuf,
        /// What its history says.
        history: crate::workers::git_log::EntryHistory,
    },

    /// A deep search (`/@…`) found more paths, or its matcher moved on.
    DeepSearchTick,

    /// The OS handler started by `o` in the background has exited
    /// ([`crate::actions::os_open`]).
    Opened {
        /// The entry it was asked to open.
        path: std::path::PathBuf,
        /// The directory it ran in, for plugins told of the run.
        cwd: std::path::PathBuf,
        /// Who asked for it, which decides who hears how it went.
        origin: crate::plugin::request::Origin,
        /// How the handler ended.
        report: crate::actions::run_report::RunReport,
    },

    /// The items behind a delete confirmation have been counted.
    DeleteCount {
        /// Which confirmation asked; a late answer for an earlier one is dropped.
        generation: u64,
        /// Items the delete would remove.
        items: u64,
    },
}

// ── merge ─────────────────────────────────────────────────────────────────────

/// Applies a `WorkerMsg` to `state`, enforcing the generation-guard for
/// preview-related messages.
///
/// # Generation-guard invariant
///
/// Every time the user moves to a new entry, `state.preview.generation` is
/// incremented. Workers tag their results with the generation they were
/// spawned for. If `msg.generation != state.preview.generation` by the time
/// the result arrives, the selection has already moved on and the result is
/// silently dropped — never rendered.
///
/// This prevents stale previews from a slow worker for entry N appearing
/// while the user is already viewing entry N+k.
///
/// Callers should call this once per UI tick for each message drained from the
/// worker channel.
pub fn merge(msg: WorkerMsg, state: &mut AppState) {
    match msg {
        WorkerMsg::PluginJob { id, result } => {
            state.plugins.jobs.finished(id);
            if let Some(engine) = &state.plugin_engine {
                engine.fire_job(state, id, &result);
            }
            // The callback's requests are applied by the caller's plugin
            // settle, like any hook's.
            state.dirty = true;
        }

        WorkerMsg::PluginJobOutput { id, lines } => {
            if let Some(engine) = &state.plugin_engine {
                engine.fire_job_output(state, id, lines);
            }
        }

        WorkerMsg::Git {
            path,
            state: git_state,
            file_statuses,
        } => {
            // Only apply if the result is for the directory we are currently in.
            if path != state.cwd {
                tracing::debug!(
                    ?path,
                    cwd = ?state.cwd,
                    "dropping stale Git result for different directory"
                );
                return;
            }

            state.git = git_state;
            // Something in the directory or the repository changed: the last
            // commits the git view looked up may be out of date.
            state.git_view.forget();

            // Apply per-file statuses to the matching entries.
            for entry in state.entries.iter_mut() {
                let status = file_statuses
                    .iter()
                    .find(|(name, _)| *name == entry.file_name)
                    .map(|(_, s)| s.clone());
                entry.git_status = status;
            }

            state.dirty = true;
            tracing::debug!(?path, "merged Git worker result");
        }

        WorkerMsg::FsChanged { path } => {
            // Handled by the event loop: the loop receives FsChanged, refreshes,
            // and re-spawns git. This arm is included for completeness but the
            // event loop treats FsChanged as a special case and calls
            // state.refresh() directly.
            tracing::debug!(?path, "FsChanged received in merge (handled by event loop)");
        }

        WorkerMsg::Preview {
            generation,
            path,
            content,
            truncated,
            is_text,
        } => {
            // Applied before either guard: what a file *is* does not go stale
            // when the selection moves, and caching it is what keeps the next
            // preview of this entry off the worker pool.
            if let Some(is_text) = is_text {
                state.classify_entry(&path, is_text);
            }

            // Generation-guard: drop if the selection has moved on.
            if generation != state.preview.generation {
                tracing::debug!(
                    generation,
                    current = state.preview.generation,
                    "dropping stale Preview result (generation mismatch)"
                );
                return;
            }
            // Secondary path guard.
            if path != state.preview.for_path {
                tracing::debug!(
                    ?path,
                    current_path = ?state.preview.for_path,
                    "dropping stale Preview result (path mismatch)"
                );
                return;
            }
            state.preview.content = content;
            // Set after both guards, so a stale worker can never mark the
            // current preview as truncated.
            state.preview.truncated = truncated;
            state.dirty = true;
            tracing::debug!(?path, generation, truncated, "merged Preview worker result");
        }

        WorkerMsg::ImageMeta {
            generation,
            path,
            content,
        } => {
            // Same generation-guard as Preview.
            if generation != state.preview.generation {
                tracing::debug!(
                    generation,
                    current = state.preview.generation,
                    "dropping stale ImageMeta result (generation mismatch)"
                );
                return;
            }
            if path != state.preview.for_path {
                tracing::debug!(
                    ?path,
                    current_path = ?state.preview.for_path,
                    "dropping stale ImageMeta result (path mismatch)"
                );
                return;
            }
            state.preview.content = content;
            // Image metadata is always complete; clear any truncation marker
            // left by an earlier preview of the same path.
            state.preview.truncated = false;
            state.dirty = true;
            tracing::debug!(?path, generation, "merged ImageMeta worker result");
        }

        WorkerMsg::TerminalOutput { id } => {
            tracing::trace!(id, "terminal output");
            state.terminal.note_output();
        }

        WorkerMsg::TerminalExited { id, code } => {
            tracing::debug!(id, ?code, "terminal shell exited");
            if state.terminal.on_exit(id) {
                state.dirty = true;
            }
        }

        WorkerMsg::TransferProgress { id, progress } => {
            if state.transfers.progress(id, progress) {
                state.dirty = true;
            }
        }

        WorkerMsg::TransferDone { report } => {
            crate::actions::transfer::finish(state, report);
        }

        WorkerMsg::DeleteProgress { id, progress } => {
            if state.deletions.progress(id, progress) {
                state.dirty = true;
            }
        }

        WorkerMsg::DeleteDone { report } => {
            crate::actions::deletion::finish(state, report);
        }

        WorkerMsg::GitEntry { path, history } => {
            if state.git_view.answered(path, history) {
                state.dirty = true;
            }
        }

        WorkerMsg::DeepSearchTick => state.refresh_deep_search(),

        WorkerMsg::Opened {
            path,
            cwd,
            origin,
            report,
        } => {
            let opens = crate::summary::Opens::OsHandler(path);
            state.stats.record_open(&opens, &report.result, None, None);
            // As for a run that had the terminal: a failure reaches the status
            // bar, and plugins hear of the run either way.
            crate::actions::report_run(state, &report, cwd, origin);
            state.dirty = true;
        }

        WorkerMsg::DeleteCount { generation, items } => {
            if state.deletions.counted(generation, items) && state.pending_delete {
                state.dirty = true;
            }
        }
    }
}
