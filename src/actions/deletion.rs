//! Deletes that run off the UI thread, with progress in the status bar.
//!
//! `dd` on a large folder used to call `fs_ops::delete` on the UI thread, which
//! froze Trail until the last file was gone, with no sign it was working
//! (invariant 1). A confirmed delete is now a [`DeleteJob`] on the blocking
//! pool. It counts what will go, then deletes, reporting how many items are
//! gone over the worker channel, and ends with a [`DeleteReport`].
//!
//! An *item* is anything that goes away: a file, a folder, a link, and each
//! file and folder inside a folder. A folder holding two files is three items.
//!
//! The confirmation counts too: while it is showing, the selection is counted
//! in the background, and the prompt grows `3 000 items` once the answer is in.
//! The user can answer before then; the count is only information.

use std::path::{Path, PathBuf};
use std::time::Instant;

use tokio::sync::mpsc;

use crate::actions::fs_ops::{self, DeleteMode};
use crate::actions::progress::{self, Throttle};
use crate::app::mode::Mode;
use crate::app::state::AppState;
use crate::workers::WorkerMsg;

/// How far a delete has got, in items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeleteProgress {
    /// Still counting what will go, so `total` is not known yet.
    pub counting: bool,
    /// Items gone so far.
    pub done: u64,
    /// Items the job will remove.
    pub total: u64,
}

impl DeleteProgress {
    /// How far along, 0–100. Zero while nothing is known.
    pub fn percent(&self) -> u64 {
        if self.total == 0 {
            return 0;
        }
        (self.done.min(self.total) * 100) / self.total
    }
}

/// A batch of entries to delete, in order, all the same way.
#[derive(Debug, Clone)]
pub struct DeleteJob {
    /// Identifies the job in progress messages and its report.
    pub id: u64,
    /// The recycle bin, or gone for good.
    pub mode: DeleteMode,
    /// What to delete.
    pub paths: Vec<PathBuf>,
}

/// What became of a [`DeleteJob`]. Every entry ends up in exactly one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteReport {
    /// The job this answers.
    pub id: u64,
    /// How it deleted.
    pub mode: DeleteMode,
    /// Entries deleted.
    pub deleted: Vec<PathBuf>,
    /// Entries that no longer existed when their turn came.
    pub vanished: Vec<PathBuf>,
    /// Entries that could not be deleted, with the reason.
    pub failed: Vec<(PathBuf, String)>,
}

impl DeleteReport {
    /// One status-bar line, as `dd` has always worded it: `deleted: notes.txt`
    /// for one entry, `3 moved to the recycle bin, 1 gone` for several.
    pub fn summary(&self) -> String {
        let total = self.deleted.len() + self.vanished.len() + self.failed.len();
        if total == 1 {
            if let Some(path) = self.deleted.first() {
                return match self.mode {
                    DeleteMode::Trash => {
                        format!("moved to the recycle bin: {}", display_name(path))
                    }
                    DeleteMode::Permanent => format!("deleted: {}", display_name(path)),
                };
            }
            if let Some((_, reason)) = self.failed.first() {
                return format!("delete: {reason}");
            }
            if let Some(path) = self.vanished.first() {
                return format!("delete: {} no longer exists", display_name(path));
            }
        }
        let verb = match self.mode {
            DeleteMode::Trash => "moved to the recycle bin",
            DeleteMode::Permanent => "deleted",
        };
        let mut report = format!("{} {verb}", self.deleted.len());
        if !self.vanished.is_empty() {
            report.push_str(&format!(", {} gone", self.vanished.len()));
        }
        if let Some((_, reason)) = self.failed.first() {
            report.push_str(&format!(", {} failed ({reason})", self.failed.len()));
        }
        report
    }

    /// Whether to show it as an error: something could not be deleted.
    pub fn has_failures(&self) -> bool {
        !self.failed.is_empty()
    }
}

/// The file name of `path`, or the whole path when it has none.
fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| crate::pathfmt::display(path))
}

/// How many items deleting `path` removes: 1 for a file or a link, and for a
/// folder 1 plus everything inside it. Links are never followed, so a link to
/// a large folder counts as one. Zero when `path` does not exist.
///
/// Blocking: walks the whole tree. Unreadable folders count as one item.
pub fn count_items(path: &Path) -> u64 {
    let Ok(meta) = path.symlink_metadata() else {
        return 0;
    };
    if !meta.is_dir() {
        return 1;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 1;
    };
    1 + entries
        .flatten()
        .map(|entry| count_items(&entry.path()))
        .sum::<u64>()
}

