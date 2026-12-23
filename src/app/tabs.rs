//! Multi-tab support: `TabState` and tab management.
//!
//! Each tab holds an independent `{cwd, entries, selected, history, sort}`.
//! `TabState` is embedded in `AppState.tabs`; Phase 8 enables creation,
//! switching, and closing of additional tabs alongside the initial one.

use std::path::PathBuf;

use crate::app::history::NavigationHistory;
use crate::app::sort::SortSettings;
use crate::app::state::Entry;

/// The complete navigation state for a single tab.
///
/// Every tab holds its own independent directory listing, selection index,
/// and history stack so switching between tabs restores each tab's exact
/// previous state.
#[derive(Debug)]
pub struct TabState {
    /// The directory this tab is currently displaying.
    pub cwd: PathBuf,
    /// The sorted directory entries for `cwd`.
    pub entries: Vec<Entry>,
    /// Index into `entries` of the currently highlighted item.
    pub selected: usize,
    /// Back/forward navigation history for this tab.
    pub history: NavigationHistory,
    /// How this tab orders its listing.
    ///
    /// Per tab rather than per application, because a tab is a place you are
    /// working: the order that suits a source tree is not the one that suits a
    /// downloads folder, and having to re-pick it on every switch would make
    /// the setting useless.
    pub sort: SortSettings,
    /// This tab's anchor (`:anchor`), the folder `yr` measures from; `None`
    /// for the launch folder. Read only under `anchor_scope = "tab"`.
    pub anchor: Option<PathBuf>,
}

impl TabState {
    /// Creates a `TabState` for `cwd` with an empty entry list and `sort` as
    /// its ordering.
    ///
    /// The caller is responsible for populating `entries` by calling
    /// `AppState::load_dir` or equivalent after construction.
    pub fn new(cwd: PathBuf, sort: SortSettings) -> Self {
        Self {
            cwd,
            entries: Vec::new(),
            selected: 0,
            history: NavigationHistory::new(),
            sort,
            anchor: None,
        }
    }
}

/// Manages the collection of open tabs within `AppState`.
///
/// There is always at least one tab. `active` is the index of the
/// currently focused tab in `tabs`. Invariant: `active < tabs.len()`.
#[derive(Debug)]
pub struct TabManager {
    /// All open tabs; never empty.
    pub tabs: Vec<TabState>,
    /// Index of the active (focused) tab. Always `< tabs.len()`.
    pub active: usize,
}

impl TabManager {
    /// Creates a `TabManager` with a single initial tab rooted at `cwd`,
    /// ordered by `sort`.
    pub fn new(cwd: PathBuf, sort: SortSettings) -> Self {
        Self {
            tabs: vec![TabState::new(cwd, sort)],
            active: 0,
        }
    }

    /// Returns a shared reference to the active tab.
    // clippy: dead_code — API consumed in Phase 9 UI
    #[allow(dead_code)]
    pub fn active_tab(&self) -> &TabState {
        // SAFETY-invariant: `active` is always in bounds. Maintained by all
        // mutating methods below; use `&self.tabs[self.active]` rather than
        // `.get().unwrap()` to make the invariant explicit.
        &self.tabs[self.active]
    }

    /// Returns a mutable reference to the active tab.
    pub fn active_tab_mut(&mut self) -> &mut TabState {
        &mut self.tabs[self.active]
    }

    /// Returns the number of open tabs.
    ///
    /// Read by the status bar for the `[2/3]` indicator.
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// Returns `true` if there are no tabs open.
    // clippy: dead_code — API consumed in Phase 9 UI
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Returns `true` when exactly one tab is open.
    ///
    /// The status bar shows its tab indicator only when this is false — with one
    /// tab there is nothing to disambiguate — and a switch request with one tab
    /// says so rather than doing nothing.
    pub fn is_single(&self) -> bool {
        self.tabs.len() == 1
    }

    /// Opens a new tab rooted at `cwd`, ordered by `sort`, and switches focus
    /// to it.
    ///
    /// The new tab is inserted after the currently active tab. Callers pass the
    /// outgoing tab's `sort` so a new tab inherits the order you were already
    /// using rather than snapping back to the configured default.
    pub fn open_tab(&mut self, cwd: PathBuf, sort: SortSettings) {
        let insert_at = self.active + 1;
        self.tabs.insert(insert_at, TabState::new(cwd, sort));
        self.active = insert_at;
    }

