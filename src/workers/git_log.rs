//! The last commit that changed one entry, for the git view (`gi`).
//!
//! Answers what `git log -1 -- <path>` answers: git is the source of truth for
//! the view (`docs/decisions.md` D-101). From `HEAD`, a commit that holds the
//! same object at the entry's path as one of its parents did not change it, so
//! the walk moves to that parent; the first commit that differs from every
//! parent is the answer. A change made on a branch is found on that branch,
//! not credited to the merge that brought it in. For a folder that is the last
//! commit that changed anything inside it, since a folder's tree object changes
//! with its contents.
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

    // The object HEAD holds at the path, which every commit followed below holds too.
    let Some(wanted) = object_at(&head)? else {
        // HEAD does not have it: never committed, or deleted since.
        return Ok(EntryHistory::NotCommitted);
    };
    let mut commit = head;
    for _ in 0..MAX_COMMITS {
        match unchanged_parent(repo, &commit, wanted, &object_at)? {
            Some(parent) => commit = parent,
            // It differs from every parent (or the commit has none): this one changed it.
            None => return Ok(EntryHistory::Changed(describe(&commit)?)),
        }
    }
    Ok(EntryHistory::TooOld)
}

/// The first parent of `commit` that holds `wanted` at the path, if any.
///
/// This is `git log`'s history simplification for a path: a commit identical
/// to one of its parents there did not change it, and the history is followed
/// through that parent alone. So a change made on a merged branch is found on
/// that branch, not credited to the merge (`docs/decisions.md` D-502).
fn unchanged_parent<'repo>(
    repo: &'repo gix::Repository,
    commit: &gix::Commit<'repo>,
    wanted: gix::ObjectId,
    object_at: &dyn Fn(&gix::Commit<'_>) -> Result<Option<gix::ObjectId>, BoxError>,
) -> Result<Option<gix::Commit<'repo>>, BoxError> {
    for id in commit.parent_ids() {
        let parent = repo.find_commit(id)?;
        if object_at(&parent)? == Some(wanted) {
            return Ok(Some(parent));
        }
    }
    Ok(None)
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

    /// Runs `git` in `dir` with no user or system configuration, returning
    /// stdout, or `None` when git is not installed.
    fn git(dir: &Path, args: &[&str]) -> Option<String> {
        let out = git_output(dir, args)?;
        assert!(out.status.success(), "git {args:?}: {out:?}");
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    /// [`git`]'s command, whatever its exit status. The identity comes from
    /// here alone: a machine with no global git identity (a CI runner) must
    /// behave like one with it.
    fn git_output(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        std::process::Command::new("git")
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", null)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .output()
            .ok()
    }

    fn write(dir: &Path, name: &str, text: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn hash_of(history: EntryHistory) -> String {
        match history {
            EntryHistory::Changed(change) => change.hash,
            other => panic!("expected a change, got {other:?}"),
        }
    }

    #[test]
    fn the_last_change_is_the_commit_git_log_names_across_merges() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        if git(repo, &["init", "-q"]).is_none() {
            return; // no git on this machine
        }
        write(repo, "dir/a.txt", "1");
        write(repo, "b.txt", "1");
        write(repo, "c.txt", "1");
        git(repo, &["add", "."]);
        git(repo, &["commit", "-q", "-m", "first"]);

        // On a branch: change `dir/a.txt`, and `c.txt` one way.
        git(repo, &["checkout", "-q", "-b", "feature"]);
        write(repo, "dir/a.txt", "2");
        write(repo, "c.txt", "feature");
        git(repo, &["commit", "-q", "-am", "feature change"]);
        let feature = git(repo, &["rev-parse", "--short=7", "HEAD"]).unwrap();

        // On main: change `b.txt`, and `c.txt` another way.
        git(repo, &["checkout", "-q", "main"]);
        write(repo, "b.txt", "2");
        write(repo, "c.txt", "main");
        git(repo, &["commit", "-q", "-am", "main change"]);
        let main = git(repo, &["rev-parse", "--short=7", "HEAD"]).unwrap();

        // Merge; `c.txt` conflicts and is resolved by hand to something new.
        // The conflict makes git exit 1; anything else means no merge started.
        let merging =
            git_output(repo, &["merge", "-q", "--no-ff", "--no-commit", "feature"]).unwrap();
        assert_eq!(merging.status.code(), Some(1), "git merge: {merging:?}");
        assert!(
            repo.join(".git/MERGE_HEAD").exists(),
            "no merge in progress"
        );
        write(repo, "c.txt", "resolved");
        git(repo, &["add", "."]);
        git(repo, &["commit", "-q", "-m", "merge feature"]);
        let merge = git(repo, &["rev-parse", "--short=7", "HEAD"]).unwrap();

        // What Trail answers, path by path, is what `git log` answers.
        for (path, expected) in [
            ("dir/a.txt", &feature),
            ("dir", &feature),
            ("b.txt", &main),
            ("c.txt", &merge),
        ] {
            let git_says = git(
                repo,
                &["log", "-1", "--format=%h", "--abbrev=7", "--", path],
            );
            assert_eq!(git_says.as_ref(), Some(expected), "git log for {path}");
            assert_eq!(&hash_of(last_change(&repo.join(path))), expected, "{path}");
        }
        // The repository's own folder: its last commit.
        assert_eq!(hash_of(last_change(repo)), merge);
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