/// Runs `job` to completion, calling `progress` once everything is counted
/// and then as items go.
///
/// Blocking: this does the deleting. Keeps going after a failure, so one
/// locked file does not stop the rest, and the report says what happened to
/// each entry.
///
/// A delete to the recycle bin moves each entry in one step, so it reports
/// once per entry; a permanent delete reports every file and folder.
pub fn run(job: &DeleteJob, mut progress: impl FnMut(&DeleteProgress)) -> DeleteReport {
    let mut report = DeleteReport {
        id: job.id,
        mode: job.mode,
        deleted: Vec::new(),
        vanished: Vec::new(),
        failed: Vec::new(),
    };
    let counts: Vec<u64> = job.paths.iter().map(|p| count_items(p)).collect();
    let mut state = DeleteProgress {
        counting: false,
        done: 0,
        total: counts.iter().sum(),
    };
    progress(&state);

    for (path, &count) in job.paths.iter().zip(&counts) {
        let before = state.done;
        // `symlink_metadata` rather than `exists`: a dangling link is still an
        // entry, and can still be deleted.
        if path.symlink_metadata().is_err() {
            report.vanished.push(path.clone());
            state.total = state.total.saturating_sub(count);
            progress(&state);
            continue;
        }
        let result = match job.mode {
            DeleteMode::Trash => fs_ops::delete(path, DeleteMode::Trash),
            DeleteMode::Permanent => fs_ops::remove_reporting(path, &mut || {
                state.done += 1;
                progress(&state);
            }),
        };
        match result {
            Ok(()) => {
                state.done = before + count;
                report.deleted.push(path.clone());
            }
            Err(e) => {
                // What did go stays gone: count it, and drop the rest from the
                // total so the bar can still reach the end.
                let gone = state.done - before;
                state.total = state.total.saturating_sub(count - gone.min(count));
                report.failed.push((path.clone(), e.to_string()));
            }
        }
        progress(&state);
    }
    report
}

/// A delete running in the background, as the status bar shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDeletion {
    /// The job.
    pub id: u64,
    /// The recycle bin, or gone for good.
    pub mode: DeleteMode,
    /// How far it has got.
    pub progress: DeleteProgress,
    /// The folder the entries are in, for the exit summary.
    pub dir: PathBuf,
}

/// The item count the delete confirmation shows, once it is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PromptCount {
    /// Which confirmation the count belongs to; a late answer for an earlier
    /// one is dropped.
    pub generation: u64,
    /// The count, once the background walk has finished.
    pub items: Option<u64>,
}

/// The deletes running in the background, and the channel they report on.
#[derive(Debug, Default)]
pub struct Deletions {
    sender: Option<mpsc::Sender<WorkerMsg>>,
    next_id: u64,
    active: Vec<ActiveDeletion>,
    prompt: PromptCount,
}

impl Deletions {
    /// Connects the worker channel. Until this is called, as in tests, a
    /// delete runs to completion before [`start`] returns.
    pub fn attach(&mut self, sender: mpsc::Sender<WorkerMsg>) {
        self.sender = Some(sender);
    }

    /// The deletes still running, oldest first.
    pub fn active(&self) -> &[ActiveDeletion] {
        &self.active
    }

    /// Records progress for job `id`. Returns whether that changed anything to
    /// draw (false for a job that has already finished).
    pub fn progress(&mut self, id: u64, progress: DeleteProgress) -> bool {
        match self.active.iter_mut().find(|d| d.id == id) {
            Some(deletion) => {
                deletion.progress = progress;
                true
            }
            None => false,
        }
    }

    /// The item count for the confirmation showing now, if it is known.
    pub fn prompt_items(&self) -> Option<u64> {
        self.prompt.items
    }

    /// Takes a count from the background walk. Returns whether it belongs to
    /// the confirmation showing now.
    pub fn counted(&mut self, generation: u64, items: u64) -> bool {
        if generation != self.prompt.generation {
            return false;
        }
        self.prompt.items = Some(items);
        true
    }
}

/// What `dd` deletes, most specific first: a visual range is what the user is
/// looking at right now, then the marks, then the selection.
pub fn targets(state: &AppState) -> Vec<PathBuf> {
    if matches!(state.mode, Mode::Visual { .. }) {
        crate::app::marks::visual_paths(state)
    } else if !state.marks.is_empty() {
        state.marks.paths().cloned().collect()
    } else {
        state
            .selected_entry()
            .map(|e| vec![e.path.clone()])
            .unwrap_or_default()
    }
}

