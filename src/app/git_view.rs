//! The git view: `gi` swaps the status bar for what git knows about the
//! selected entry, and keeps it there while moving until `gi` or `Esc`.
//!
//! What it shows, in priority order, settled in `docs/upcoming_features.md`
//! §2.32; as the bar narrows the lowest part goes first:
//!
//! 1. the entry's state, the branch, and whether the repository has changes;
//! 2. the last commit that changed the entry, as a 7-character hash;
//! 3. how long ago, `3d ago`;
//! 4. the author, dropped whole;
//! 5. the first line of the commit message, shortened with `…` first.
//!
//! The last commit comes from [`crate::workers::git_log`] on the blocking pool
//! and is cached per path, so moving never waits on git (invariant 1). The
//! cache is emptied whenever the git worker reports, which it does on every
//! directory change and filesystem event, and when the view is turned on.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use tokio::sync::mpsc::Sender;

use crate::app::state::{AppState, GitFileStatus};
use crate::workers::git_log::{EntryHistory, LastChange};
use crate::workers::WorkerMsg;

/// The git view's switch, and the history it has looked up.
#[derive(Debug, Default)]
pub struct GitView {
    on: bool,
    sender: Option<Sender<WorkerMsg>>,
    known: HashMap<PathBuf, EntryHistory>,
    asked: HashSet<PathBuf>,
}

impl GitView {
    /// Connects the worker channel. Until then, as in tests, nothing is looked
    /// up and the view shows the parts it has without the commit.
    pub fn attach(&mut self, sender: Sender<WorkerMsg>) {
        self.sender = Some(sender);
    }

    /// Whether the view is showing.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Turns the view on or off. Turning it on forgets what was looked up, so
    /// a commit made since shows.
    pub fn toggle(&mut self) {
        self.on = !self.on;
        if self.on {
            self.forget();
        }
    }

    /// Turns the view off.
    pub fn close(&mut self) {
        self.on = false;
    }

    /// Forgets every lookup, answered or not.
    pub fn forget(&mut self) {
        self.known.clear();
        self.asked.clear();
    }

    /// Takes a lookup's answer. Returns whether the view should be redrawn.
    pub fn answered(&mut self, path: PathBuf, history: EntryHistory) -> bool {
        // An answer to a question asked before `forget` is dropped.
        if !self.asked.remove(&path) {
            return false;
        }
        self.known.insert(path, history);
        self.on
    }

    /// What is known about `path`, if it has been looked up.
    pub fn history(&self, path: &std::path::Path) -> Option<&EntryHistory> {
        self.known.get(path)
    }

    /// Looks up the selected entry when the view is on and it has not been
    /// asked for yet. Cheap enough to call before every frame.
    pub fn ensure(state: &mut AppState) {
        if !state.git_view.on {
            return;
        }
        let Some(path) = state.selected_entry().map(|e| e.path.clone()) else {
            return;
        };
        let view = &mut state.git_view;
        if view.known.contains_key(&path) || view.asked.contains(&path) {
            return;
        }
        let Some(tx) = view.sender.clone() else {
            return;
        };
        view.asked.insert(path.clone());
        crate::workers::git_log::spawn_last_change(path, tx);
    }
}

/// The parts of the view, before they are fitted to a width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewParts {
    /// The entry's state, the branch and the repository's: `modified · main · changes`.
    pub head: String,
    /// The commit's short hash, or what stands in for a commit.
    pub hash: Option<String>,
    /// `3d ago`.
    pub age: Option<String>,
    /// The author.
    pub author: Option<String>,
    /// The commit message's first line.
    pub summary: Option<String>,
}

