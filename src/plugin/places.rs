//! Where a path a plugin gave leads.
//!
//! A plugin may write a path as a user would in `:mv`: absolute, relative to
//! the current directory, or starting with a bookmark's `@name`. See
//! `docs/plugin_api_plan.md` §4.12.

use std::path::{Path, PathBuf};

use crate::app::state::AppState;
use crate::plugin::host::resolve;

/// `path` made absolute, with a leading `@name` expanded.
///
/// # Errors
///
/// Returns a message when `@name` names no bookmark.
pub(crate) fn locate(state: &AppState, path: &str) -> Result<PathBuf, String> {
    let expanded = state
        .expand_bookmark(path)
        .map_err(|name| format!("no bookmark named '{name}'"))?;
    Ok(resolve(&state.cwd, &expanded))
}

/// Whether what `path` means depends on the current directory.
pub(crate) fn is_relative(path: &str) -> bool {
    !path.starts_with('@') && !Path::new(path).is_absolute()
}