/// Starts counting `paths` for the confirmation that has just opened. The
/// answer arrives as [`WorkerMsg::DeleteCount`]. Without a worker channel, as
/// in tests, nothing is counted and the prompt shows no count.
pub fn count_for_prompt(state: &mut AppState, paths: Vec<PathBuf>) {
    let deletions = &mut state.deletions;
    deletions.prompt.generation += 1;
    deletions.prompt.items = None;
    let generation = deletions.prompt.generation;
    let Some((tx, runtime)) = deletions
        .sender
        .clone()
        .zip(tokio::runtime::Handle::try_current().ok())
    else {
        return;
    };
    runtime.spawn_blocking(move || {
        let items = paths.iter().map(|p| count_items(p)).sum();
        let _ = tx.blocking_send(WorkerMsg::DeleteCount { generation, items });
    });
}

/// Deletes `paths` in the background, the way `mode` says.
///
/// Without a worker channel or a runtime, as in tests, it runs to completion
/// here and reports at once.
pub fn start(state: &mut AppState, mode: DeleteMode, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let id = state.deletions.next_id;
    state.deletions.next_id += 1;
    let job = DeleteJob { id, mode, paths };

    let background = state
        .deletions
        .sender
        .clone()
        .zip(tokio::runtime::Handle::try_current().ok());
    let Some((tx, runtime)) = background else {
        let report = run(&job, |_| {});
        finish(state, report);
        return;
    };

    let dir = job.paths[0]
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    state.deletions.active.push(ActiveDeletion {
        id,
        mode,
        progress: DeleteProgress {
            counting: true,
            ..DeleteProgress::default()
        },
        dir,
    });
    state.dirty = true;
    runtime.spawn_blocking(move || {
        let mut throttle = Throttle::new(progress::PROGRESS_EVERY);
        let report = run(&job, |progress| {
            if !throttle.allow(Instant::now()) {
                return;
            }
            let _ = tx.try_send(WorkerMsg::DeleteProgress {
                id,
                progress: *progress,
            });
        });
        if tx.blocking_send(WorkerMsg::DeleteDone { report }).is_err() {
            tracing::debug!(id, "delete finished after the UI went away");
        }
    });
}

/// Applies a finished delete: marks, counters, the notice, and a fresh
/// listing. Deleted and vanished entries leave the mark set; one that could not
/// be deleted stays marked, so the user can see which and try again.
pub fn finish(state: &mut AppState, report: DeleteReport) {
    state.deletions.active.retain(|d| d.id != report.id);
    for path in report.deleted.iter().chain(&report.vanished) {
        state.marks.remove(path);
    }
    match report.mode {
        DeleteMode::Trash => state.stats.trashed += report.deleted.len(),
        DeleteMode::Permanent => state.stats.deleted += report.deleted.len(),
    }
    let summary = report.summary();
    if report.has_failures() {
        state.set_error(summary);
    } else {
        state.notify(summary);
    }
    if let Err(e) = state.refresh() {
        tracing::warn!("refresh after delete failed: {e}");
    }
    state.dirty = true;
}

/// The verb for a delete in progress: `deleting`, or `recycling` for the bin.
pub fn progressive(mode: DeleteMode) -> &'static str {
    match mode {
        DeleteMode::Trash => "recycling",
        DeleteMode::Permanent => "deleting",
    }
}

/// The status-bar line for a delete, in at most `width` columns:
/// `deleting ▕███░░░░░░░▏ 1 200 / 3 000`.
///
/// Narrower, it drops the bar, then the counts, down to `deleting 40%`. While
/// it counts, `deleting · counting…`.
pub fn describe(mode: DeleteMode, progress: &DeleteProgress, width: usize) -> String {
    const BAR_CELLS: u64 = 10;
    let verb = progressive(mode);
    if progress.counting {
        return format!("{verb} · counting…");
    }
    let percent = progress.percent();
    let filled = (percent * BAR_CELLS / 100) as usize;
    let bar = format!(
        "▕{}{}▏",
        "█".repeat(filled),
        "░".repeat(BAR_CELLS as usize - filled)
    );
    let counts = format!("{} / {}", group(progress.done), group(progress.total));
    [format!("{verb} {bar} {counts}"), format!("{verb} {counts}")]
        .into_iter()
        .find(|form| form.chars().count() <= width)
        .unwrap_or_else(|| format!("{verb} {percent}%"))
}

