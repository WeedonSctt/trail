//! The anchor: the folder relative paths are measured from.
//!
//! `yr` used to copy a path relative to the folder Trail was started in
//! (`AppState::launch_dir`), always. `:anchor` (or `ga`) makes the current
//! folder that base instead, and `:anchor reset` returns to the launch folder.
//! The status bar shows the anchor while it differs from the launch folder.
//!
//! Per tab by default, since a tab is usually one project and each wants its
//! own base; `[navigation] anchor_scope = "shared"` keeps one anchor for every
//! tab. A new tab starts at the launch folder. The anchor never changes where
//! `Ctrl+C` leaves the shell. Settled in `docs/upcoming_features.md` §2.35.

use std::path::{Path, PathBuf};

use crate::app::state::AppState;

/// Explanation attached to a rejected `[navigation] anchor_scope` value.
pub const ANCHOR_SCOPE_REASON: &str = "must be tab or shared";

/// Whether each tab has its own anchor, from `[navigation] anchor_scope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorScope {
    /// One anchor per tab. The default.
    Tab,
    /// One anchor for every tab.
    Shared,
}

impl AnchorScope {
    /// Parses a config value, ignoring case and surrounding spaces.
    pub fn parse(value: &str) -> Option<AnchorScope> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tab" => Some(AnchorScope::Tab),
            "shared" => Some(AnchorScope::Shared),
            _ => None,
        }
    }
}

fn scope(state: &AppState) -> AnchorScope {
    // validate() and `:set` reject anything else, so this is the default.
    AnchorScope::parse(&state.config.navigation.anchor_scope).unwrap_or(AnchorScope::Tab)
}

/// The anchor that has been set, if any, for the active tab or for all.
fn set_anchor(state: &AppState) -> Option<&PathBuf> {
    match scope(state) {
        AnchorScope::Tab => state.tab_manager.active_tab().anchor.as_ref(),
        AnchorScope::Shared => state.shared_anchor.as_ref(),
    }
}

/// The folder relative paths are measured from: the anchor, else the launch
/// folder.
pub fn base(state: &AppState) -> &Path {
    set_anchor(state).map_or(state.launch_dir.as_path(), PathBuf::as_path)
}

/// Makes `dir` the anchor, or with `None` returns to the launch folder.
pub fn set(state: &mut AppState, dir: Option<PathBuf>) {
    // An anchor on the launch folder is no anchor: nothing to show.
    let dir = dir.filter(|d| *d != state.launch_dir);
    match scope(state) {
        AnchorScope::Tab => state.tab_manager.active_tab_mut().anchor = dir,
        AnchorScope::Shared => state.shared_anchor = dir,
    }
    state.dirty = true;
}

/// What the status bar shows while the anchor differs from the launch folder:
/// `anchor: <folder name>`.
pub fn label(state: &AppState) -> Option<String> {
    let dir = set_anchor(state)?;
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| crate::pathfmt::display(dir));
    Some(format!("anchor: {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_parse() {
        assert_eq!(AnchorScope::parse("tab"), Some(AnchorScope::Tab));
        assert_eq!(AnchorScope::parse(" Shared"), Some(AnchorScope::Shared));
        assert_eq!(AnchorScope::parse("global"), None);
    }
}