/// The view's parts for the selection in `state`, at `now` seconds since the
/// epoch. `None` when the selection is outside any repository, where the bar
/// says so instead.
///
/// Outside a repository the current folder has no git state, but a selected
/// folder can still be a repository of its own: then its lookup decides, and
/// the head names the branch from it, `repository · main`.
pub fn parts(state: &AppState, now: i64) -> Option<ViewParts> {
    let entry = state.selected_entry();
    let history = entry.and_then(|e| state.git_view.history(&e.path));
    let head = match state.git.as_ref() {
        Some(git) => {
            let entry_state = match entry.and_then(|e| e.git_status.as_ref()) {
                Some(GitFileStatus::Modified) => "modified",
                Some(GitFileStatus::Added) => "added",
                Some(GitFileStatus::Deleted) => "deleted",
                Some(GitFileStatus::Renamed) => "renamed",
                Some(GitFileStatus::Untracked) => "untracked",
                _ => "unchanged",
            };
            let repo_state = if git.is_dirty { "changes" } else { "clean" };
            format!("{entry_state} · {} · {repo_state}", git.branch)
        }
        None => match history {
            // Not answered yet: whether it is a repository is not known.
            None => {
                return Some(ViewParts {
                    head: "…".to_owned(),
                    hash: None,
                    age: None,
                    author: None,
                    summary: None,
                })
            }
            Some(EntryHistory::NotRepository) => return None,
            Some(EntryHistory::Changed(LastChange {
                branch: Some(branch),
                ..
            })) => format!("repository · {branch}"),
            Some(_) => "repository".to_owned(),
        },
    };
    let mut parts = ViewParts {
        head,
        hash: None,
        age: None,
        author: None,
        summary: None,
    };
    match history {
        None => parts.hash = Some("…".to_owned()),
        Some(EntryHistory::Changed(change)) => fill(&mut parts, change, now),
        Some(EntryHistory::NotCommitted) => parts.hash = Some("not committed yet".to_owned()),
        Some(EntryHistory::TooOld) => {
            parts.hash = Some(format!(
                "no change in the last {} commits",
                crate::actions::deletion::group(crate::workers::git_log::MAX_COMMITS as u64)
            ));
        }
        Some(EntryHistory::NotRepository) => return None,
        Some(EntryHistory::Unreadable) => parts.hash = Some("history unreadable".to_owned()),
    }
    Some(parts)
}

fn fill(parts: &mut ViewParts, change: &LastChange, now: i64) {
    parts.hash = Some(change.hash.clone());
    parts.age = Some(ago(now - change.time));
    parts.author = Some(change.author.clone());
    parts.summary = Some(change.summary.clone());
}

/// A time span, as `just now`, `5m ago`, `3h ago`, `2d ago`, `4w ago`,
/// `7mo ago` or `3y ago`.
pub fn ago(seconds: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const WEEK: i64 = 7 * DAY;
    const MONTH: i64 = 30 * DAY;
    const YEAR: i64 = 365 * DAY;
    let s = seconds.max(0);
    match s {
        s if s < MINUTE => "just now".to_owned(),
        s if s < HOUR => format!("{}m ago", s / MINUTE),
        s if s < DAY => format!("{}h ago", s / HOUR),
        s if s < WEEK => format!("{}d ago", s / DAY),
        s if s < MONTH => format!("{}w ago", s / WEEK),
        s if s < YEAR => format!("{}mo ago", s / MONTH),
        s => format!("{}y ago", s / YEAR),
    }
}