/// `n` with its thousands set apart by spaces: `3 000`, `1 234 567`.
pub fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn job(paths: Vec<PathBuf>) -> DeleteJob {
        DeleteJob {
            id: 1,
            mode: DeleteMode::Permanent,
            paths,
        }
    }

    #[test]
    fn a_folder_counts_itself_and_everything_inside() {
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("tree");
        fs::create_dir_all(tree.join("sub")).unwrap();
        fs::write(tree.join("a"), b"").unwrap();
        fs::write(tree.join("sub").join("b"), b"").unwrap();
        // tree, a, sub, b
        assert_eq!(count_items(&tree), 4);
        assert_eq!(count_items(&tree.join("a")), 1);
        assert_eq!(count_items(&dir.path().join("missing")), 0);
    }

    #[test]
    fn a_permanent_delete_reports_every_item_and_reaches_the_total() {
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("tree");
        fs::create_dir_all(tree.join("sub")).unwrap();
        for name in ["a", "b", "sub/c"] {
            fs::write(tree.join(name), b"x").unwrap();
        }
        let mut seen = Vec::new();
        let report = run(&job(vec![tree.clone()]), |p| seen.push((p.done, p.total)));

        assert!(!tree.exists());
        assert_eq!(report.deleted, vec![tree]);
        assert_eq!(seen.first(), Some(&(0, 5)));
        assert_eq!(seen.last(), Some(&(5, 5)));
        assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "never goes back");
    }

    #[test]
    fn a_read_only_file_inside_a_folder_is_deleted() {
        // Git marks its object files read-only; a clone must still go.
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("repo");
        fs::create_dir(&tree).unwrap();
        let locked = tree.join("pack");
        fs::write(&locked, b"x").unwrap();
        let mut permissions = fs::metadata(&locked).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&locked, permissions).unwrap();

        let report = run(&job(vec![tree.clone()]), |_| {});

        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(!tree.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_removed_and_its_target_kept() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep"), b"x").unwrap();
        let tree = dir.path().join("tree");
        fs::create_dir(&tree).unwrap();
        std::os::unix::fs::symlink(&target, tree.join("link")).unwrap();

        let report = run(&job(vec![tree.clone()]), |_| {});

        assert!(report.failed.is_empty());
        assert!(!tree.exists());
        assert!(target.join("keep").exists());
    }

    #[test]
    fn a_vanished_entry_is_counted_and_the_rest_still_go() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().join("here.txt");
        fs::write(&here, b"x").unwrap();
        let gone = dir.path().join("gone.txt");

        let report = run(&job(vec![gone.clone(), here.clone()]), |_| {});

        assert_eq!(report.vanished, vec![gone]);
        assert_eq!(report.deleted, vec![here.clone()]);
        assert!(!here.exists());
        assert_eq!(report.summary(), "1 deleted, 1 gone");
    }

    #[test]
    fn one_entry_is_reported_by_name() {
        let report = DeleteReport {
            id: 1,
            mode: DeleteMode::Trash,
            deleted: vec![PathBuf::from("dir").join("notes.txt")],
            vanished: Vec::new(),
            failed: Vec::new(),
        };
        assert_eq!(report.summary(), "moved to the recycle bin: notes.txt");
        assert!(!report.has_failures());
    }

    #[test]
    fn a_failure_is_an_error_with_its_reason() {
        let report = DeleteReport {
            id: 1,
            mode: DeleteMode::Permanent,
            deleted: vec![PathBuf::from("a")],
            vanished: Vec::new(),
            failed: vec![(PathBuf::from("b"), "in use".to_owned())],
        };
        assert_eq!(report.summary(), "1 deleted, 1 failed (in use)");
        assert!(report.has_failures());
    }

    #[test]
    fn the_line_drops_parts_as_it_narrows() {
        let p = DeleteProgress {
            counting: false,
            done: 1200,
            total: 3000,
        };
        let mode = DeleteMode::Permanent;
        assert_eq!(
            describe(mode, &p, 80),
            "deleting ▕████░░░░░░▏ 1 200 / 3 000"
        );
        assert_eq!(describe(mode, &p, 25), "deleting 1 200 / 3 000");
        assert_eq!(describe(mode, &p, 10), "deleting 40%");
        assert_eq!(
            describe(
                DeleteMode::Trash,
                &DeleteProgress {
                    counting: true,
                    ..p
                },
                80
            ),
            "recycling · counting…"
        );
    }

    #[test]
    fn thousands_are_set_apart() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(3000), "3 000");
        assert_eq!(group(1_234_567), "1 234 567");
    }

    #[test]
    fn a_late_count_for_an_earlier_prompt_is_dropped() {
        let mut deletions = Deletions::default();
        deletions.prompt.generation = 2;
        assert!(!deletions.counted(1, 10));
        assert_eq!(deletions.prompt_items(), None);
        assert!(deletions.counted(2, 10));
        assert_eq!(deletions.prompt_items(), Some(10));
    }
}