    /// Closes the active tab.
    ///
    /// If this would leave zero tabs, the close is refused (returns `false`).
    /// On success the active index is adjusted so it remains in bounds:
    /// - If there are tabs to the right, the next one becomes active.
    /// - Otherwise the previous tab becomes active.
    ///
    /// Returns `true` if the tab was closed, `false` if it was the last one.
    pub fn close_active_tab(&mut self) -> bool {
        if self.tabs.len() == 1 {
            return false;
        }
        self.tabs.remove(self.active);
        // Clamp to the new last index.
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        true
    }

    /// Closes the tab at `index`, which is not the active one, keeping the
    /// active tab active.
    pub fn close_other(&mut self, index: usize) {
        if index == self.active || index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if index < self.active {
            self.active -= 1;
        }
    }

    /// Switches focus to the tab at `index`.
    ///
    /// Returns `true` if the switch happened (index was valid and different
    /// from the current active tab), `false` otherwise.
    pub fn switch_to(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || index == self.active {
            return false;
        }
        self.active = index;
        true
    }

    /// Switches focus to the next tab, wrapping around from the last to the first.
    ///
    /// Returns `true` when there is more than one tab (i.e. a switch happened).
    pub fn switch_next(&mut self) -> bool {
        if self.tabs.len() <= 1 {
            return false;
        }
        self.active = (self.active + 1) % self.tabs.len();
        true
    }

    /// Switches focus to the previous tab, wrapping around from the first to
    /// the last.
    ///
    /// Returns `true` when there is more than one tab.
    pub fn switch_prev(&mut self) -> bool {
        if self.tabs.len() <= 1 {
            return false;
        }
        self.active = if self.active == 0 {
            self.tabs.len() - 1
        } else {
            self.active - 1
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn new_tab_manager_has_one_tab() {
        let mgr = TabManager::new(p("/start"), SortSettings::default());
        assert_eq!(mgr.len(), 1);
        assert_eq!(mgr.active, 0);
        assert_eq!(mgr.active_tab().cwd, p("/start"));
    }

    #[test]
    fn open_tab_inserts_after_active() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        mgr.open_tab(p("/b"), SortSettings::default());
        assert_eq!(mgr.len(), 2);
        assert_eq!(mgr.active, 1);
        assert_eq!(mgr.active_tab().cwd, p("/b"));
    }

    #[test]
    fn close_tab_not_allowed_when_last() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        let closed = mgr.close_active_tab();
        assert!(!closed);
        assert_eq!(mgr.len(), 1);
    }

    #[test]
    fn close_active_tab_switches_to_remaining() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        mgr.open_tab(p("/b"), SortSettings::default());
        // Active is now 1 (/b). Close it; active should become 0 (/a).
        let closed = mgr.close_active_tab();
        assert!(closed);
        assert_eq!(mgr.len(), 1);
        assert_eq!(mgr.active, 0);
        assert_eq!(mgr.active_tab().cwd, p("/a"));
    }

    #[test]
    fn switch_next_wraps() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        mgr.open_tab(p("/b"), SortSettings::default());
        let _ = mgr.switch_to(0);
        mgr.active = 0;
        assert!(mgr.switch_next());
        assert_eq!(mgr.active, 1);
        assert!(mgr.switch_next()); // wraps back to 0
        assert_eq!(mgr.active, 0);
    }

    #[test]
    fn switch_prev_wraps() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        mgr.open_tab(p("/b"), SortSettings::default());
        mgr.active = 0;
        assert!(mgr.switch_prev()); // wraps to last (1)
        assert_eq!(mgr.active, 1);
    }

    #[test]
    fn switch_next_single_tab_returns_false() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        assert!(!mgr.switch_next());
    }

    #[test]
    fn switch_to_out_of_bounds_returns_false() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        assert!(!mgr.switch_to(99));
    }

    #[test]
    fn switch_to_same_tab_returns_false() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        mgr.open_tab(p("/b"), SortSettings::default());
        mgr.active = 1;
        assert!(!mgr.switch_to(1));
    }

    #[test]
    fn a_new_tab_inherits_the_order_it_was_opened_from() {
        use crate::app::sort::SortBy;
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        let inherited = SortSettings {
            by: SortBy::Size,
            reverse: true,
            dirs_first: false,
        };
        mgr.open_tab(p("/b"), inherited);
        assert_eq!(mgr.active_tab().sort, inherited);
        // ...and the tab it came from keeps its own.
        assert_eq!(mgr.tabs[0].sort, SortSettings::default());
    }

    #[test]
    fn is_single_reflects_tab_count() {
        let mut mgr = TabManager::new(p("/a"), SortSettings::default());
        assert!(mgr.is_single());
        mgr.open_tab(p("/b"), SortSettings::default());
        assert!(!mgr.is_single());
    }
}
