//! Plugin requests that name files: marks and renames.
//!
//! The other half of `trail.mark`, `trail.unmark`, `trail.marks_used` and
//! `trail.rename`, called by [`crate::plugin::host`] when it applies a request.
//! Paths arrive as a plugin spelled them and are resolved here against the
//! current directory. See `docs/plugin_api_plan.md` §4.9.

use std::path::{Path, PathBuf};

use crate::actions::fs_ops;
use crate::app::state::AppState;
use crate::plugin::host::resolve;

/// Whether renames have left the listing out of date, and what to select once
/// it is read again.
///
/// Re-reading after every rename would make numbering a few hundred files read
/// the directory a few hundred times, so the host does it once, after the last.
#[derive(Debug, Default)]
pub(crate) struct Relist {
    due: bool,
    /// Where the selected entry went, if it was one of those renamed.
    follow: Option<PathBuf>,
}

fn absolute(state: &AppState, paths: &[String]) -> Vec<PathBuf> {
    paths
        .iter()
        .map(|p| resolve(&state.cwd, Path::new(p)))
        .collect()
}

/// Marks `paths`, reporting those that do not exist: a mark on nothing would
/// only surface later, as an entry that vanished.
pub(crate) fn mark(state: &mut AppState, plugin: &str, paths: &[String]) {
    let (found, missing): (Vec<PathBuf>, Vec<PathBuf>) = absolute(state, paths)
        .into_iter()
        .partition(|p| p.symlink_metadata().is_ok());
    state.marks.extend(found);
    state.dirty = true;
    if let Some(first) = missing.first() {
        let more = match missing.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        state.set_error(format!(
            "plugin {plugin}: mark: {} does not exist{more}",
            crate::pathfmt::display(first)
        ));
    }
}

/// Unmarks `paths`; one that is not marked is ignored.
pub(crate) fn unmark(state: &mut AppState, paths: &[String]) {
    for path in absolute(state, paths) {
        state.marks.remove(&path);
    }
    state.dirty = true;
}

/// Records that the plugin did something with `paths`, so that the exit
/// summary does not call their marks unused.
pub(crate) fn marks_used(state: &mut AppState, paths: &[String]) {
    let paths = absolute(state, paths);
    state.stats.mark_used(paths);
}

/// Renames `path`, never over another entry. Marks on it, and on anything
/// inside it, follow to the new name and count as used.
pub(crate) fn rename(state: &mut AppState, plugin: &str, path: &str, new_name: &str) {
    let source = resolve(&state.cwd, Path::new(path));
    let dest = match fs_ops::rename(&source, new_name) {
        Ok(dest) => dest,
        Err(e) => {
            state.set_error(format!("plugin {plugin}: rename: {e}"));
            return;
        }
    };
    state.stats.renamed += 1;

    let moved: Vec<(PathBuf, PathBuf)> = state
        .marks
        .paths()
        .filter_map(|mark| {
            let inside = mark.strip_prefix(&source).ok()?;
            // Joining an empty path would leave a trailing separator.
            let to = if inside.as_os_str().is_empty() {
                dest.clone()
            } else {
                dest.join(inside)
            };
            Some((mark.clone(), to))
        })
        .collect();
    for (from, to) in moved {
        state.marks.remove(&from);
        state.stats.mark_used([to.clone()]);
        state.marks.extend([to]);
    }

    let selected = state
        .plugins
        .relist
        .follow
        .clone()
        .or_else(|| state.selected_entry().map(|e| e.path.clone()));
    if selected.as_deref() == Some(source.as_path()) {
        state.plugins.relist.follow = Some(dest);
    }
    state.plugins.relist.due = true;
}

/// Reads the listing again if renames made it out of date, keeping the
/// selection on the entry it was on.
pub(crate) fn relist(state: &mut AppState) {
    let Relist { due, follow } = std::mem::take(&mut state.plugins.relist);
    if !due {
        return;
    }
    if let Err(e) = state.refresh() {
        state.set_error(format!("refresh: {e}"));
        return;
    }
    if let Some(path) = follow {
        let index = state.filtered_entries().position(|(_, e)| e.path == path);
        if let Some(index) = index {
            state.selected = index;
        }
    }
}