/// The parts joined into one line of at most `width` columns. The message
/// is shortened first, then dropped, then the author, the age and the hash;
/// what is left is cut with `…` as a last resort.
pub fn fit(parts: &ViewParts, width: usize) -> String {
    const SEP: &str = " · ";
    const MIN_SUMMARY: usize = 12;
    let join = |items: &[&str]| items.join(SEP);
    let fixed: Vec<&str> = std::iter::once(parts.head.as_str())
        .chain(parts.hash.as_deref())
        .chain(parts.age.as_deref())
        .chain(parts.author.as_deref())
        .collect();

    if let Some(summary) = parts.summary.as_deref() {
        let before = join(&fixed);
        let room = width.saturating_sub(before.chars().count() + SEP.chars().count());
        if summary.chars().count() <= room {
            return format!("{before}{SEP}{summary}");
        }
        if room >= MIN_SUMMARY {
            let cut: String = summary.chars().take(room - 1).collect();
            return format!("{before}{SEP}{cut}…");
        }
    }
    // Drop from the end: author, then age, then hash.
    for keep in (1..=fixed.len()).rev() {
        let line = join(&fixed[..keep]);
        if line.chars().count() <= width {
            return line;
        }
    }
    let cut: String = parts.head.chars().take(width.saturating_sub(1)).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ViewParts {
        ViewParts {
            head: "modified · main · changes".to_owned(),
            hash: Some("a1b2c3d".to_owned()),
            age: Some("3d ago".to_owned()),
            author: Some("Ada Lovelace".to_owned()),
            summary: Some("fix the preview border blinking on image changes".to_owned()),
        }
    }

    #[test]
    fn everything_fits_on_a_wide_bar() {
        assert_eq!(
            fit(&sample(), 200),
            "modified · main · changes · a1b2c3d · 3d ago · Ada Lovelace · \
             fix the preview border blinking on image changes"
        );
    }

    #[test]
    fn the_message_is_shortened_before_it_goes() {
        let line = fit(&sample(), 80);
        assert!(line.ends_with('…'), "{line}");
        assert!(line.contains("Ada Lovelace"), "{line}");
        assert!(line.chars().count() <= 80, "{line}");
    }

    #[test]
    fn then_the_author_the_age_and_the_hash_go() {
        assert_eq!(
            fit(&sample(), 59),
            "modified · main · changes · a1b2c3d · 3d ago · Ada Lovelace"
        );
        assert_eq!(
            fit(&sample(), 45),
            "modified · main · changes · a1b2c3d · 3d ago"
        );
        assert_eq!(fit(&sample(), 36), "modified · main · changes · a1b2c3d");
        assert_eq!(fit(&sample(), 26), "modified · main · changes");
        assert_eq!(fit(&sample(), 10), "modified …");
    }

    #[test]
    fn ages_read_naturally() {
        assert_eq!(ago(5), "just now");
        assert_eq!(ago(5 * 60), "5m ago");
        assert_eq!(ago(3 * 3600), "3h ago");
        assert_eq!(ago(2 * 86_400), "2d ago");
        assert_eq!(ago(15 * 86_400), "2w ago");
        assert_eq!(ago(200 * 86_400), "6mo ago");
        assert_eq!(ago(3 * 365 * 86_400), "3y ago");
        assert_eq!(ago(-10), "just now", "a clock behind the commit");
    }

    /// Outside a repository, a selected folder that is one shows its branch
    /// and last commit, not `not a git repository`.
    #[test]
    fn a_repository_selected_from_outside_one_says_so() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("project")).unwrap();
        let mut state = AppState::new(dir.path().to_owned()).unwrap();
        state.git = None;
        let path = state.selected_entry().unwrap().path.clone();

        let head = |state: &AppState| parts(state, 0).map(|p| p.head);
        assert_eq!(head(&state).as_deref(), Some("…"), "still looking");

        state.git_view.known.insert(
            path.clone(),
            EntryHistory::Changed(LastChange {
                hash: "a1b2c3d".to_owned(),
                time: 0,
                author: "Ada".to_owned(),
                summary: "first".to_owned(),
                branch: Some("main".to_owned()),
            }),
        );
        let shown = parts(&state, 0).unwrap();
        assert_eq!(shown.head, "repository · main");
        assert_eq!(shown.hash.as_deref(), Some("a1b2c3d"));

        state
            .git_view
            .known
            .insert(path.clone(), EntryHistory::NotCommitted);
        assert_eq!(head(&state).as_deref(), Some("repository"));

        state
            .git_view
            .known
            .insert(path, EntryHistory::NotRepository);
        assert_eq!(head(&state), None, "the bar says `not a git repository`");
    }

    #[test]
    fn an_answer_to_a_forgotten_question_is_dropped() {
        let mut view = GitView::default();
        view.toggle();
        let path = PathBuf::from("a");
        assert!(!view.answered(path.clone(), EntryHistory::NotCommitted));
        view.asked.insert(path.clone());
        assert!(view.answered(path.clone(), EntryHistory::NotCommitted));
        assert_eq!(view.history(&path), Some(&EntryHistory::NotCommitted));
    }
}
