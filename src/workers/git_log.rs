//! The last commit that changed one entry, for the git view (`gi`).
//!
//! Walks the history from `HEAD`, first parent only, and stops at the newest
//! commit whose tree holds a different object at the entry's path than its
//! parent's does. For a folder that is the last commit that changed anything
//! inside it, since a folder's tree object changes with its contents.
//!
//! Runs on the blocking pool (invariant 1): a file untouched for years means a
//! long walk. The walk stops after [`MAX_COMMITS`], and the view says so rather
//! than waiting longer.

use std::path::{Path, PathBuf};

use tokio::sync::mpsc::Sender;

use crate::workers::WorkerMsg;

/// The most commits one lookup walks before giving up.
pub const MAX_COMMITS: usize = 20_000;

/// A commit, as the git view shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastChange {
    /// The commit's hash, shortened to 7 characters.
    pub hash: String,
    /// When it was committed, in seconds since the Unix epoch.
    pub time: i64,
    /// The author's name.
    pub author: String,
    /// The first line of the message.
    pub summary: String,
    /// The branch checked out in the entry's repository, `None` when `HEAD`
    /// is detached. Shown when the current folder is not in that repository,
    /// so the status bar has no branch of its own to show.
    pub branch: Option<String>,
}

/// What the history says about one entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryHistory {
    /// The last commit that changed it.
    Changed(LastChange),
    /// It is in a repository, but no commit has it (new, or ignored).
    NotCommitted,
    /// It is not inside a git repository.
    NotRepository,
    /// No change found within [`MAX_COMMITS`] commits.
    TooOld,
    /// The repository could not be read; the reason is logged.
    Unreadable,
}

/// Looks up `path`'s last change on the blocking pool and sends it back as
/// [`WorkerMsg::GitEntry`]. Without a runtime (tests), nothing is sent.
pub fn spawn_last_change(path: PathBuf, tx: Sender<WorkerMsg>) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    runtime.spawn_blocking(move || {
        let history = last_change(&path);
        let _ = tx.blocking_send(WorkerMsg::GitEntry { path, history });
    });
}

/// The last commit that changed `path`. Blocking: walks the history.
pub fn last_change(path: &Path) -> EntryHistory {
    // Canonical on both sides, so the repository's work tree is a prefix of
    // the entry's path however either was spelled (`\\?\` on Windows, links).
    let Ok(abs) = std::fs::canonicalize(path) else {
        return EntryHistory::Unreadable;
    };
    // `discover` takes a folder: a file is looked up from the one it is in.
    let start = if abs.is_dir() {
        abs.as_path()
    } else {
        abs.parent().unwrap_or(&abs)
    };
    let Ok(repo) = gix::discover(start) else {
        return EntryHistory::NotRepository;
    };
    let Some(workdir) = repo.workdir().and_then(|w| std::fs::canonicalize(w).ok()) else {
        return EntryHistory::NotRepository;
    };
    let Ok(relative) = abs.strip_prefix(&workdir) else {
        return EntryHistory::NotRepository;
    };
    // `.git` itself, or anything inside it, has no history of its own.
    if relative
        .components()
        .next()
        .is_some_and(|c| c.as_os_str() == ".git")
    {
        return EntryHistory::NotRepository;
    }
    match walk(&repo, relative) {
        Ok(history) => history,
        Err(e) => {
            tracing::debug!(?path, "git history lookup failed: {e}");
            EntryHistory::Unreadable
        }
    }
}

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The walk itself, with every gix failure folded into one error.
fn walk(repo: &gix::Repository, relative: &Path) -> Result<EntryHistory, BoxError> {
    let head = match repo.head_commit() {
        Ok(commit) => commit,
        // A repository with no commits yet.
        Err(_) => return Ok(EntryHistory::NotCommitted),
    };
    // The repository's own folder changes with every commit.
    if relative.as_os_str().is_empty() {
        return Ok(EntryHistory::Changed(describe(&head)?));
    }

    let object_at = |commit: &gix::Commit<'_>| -> Result<Option<gix::ObjectId>, BoxError> {
        let tree = commit.tree()?;
        Ok(tree
            .lookup_entry_by_path(relative)?
            .map(|entry| entry.object_id()))
    };

    let mut newer: Option<(gix::Commit<'_>, Option<gix::ObjectId>)> = None;
    let walk = head.ancestors().first_parent_only().all()?;
    for (count, info) in walk.enumerate() {
        if count >= MAX_COMMITS {
            return Ok(EntryHistory::TooOld);
        }
        let commit = info?.object()?;
        let here = object_at(&commit)?;
        match newer {
            // HEAD does not have it: never committed, or deleted since.
            None if here.is_none() => return Ok(EntryHistory::NotCommitted),
            // The newer commit changed it relative to this one.
            Some((changed, theirs)) if theirs != here => {
                return Ok(EntryHistory::Changed(describe(&changed)?));
            }
            _ => {}
        }
        newer = Some((commit, here));
    }
    // Reached the first commit without a change: the first commit added it.
    match newer {
        Some((first, _)) => Ok(EntryHistory::Changed(describe(&first)?)),
        None => Ok(EntryHistory::NotCommitted),
    }
}

/// The parts of `commit` the view shows.
fn describe(commit: &gix::Commit<'_>) -> Result<LastChange, BoxError> {
    let author = commit.author()?;
    let message = commit.message()?;
    let branch = commit
        .repo
        .head_name()
        .ok()
        .flatten()
        .map(|name| name.shorten().to_string());
    Ok(LastChange {
        hash: commit.id().to_hex_with_len(7).to_string(),
        time: commit.time()?.seconds,
        author: author.name.to_string(),
        summary: message.summary().to_string(),
        branch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_outside_any_repository_says_so() {
        let dir = tempfile::tempdir().unwrap();
        // A temp folder can sit inside a repository on a developer's machine;
        // only check the answer when it does not.
        if gix::discover(dir.path()).is_err() {
            assert_eq!(last_change(dir.path()), EntryHistory::NotRepository);
        }
    }

    #[test]
    fn this_repository_has_a_last_change_for_cargo_toml() {
        // The crate's own repository, when the tests run from a checkout.
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        if gix::discover(manifest.parent().unwrap()).is_err() {
            return;
        }
        match last_change(&manifest) {
            EntryHistory::Changed(change) => {
                assert_eq!(change.hash.len(), 7);
                assert!(change.time > 1_700_000_000, "{change:?}");
                assert!(!change.summary.is_empty());
            }
            // A shallow CI clone may stop short of the change.
            EntryHistory::TooOld | EntryHistory::Unreadable => {}
            other => panic!("Cargo.toml has history: {other:?}"),
        }
    }
}
