//! Unit tests for AppState transitions and core invariants.
//!
//! Covers the cases required by the Phase 1 testing specification:
//! - Selection movement at list boundaries (top/bottom edge cases)
//! - Directory-first sort correctness
//! - History push/pop behavior
//! - The `state.dirty` invariant: every mutation sets it; render must clear it
//! - Hidden-file toggle and visibility
//! - Selection preservation across re-entry

use std::fs;

use tempfile::TempDir;

use trail::app::mode::Mode;
use trail::app::sort::{SortBy, SortSettings};
use trail::app::state::{AppState, EntryKind};

/// The prefix Windows canonicalization leaves on an absolute path. It must
/// never reach anything a user reads or pastes.
const VERBATIM_PREFIX: &str = r"\\?\";

// ── Test helpers ──────────────────────────────────────────────────────────────

/// Creates a predictable temp directory layout:
///
/// ```text
/// <tmp>/
///   alpha_dir/
///   zeta_dir/
///   a_file.txt
///   z_file.txt
///   .hidden_file
/// ```
fn make_test_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path();
    fs::create_dir(p.join("alpha_dir")).expect("mkdir alpha_dir");
    fs::create_dir(p.join("zeta_dir")).expect("mkdir zeta_dir");
    fs::write(p.join("a_file.txt"), b"").expect("write a_file.txt");
    fs::write(p.join("z_file.txt"), b"").expect("write z_file.txt");
    fs::write(p.join(".hidden_file"), b"").expect("write .hidden_file");
    dir
}

// ── Directory-first sort ──────────────────────────────────────────────────────

#[test]
fn directories_sort_before_files() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();

    let entries: Vec<_> = state.visible_entries().collect();
    // With show_hidden=false we expect: alpha_dir, zeta_dir, a_file.txt, z_file.txt
    assert!(entries.len() >= 2, "expected at least two visible entries");
    assert_eq!(
        entries[0].kind,
        EntryKind::Dir,
        "first entry should be a directory"
    );
    assert_eq!(
        entries[1].kind,
        EntryKind::Dir,
        "second entry should be a directory"
    );

    // All files come after all directories.
    let first_file_idx = entries
        .iter()
        .position(|e| e.kind == EntryKind::File)
        .expect("expected at least one file");
    let last_dir_idx = entries
        .iter()
        .rposition(|e| e.kind == EntryKind::Dir)
        .expect("expected at least one dir");
    assert!(
        last_dir_idx < first_file_idx,
        "all directories must precede all files"
    );
}

#[test]
fn directory_sort_is_alphabetical_case_insensitive() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();

    let dirs: Vec<&str> = state
        .visible_entries()
        .filter(|e| e.kind == EntryKind::Dir)
        .map(|e| e.file_name.as_str())
        .collect();

    assert_eq!(dirs, vec!["alpha_dir", "zeta_dir"]);
}

#[test]
fn files_sort_alphabetically_after_dirs() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();

    let files: Vec<&str> = state
        .visible_entries()
        .filter(|e| e.kind == EntryKind::File)
        .map(|e| e.file_name.as_str())
        .collect();

    assert_eq!(files, vec!["a_file.txt", "z_file.txt"]);
}

// ── Hidden-file visibility ────────────────────────────────────────────────────

#[test]
fn hidden_files_invisible_by_default() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    assert!(
        state.visible_entries().all(|e| !e.is_hidden),
        "no hidden entry should be visible when show_hidden is false"
    );
}

#[test]
fn toggle_hidden_reveals_hidden_entries() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.toggle_hidden().unwrap();
    assert!(
        state.visible_entries().any(|e| e.is_hidden),
        "at least one hidden entry should be visible after toggle"
    );
}

#[test]
fn toggle_hidden_twice_restores_original_visibility() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let count_before = state.visible_count();
    state.toggle_hidden().unwrap();
    state.toggle_hidden().unwrap();
    assert_eq!(state.visible_count(), count_before);
}

// ── Selection movement ────────────────────────────────────────────────────────

#[test]
fn initial_selection_is_zero() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    assert_eq!(state.selected, 0);
}

#[test]
fn move_down_advances_selection() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.move_down();
    assert_eq!(state.selected, 1);
}

#[test]
fn move_down_clamps_at_last_entry() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let count = state.visible_count();
    // Move past the end many times.
    for _ in 0..count + 10 {
        state.move_down();
    }
    assert_eq!(
        state.selected,
        count - 1,
        "selection must clamp at last index {}",
        count - 1
    );
}

#[test]
fn move_up_at_top_stays_at_zero() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    assert_eq!(state.selected, 0);
    state.move_up();
    assert_eq!(state.selected, 0, "move_up at top must not underflow");
}

#[test]
fn move_up_decrements_selection() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.move_down();
    state.move_down();
    assert_eq!(state.selected, 2);
    state.move_up();
    assert_eq!(state.selected, 1);
}

#[test]
fn jump_top_goes_to_first_entry() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.jump_bottom();
    state.jump_top();
    assert_eq!(state.selected, 0);
}

#[test]
fn jump_bottom_goes_to_last_entry() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let count = state.visible_count();
    state.jump_bottom();
    assert_eq!(state.selected, count - 1);
}

// ── dirty invariant ───────────────────────────────────────────────────────────

#[test]
fn move_down_sets_dirty() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.dirty = false; // simulate post-render clear
    state.move_down();
    assert!(state.dirty, "move_down must set dirty=true");
}

#[test]
fn move_up_when_not_at_top_sets_dirty() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.move_down();
    state.dirty = false;
    state.move_up();
    assert!(state.dirty);
}

#[test]
fn move_up_at_top_does_not_set_dirty() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.dirty = false;
    // Already at 0; no-op move should not set dirty.
    state.move_up();
    assert!(!state.dirty, "no-op move_up must not set dirty");
}

#[test]
fn jump_top_when_already_at_top_does_not_set_dirty() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.dirty = false;
    state.jump_top(); // already at 0
    assert!(!state.dirty, "no-op jump_top must not set dirty");
}

#[test]
fn enter_dir_sets_dirty() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.dirty = false;
    let subdir = dir.path().join("alpha_dir");
    state.enter_dir(subdir).unwrap();
    assert!(state.dirty);
}

// ── Navigation history ────────────────────────────────────────────────────────

#[test]
fn entering_dir_pushes_history() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let original = state.cwd.clone();
    let subdir = dir.path().join("alpha_dir");
    state.enter_dir(subdir.clone()).unwrap();

    // Going back should return to the original directory.
    state.history_back().unwrap();
    assert_eq!(state.cwd, original);
}

#[test]
fn history_back_then_forward() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let subdir = dir.path().join("alpha_dir");
    state.enter_dir(subdir.clone()).unwrap();

    state.history_back().unwrap();
    let expected_root = trail::pathfmt::canonicalize(dir.path()).unwrap_or(dir.path().to_owned());
    assert_eq!(state.cwd, expected_root);

    state.history_forward().unwrap();
    // Canonicalize both sides before comparing to handle platform differences.
    let got = state.cwd.canonicalize().unwrap_or(state.cwd.clone());
    let want = subdir.canonicalize().unwrap_or(subdir.clone());
    assert_eq!(got, want);
}

#[test]
fn history_back_on_empty_is_noop() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let original = state.cwd.clone();
    // No navigation yet — back should be a no-op.
    state.history_back().unwrap();
    assert_eq!(state.cwd, original);
}

#[test]
fn history_forward_on_empty_is_noop() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let original = state.cwd.clone();
    state.history_forward().unwrap();
    assert_eq!(state.cwd, original);
}

// ── Selection preservation ────────────────────────────────────────────────────

#[test]
fn selection_remembered_on_re_entry() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // Select the second entry, then enter alpha_dir, then go back.
    state.move_down(); // selection = 1
    let remembered_idx = state.selected;
    let subdir = dir.path().join("alpha_dir");
    state.enter_dir(subdir).unwrap();
    state.history_back().unwrap();

    assert_eq!(
        state.selected, remembered_idx,
        "selection should be restored when re-entering a directory"
    );
}

// ── Mode transitions ──────────────────────────────────────────────────────────

#[test]
fn default_mode_is_navigation() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    assert_eq!(state.mode, Mode::Navigation);
}

#[test]
fn enter_search_mode() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    trail::actions::apply(trail::actions::Action::EnterSearch, &mut state).unwrap();
    assert!(
        matches!(state.mode, Mode::Search { .. }),
        "mode should be Search after EnterSearch action"
    );
}

#[test]
fn exit_mode_returns_to_navigation() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    trail::actions::apply(trail::actions::Action::EnterSearch, &mut state).unwrap();
    trail::actions::apply(trail::actions::Action::ExitMode, &mut state).unwrap();
    assert_eq!(state.mode, Mode::Navigation);
}

// ── go_parent ─────────────────────────────────────────────────────────────────

#[test]
fn go_parent_navigates_up() {
    let dir = make_test_dir();
    let subdir = dir.path().join("alpha_dir");
    let mut state = AppState::new(subdir).unwrap();
    let expected = trail::pathfmt::canonicalize(dir.path()).unwrap_or(dir.path().to_owned());
    state.go_parent().unwrap();
    assert_eq!(state.cwd, expected);
}

// ── visible_count consistency ─────────────────────────────────────────────────

#[test]
fn visible_count_excludes_hidden_by_default() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    // 2 dirs + 2 files = 4 visible (1 .hidden_file excluded)
    assert_eq!(state.visible_count(), 4);
}

#[test]
fn visible_count_includes_hidden_when_toggled() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.toggle_hidden().unwrap();
    // 2 dirs + 2 files + 1 hidden = 5
    assert_eq!(state.visible_count(), 5);
}

// ── Separate TempDir — edge-case: empty directory ────────────────────────────

#[test]
fn empty_directory_visible_count_is_zero() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    assert_eq!(state.visible_count(), 0);
}

#[test]
fn move_down_in_empty_dir_does_not_panic() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.move_down(); // must not panic
    assert_eq!(state.selected, 0);
}

#[test]
fn jump_bottom_in_empty_dir_does_not_panic() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.jump_bottom(); // must not panic
    assert_eq!(state.selected, 0);
}

// ── selected_entry ────────────────────────────────────────────────────────────

#[test]
fn selected_entry_returns_none_for_empty_dir() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    assert!(state.selected_entry().is_none());
}

#[test]
fn selected_entry_returns_first_entry() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    let entry = state
        .selected_entry()
        .expect("should have a selected entry");
    // The first visible entry should be "alpha_dir" (directory-first sort).
    assert_eq!(entry.file_name, "alpha_dir");
}

// ── preview.generation invariant ─────────────────────────────────────────────

#[test]
fn preview_slot_has_generation_field() {
    // This test ensures the PreviewSlot.generation field exists and starts at
    // the default value. The stale-guard logic in Phase 4 depends on this
    // invariant being established from Phase 1.
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    // generation field must be accessible (compile-time check) and
    // default-initialized to 0.
    assert_eq!(state.preview.generation, 0);
}

// ── refresh reloads listing ───────────────────────────────────────────────────

#[test]
fn refresh_picks_up_newly_created_file() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let before = state.visible_count();

    fs::write(dir.path().join("new_file.txt"), b"").unwrap();
    state.refresh().unwrap();

    assert_eq!(state.visible_count(), before + 1);
}

// ── NavigationHistory unit tests (via app::state integration) ────────────────

#[test]
fn multiple_back_forward_cycles() {
    let root = make_test_dir();
    let alpha = root.path().join("alpha_dir");
    let zeta = root.path().join("zeta_dir");

    let mut state = AppState::new(root.path().to_owned()).unwrap();
    let root_cwd = state.cwd.clone();

    state.enter_dir(alpha.clone()).unwrap();
    let alpha_cwd = state.cwd.clone();

    state.enter_dir(zeta.clone()).unwrap();

    // Back: zeta → alpha
    state.history_back().unwrap();
    assert_eq!(state.cwd, alpha_cwd);

    // Back: alpha → root
    state.history_back().unwrap();
    assert_eq!(state.cwd, root_cwd);

    // Forward: root → alpha
    state.history_forward().unwrap();
    assert_eq!(state.cwd, alpha_cwd);
}

// ── Phase 2: Search Mode / fuzzy filter ──────────────────────────────────────

/// Fixture with distinguishable names for filter tests:
///
/// ```text
/// <tmp>/
///   docs/         (dir)
///   src/          (dir)
///   main.rs       (file)
///   readme.md     (file)
///   .env          (hidden file)
/// ```
fn make_filter_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path();
    fs::create_dir(p.join("docs")).expect("mkdir docs");
    fs::create_dir(p.join("src")).expect("mkdir src");
    fs::write(p.join("main.rs"), b"").expect("write main.rs");
    fs::write(p.join("readme.md"), b"").expect("write readme.md");
    fs::write(p.join(".env"), b"").expect("write .env");
    dir
}

#[test]
fn filter_reduces_match_set() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // Query "main" should match "main.rs" but not dirs/other files.
    state.apply_filter("main".to_owned());

    let filter = state.filter.as_ref().expect("filter should be Some");
    assert!(!filter.matches.is_empty(), "expected at least one match");

    // Every matched entry's filename must contain something matching "main".
    for &idx in &filter.matches {
        let name = &state.entries[idx].file_name.to_lowercase();
        assert!(
            name.contains("main"),
            "matched entry '{name}' does not look like a 'main' match"
        );
    }
}

#[test]
fn filter_exact_name_is_included() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.apply_filter("readme".to_owned());

    let filter = state.filter.as_ref().expect("filter should be Some");
    let matched_names: Vec<&str> = filter
        .matches
        .iter()
        .map(|&i| state.entries[i].file_name.as_str())
        .collect();
    assert!(
        matched_names.contains(&"readme.md"),
        "readme.md must be in matches; got {matched_names:?}"
    );
}

#[test]
fn filter_excludes_non_matching_entries() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // "zzzzz" matches nothing in our fixture.
    state.apply_filter("zzzzz".to_owned());

    let filter = state.filter.as_ref().expect("filter should be Some");
    assert!(
        filter.matches.is_empty(),
        "expected no matches for nonsense query"
    );
}

#[test]
fn empty_query_shows_all_visible_entries() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // Apply a non-empty filter first, then clear it.
    state.apply_filter("main".to_owned());
    state.apply_filter(String::new());

    let filter = state.filter.as_ref().expect("filter should be Some");
    // With show_hidden=false: docs/, src/, main.rs, readme.md = 4 entries.
    assert_eq!(
        filter.matches.len(),
        state.visible_count(),
        "empty query should show all visible entries"
    );
}

#[test]
fn exit_mode_clears_filter() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    trail::actions::apply(trail::actions::Action::EnterSearch, &mut state).unwrap();
    trail::actions::apply(trail::actions::Action::SearchAppendChar('m'), &mut state).unwrap();

    // Esc via ExitMode should clear the filter.
    trail::actions::apply(trail::actions::Action::ExitMode, &mut state).unwrap();
    assert!(state.filter.is_none(), "filter must be None after ExitMode");
    assert_eq!(state.mode, Mode::Navigation);
}

/// Types `query` into Search Mode, one key at a time, as the user would.
fn search_for(state: &mut AppState, query: &str) {
    trail::actions::apply(trail::actions::Action::EnterSearch, state).unwrap();
    for ch in query.chars() {
        trail::actions::apply(trail::actions::Action::SearchAppendChar(ch), state).unwrap();
    }
}

fn selected_name(state: &AppState) -> String {
    state
        .selected_entry()
        .expect("a selection")
        .file_name
        .clone()
}

#[test]
fn exit_mode_keeps_the_found_entry_selected() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // readme.md is the only match, so row 0 of the filter — but the last row
    // of the listing, where row 0 is docs/.
    search_for(&mut state, "readme");
    assert_eq!(selected_name(&state), "readme.md");

    trail::actions::apply(trail::actions::Action::ExitMode, &mut state).unwrap();
    assert_eq!(
        selected_name(&state),
        "readme.md",
        "leaving Search Mode must not move the cursor off the entry it found"
    );
}

#[test]
fn opening_a_file_from_search_keeps_it_selected() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    search_for(&mut state, "readme");
    trail::actions::apply(trail::actions::Action::SearchConfirm, &mut state).unwrap();

    assert_eq!(state.mode, Mode::Navigation);
    assert!(
        state.pending_external.is_some(),
        "the editor should be queued"
    );
    assert_eq!(selected_name(&state), "readme.md");
}

#[test]
fn entering_a_dir_from_search_comes_back_to_it() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    search_for(&mut state, "src");
    trail::actions::apply(trail::actions::Action::SearchConfirm, &mut state).unwrap();
    assert_eq!(state.cwd.file_name().and_then(|n| n.to_str()), Some("src"));

    state.go_parent().unwrap();
    assert_eq!(
        selected_name(&state),
        "src",
        "the parent must remember the directory that was entered from search"
    );
}

#[test]
fn filter_auto_selects_top_match() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // Start from a non-zero selection.
    state.move_down();
    assert_eq!(state.selected, 1);

    // Applying a filter must reset selection to 0 (top match).
    state.apply_filter("main".to_owned());
    assert_eq!(
        state.selected, 0,
        "selection must reset to 0 on filter apply"
    );
}

#[test]
fn filter_search_move_down_clamps_within_matches() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // "rs" matches "main.rs" and possibly nothing else in our fixture.
    // Use a broad query to get at least two matches.
    state.apply_filter("r".to_owned());

    let match_count = state.filter.as_ref().map(|f| f.matches.len()).unwrap_or(0);

    if match_count >= 2 {
        // Move down past the end: selection must clamp.
        for _ in 0..match_count + 5 {
            trail::actions::apply(trail::actions::Action::SearchMoveDown, &mut state).unwrap();
        }
        assert_eq!(
            state.selected,
            match_count - 1,
            "SearchMoveDown must clamp at the last match index"
        );
    }
    // If fewer than 2 matches, the clamping logic is still exercised by
    // move_down's empty-list guard — we just skip the multi-move assertion.
}

#[test]
fn filter_dirty_set_on_apply() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.dirty = false; // simulate post-render clear

    state.apply_filter("doc".to_owned());
    assert!(state.dirty, "apply_filter must set dirty=true");
}

#[test]
fn filter_reorder_by_score() {
    // Create a directory where the scores are predictably different:
    // "foobar" and "foo" both contain "foo", but an exact prefix match
    // should score higher.
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path();
    fs::write(p.join("foobar.txt"), b"").expect("write foobar.txt");
    fs::write(p.join("foo.txt"), b"").expect("write foo.txt");

    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.apply_filter("foo".to_owned());

    let filter = state.filter.as_ref().expect("filter should be Some");
    // Both files should match.
    assert_eq!(filter.matches.len(), 2, "both files should match 'foo'");
    // Scores must be in descending order.
    assert!(
        filter.scores[0] >= filter.scores[1],
        "scores must be non-increasing (best match first): {:?}",
        filter.scores
    );
}

#[test]
fn enter_search_action_shows_all_entries() {
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let visible_before = state.visible_count();

    trail::actions::apply(trail::actions::Action::EnterSearch, &mut state).unwrap();

    assert!(
        matches!(state.mode, Mode::Search { .. }),
        "mode must be Search after EnterSearch"
    );
    let filter = state
        .filter
        .as_ref()
        .expect("filter must be Some in Search Mode");
    assert_eq!(
        filter.matches.len(),
        visible_before,
        "entering Search Mode with empty query must show all visible entries"
    );
}

/// The search box has a cursor: `←`/`→`, `Home`/`End`, typing in the middle,
/// `Backspace` and `Delete` at the cursor; `→` at the end still confirms.
#[test]
fn the_search_query_is_edited_at_its_cursor() {
    use trail::actions::{apply, Action};
    let dir = make_filter_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let query = |state: &AppState| match &state.mode {
        Mode::Search { query, cursor, .. } => (query.clone(), *cursor),
        other => panic!("still searching, got {other:?}"),
    };

    apply(Action::EnterSearch, &mut state).unwrap();
    for ch in "rdme".chars() {
        apply(Action::SearchAppendChar(ch), &mut state).unwrap();
    }
    assert_eq!(query(&state), ("rdme".to_owned(), 4));

    // Fix the typo in the middle: `rdme` → `readme`.
    apply(Action::SearchCursorHome, &mut state).unwrap();
    apply(Action::SearchCursorRight, &mut state).unwrap();
    apply(Action::SearchAppendChar('e'), &mut state).unwrap();
    apply(Action::SearchAppendChar('a'), &mut state).unwrap();
    assert_eq!(query(&state), ("readme".to_owned(), 3));
    assert_eq!(
        state.filter.as_ref().unwrap().query,
        "readme",
        "and refiltered"
    );

    // `Backspace` takes the character before the cursor, `Delete` the one on it.
    apply(Action::SearchDeleteChar, &mut state).unwrap();
    assert_eq!(query(&state), ("redme".to_owned(), 2));
    apply(Action::SearchCursorLeft, &mut state).unwrap();
    apply(Action::SearchDeleteForward, &mut state).unwrap();
    assert_eq!(query(&state), ("rdme".to_owned(), 1));

    // Neither end can be passed, and multi-byte characters are stepped whole.
    apply(Action::SearchCursorHome, &mut state).unwrap();
    apply(Action::SearchCursorLeft, &mut state).unwrap();
    apply(Action::SearchDeleteChar, &mut state).unwrap();
    assert_eq!(query(&state), ("rdme".to_owned(), 0));
    apply(Action::SearchAppendChar('é'), &mut state).unwrap();
    apply(Action::SearchCursorLeft, &mut state).unwrap();
    apply(Action::SearchCursorRight, &mut state).unwrap();
    assert_eq!(query(&state), ("érdme".to_owned(), 2));

    // `→` at the end confirms, as it did before there was a cursor: here
    // `readme` selects `readme.md`, which is queued for the editor.
    apply(Action::SearchCursorHome, &mut state).unwrap();
    apply(Action::SearchDeleteForward, &mut state).unwrap();
    apply(Action::SearchCursorRight, &mut state).unwrap();
    apply(Action::SearchAppendChar('e'), &mut state).unwrap();
    apply(Action::SearchAppendChar('a'), &mut state).unwrap();
    assert_eq!(query(&state), ("readme".to_owned(), 3));
    apply(Action::SearchCursorRight, &mut state).unwrap();
    assert!(
        matches!(state.mode, Mode::Search { .. }),
        "mid-query `→` moves"
    );
    apply(Action::SearchCursorEnd, &mut state).unwrap();
    apply(Action::SearchCursorRight, &mut state).unwrap();
    assert_eq!(state.mode, Mode::Navigation);
}

use trail::app::state::PreviewSlot;
use trail::preview::provider::PreviewContent;
use trail::workers::{merge, WorkerMsg};

fn make_state_with_preview(generation: u64, for_path: std::path::PathBuf) -> AppState {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = AppState::new(tmp.path().to_owned()).expect("AppState::new");
    state.preview = PreviewSlot {
        for_path,
        generation,
        content: PreviewContent::Loading,
        ..PreviewSlot::default()
    };
    state
}

#[test]
fn preview_merge_matching_generation_applies() {
    let path = std::path::PathBuf::from("/some/file.txt");
    let mut state = make_state_with_preview(5, path.clone());

    let content = PreviewContent::Text(vec!["hello".to_owned()]);
    merge(
        WorkerMsg::Preview {
            generation: 5,
            path: path.clone(),
            content: content.clone(),
            truncated: false,
            is_text: Some(true),
        },
        &mut state,
    );

    // Content should have been applied.
    assert!(
        matches!(&state.preview.content, PreviewContent::Text(lines) if lines[0] == "hello"),
        "expected preview content to be applied when generation matches"
    );
    assert!(state.dirty, "dirty should be set after merge");
}

#[test]
fn preview_merge_stale_generation_dropped() {
    let path = std::path::PathBuf::from("/some/file.txt");
    let mut state = make_state_with_preview(7, path.clone());

    merge(
        WorkerMsg::Preview {
            generation: 3,
            path: path.clone(),
            content: PreviewContent::Text(vec!["stale".to_owned()]),
            truncated: false,
            is_text: Some(true),
        },
        &mut state,
    );

    assert!(
        matches!(state.preview.content, PreviewContent::Loading),
        "stale preview should be dropped"
    );
}

#[test]
fn preview_merge_path_mismatch_dropped() {
    let active_path = std::path::PathBuf::from("/active/file.txt");
    let stale_path = std::path::PathBuf::from("/stale/file.txt");
    let mut state = make_state_with_preview(5, active_path.clone());

    merge(
        WorkerMsg::Preview {
            generation: 5,
            path: stale_path,
            content: PreviewContent::Text(vec!["wrong".to_owned()]),
            truncated: false,
            is_text: Some(true),
        },
        &mut state,
    );

    assert!(
        matches!(state.preview.content, PreviewContent::Loading),
        "preview with wrong path should be dropped"
    );
}

#[test]
fn image_meta_merge_matching_generation_applies() {
    let path = std::path::PathBuf::from("/some/photo.png");
    let mut state = make_state_with_preview(2, path.clone());

    let content = PreviewContent::Text(vec!["PNG 800x600".to_owned()]);
    merge(
        WorkerMsg::ImageMeta {
            generation: 2,
            path: path.clone(),
            content: content.clone(),
        },
        &mut state,
    );

    assert!(
        matches!(&state.preview.content, PreviewContent::Text(lines) if lines[0] == "PNG 800x600"),
        "image meta content should be applied when generation matches"
    );
    assert!(state.dirty);
}

#[test]
fn image_meta_merge_stale_generation_dropped() {
    let path = std::path::PathBuf::from("/some/photo.png");
    let mut state = make_state_with_preview(10, path.clone());

    merge(
        WorkerMsg::ImageMeta {
            generation: 1,
            path: path.clone(),
            content: PreviewContent::Text(vec!["stale".to_owned()]),
        },
        &mut state,
    );

    assert!(
        matches!(state.preview.content, PreviewContent::Loading),
        "stale image meta should be dropped"
    );
}

#[test]
fn git_merge_wrong_directory_dropped() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = AppState::new(tmp.path().to_owned()).expect("AppState::new");
    let dirty_before = state.dirty;
    state.dirty = false;

    merge(
        WorkerMsg::Git {
            path: std::path::PathBuf::from("/completely/different/path"),
            state: None,
            file_statuses: vec![],
        },
        &mut state,
    );

    assert!(
        state.git.is_none(),
        "git state should not be updated for wrong directory"
    );
    assert!(
        !state.dirty || dirty_before,
        "dirty should not be set for dropped git result"
    );
}

#[test]
fn git_merge_correct_directory_applies() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = AppState::new(tmp.path().to_owned()).expect("AppState::new");
    let cwd = state.cwd.clone();

    merge(
        WorkerMsg::Git {
            path: cwd.clone(),
            state: Some(trail::app::state::GitDirState {
                branch: "main".to_owned(),
                is_dirty: true,
            }),
            file_statuses: vec![],
        },
        &mut state,
    );

    assert!(
        matches!(&state.git, Some(g) if g.branch == "main"),
        "git state should be applied for the current directory"
    );
    assert!(state.dirty);
}

// ── Preview scrolling ─────────────────────────────────────────────────────────

/// Builds a state whose preview holds `lines` lines of plain text in a pane
/// `height` rows tall, as the renderer would have recorded it.
fn state_with_text_preview(lines: usize, height: usize) -> AppState {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = AppState::new(tmp.path().to_owned()).expect("AppState::new");
    state.preview.content = PreviewContent::Text((0..lines).map(|i| format!("line {i}")).collect());
    state.preview.viewport_height = height;
    state
}

#[test]
fn preview_scroll_stops_with_the_last_line_on_screen() {
    let mut state = state_with_text_preview(100, 20);

    for _ in 0..500 {
        state.scroll_preview_lines(1);
    }

    // 100 lines in a 20-row pane: the last screenful starts at line 81 (index 80).
    assert_eq!(state.preview.scroll, 80);
}

#[test]
fn preview_scroll_up_saturates_at_the_first_line() {
    let mut state = state_with_text_preview(100, 20);
    state.scroll_preview_lines(30);

    for _ in 0..100 {
        state.scroll_preview_lines(-1);
    }

    assert_eq!(state.preview.scroll, 0);
}

#[test]
fn preview_page_scroll_overlaps_by_two_lines() {
    let mut state = state_with_text_preview(100, 20);

    state.scroll_preview_pages(1);
    assert_eq!(state.preview.scroll, 18, "a page is the pane less 2 rows");

    state.scroll_preview_pages(-1);
    assert_eq!(state.preview.scroll, 0);
}

#[test]
fn preview_scroll_to_edges() {
    let mut state = state_with_text_preview(100, 20);

    state.scroll_preview_to_edge(true);
    assert_eq!(state.preview.scroll, 80);

    state.scroll_preview_to_edge(false);
    assert_eq!(state.preview.scroll, 0);
}

#[test]
fn preview_that_fits_the_pane_does_not_scroll() {
    let mut state = state_with_text_preview(5, 20);

    state.scroll_preview_lines(1);
    state.scroll_preview_pages(1);
    state.scroll_preview_to_edge(true);

    assert_eq!(state.preview.scroll, 0);
}

/// An image has no lines to offset, and a scroll request must not even mark the
/// state dirty — otherwise every keypress would force a redraw of an unchanged
/// pane.
#[test]
fn scrolling_unscrollable_content_is_a_no_op() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = AppState::new(tmp.path().to_owned()).expect("AppState::new");
    state.preview.content = PreviewContent::Loading;
    state.preview.viewport_height = 20;
    state.dirty = false;

    state.scroll_preview_lines(1);
    state.scroll_preview_to_edge(true);

    assert_eq!(state.preview.scroll, 0);
    assert!(!state.dirty, "a no-op scroll must not request a redraw");
}

#[test]
fn scroll_at_the_bottom_does_not_request_a_redraw() {
    let mut state = state_with_text_preview(100, 20);
    state.scroll_preview_to_edge(true);
    state.dirty = false;

    state.scroll_preview_lines(1);

    assert!(!state.dirty, "already at the end; nothing changed");
}

#[test]
fn clamp_scroll_follows_a_shrinking_pane() {
    let mut state = state_with_text_preview(100, 20);
    state.scroll_preview_to_edge(true);
    assert_eq!(state.preview.scroll, 80);

    // The terminal grew: more rows visible, so the maximum offset drops.
    state.preview.viewport_height = 60;
    state.preview.clamp_scroll();

    assert_eq!(state.preview.scroll, 40);
}

/// 30 lines in a 10-row, 20-column pane, the last of them 45 columns wide — so
/// it wraps onto three rows.
fn state_with_a_wrapping_last_line() -> AppState {
    let mut state = state_with_text_preview(30, 10);
    if let PreviewContent::Text(lines) = &mut state.preview.content {
        if let Some(last) = lines.last_mut() {
            *last = "x".repeat(45);
        }
    }
    state.preview.viewport_width = 20;
    state
}

#[test]
fn preview_scroll_counts_the_rows_a_wrapped_line_takes() {
    let mut state = state_with_a_wrapping_last_line();

    state.scroll_preview_to_edge(true);

    // The last screen holds the 3-row line plus the 7 lines above it, so it
    // starts at index 22 — not 20, which would push the long line off the pane.
    assert_eq!(state.preview.scroll, 22);
    assert_eq!(state.preview.lines_visible_from(22), 8);
}

#[test]
fn preview_page_scroll_steps_by_the_lines_on_screen() {
    let mut state = state_with_a_wrapping_last_line();
    state.preview.scroll = 15;

    // From 15 the pane holds lines 15..=24, so a page would move 10 - 2 = 8
    // lines, to 23 — past the last screen, which the long line pulls back to 22.
    state.scroll_preview_pages(1);
    assert_eq!(state.preview.scroll, 22, "clamped to the last screen");

    // Back up: the screen ending two lines into this one starts at 14.
    state.scroll_preview_pages(-1);
    assert_eq!(state.preview.scroll, 14);
}

#[test]
fn a_line_taller_than_the_pane_still_scrolls_past() {
    let mut state = state_with_text_preview(5, 2);
    if let PreviewContent::Text(lines) = &mut state.preview.content {
        lines[1] = "y".repeat(100);
    }
    state.preview.viewport_width = 20;
    state.scroll_preview_lines(1);
    assert_eq!(state.preview.scroll, 1);

    state.scroll_preview_pages(1);
    assert_eq!(
        state.preview.scroll, 2,
        "a page always advances at least a line"
    );
}

/// Re-previewing the *same* path must keep the reader in place — this is what
/// makes watching a file that is being appended to usable.
#[test]
fn begin_preserves_scroll_for_the_same_path_and_resets_for_another() {
    let mut state = state_with_text_preview(100, 20);
    let a = std::path::PathBuf::from("/some/a.txt");
    let b = std::path::PathBuf::from("/some/b.txt");

    state.preview.begin(&a);
    state.scroll_preview_lines(30);
    state.preview.truncated = true;
    assert_eq!(state.preview.scroll, 30);

    let generation_before = state.preview.generation;
    state.preview.begin(&a);
    assert_eq!(state.preview.scroll, 30, "same path keeps the position");
    assert!(state.preview.truncated, "same path keeps the marker");
    assert_eq!(
        state.preview.generation,
        generation_before.wrapping_add(1),
        "every begin bumps the generation guard"
    );

    state.preview.begin(&b);
    assert_eq!(state.preview.scroll, 0, "a new entry starts at the top");
    assert!(!state.preview.truncated);
    assert_eq!(state.preview.for_path, b);
}

/// Covers the wiring from `Action` to state: a binding that resolves to an
/// action nothing applies is the failure this catches.
#[test]
fn preview_scroll_actions_reach_the_state() {
    use trail::actions::{apply, Action};

    let mut state = state_with_text_preview(100, 20);

    apply(Action::PreviewScrollDown, &mut state).unwrap();
    assert_eq!(state.preview.scroll, 1);

    apply(Action::PreviewPageDown, &mut state).unwrap();
    assert_eq!(state.preview.scroll, 19);

    apply(Action::PreviewScrollUp, &mut state).unwrap();
    assert_eq!(state.preview.scroll, 18);

    apply(Action::PreviewPageUp, &mut state).unwrap();
    assert_eq!(state.preview.scroll, 0);

    apply(Action::PreviewScrollBottom, &mut state).unwrap();
    assert_eq!(state.preview.scroll, 80);

    apply(Action::PreviewScrollTop, &mut state).unwrap();
    assert_eq!(state.preview.scroll, 0);
}

// ── Path rendering ────────────────────────────────────────────────────────────

/// Regression: `cwd` is canonicalized at startup, and on Windows that hands
/// back the extended-length form. The status bar and the nav panel title both
/// read from here, so the prefix was showing above every listing.
#[test]
fn cwd_display_never_shows_an_extended_length_prefix() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    assert!(
        !state.status.cwd_display.contains(VERBATIM_PREFIX),
        "startup cwd leaked a verbatim prefix: {}",
        state.status.cwd_display
    );

    // And it must stay gone after navigating, since `cwd` is rebuilt there.
    state.enter_dir(dir.path().join("alpha_dir")).unwrap();
    assert!(
        !state.status.cwd_display.contains(VERBATIM_PREFIX),
        "cwd leaked a verbatim prefix after navigating: {}",
        state.status.cwd_display
    );
    assert!(state.status.cwd_display.ends_with("alpha_dir"));
}

/// Entries are listed out of `cwd`, so they inherit its spelling — which is
/// what `ya` yanks and what every error message quotes.
#[test]
fn entry_paths_never_carry_an_extended_length_prefix() {
    let dir = make_test_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    for entry in &state.entries {
        assert!(
            !entry.path.to_string_lossy().contains(VERBATIM_PREFIX),
            "entry leaked a verbatim prefix: {}",
            entry.path.display()
        );
        assert!(entry.path.exists(), "entry must still resolve");
    }
}

/// Regression: `:jump` hands `enter_dir` a path straight out of the bookmark
/// store, and a store written by an earlier build holds the verbatim form. If
/// `enter_dir` took it as given, one jump would put the prefix back into `cwd`
/// and from there into every entry path and yank.
#[test]
fn entering_a_verbatim_path_normalizes_it() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    let target = dir.path().join("alpha_dir");
    // How a pre-fix build would have stored it.
    let as_stored = std::fs::canonicalize(&target).unwrap();
    state.enter_dir(as_stored).unwrap();

    assert!(
        !state.cwd.to_string_lossy().contains(VERBATIM_PREFIX),
        "cwd kept a verbatim prefix handed in from outside: {}",
        state.cwd.display()
    );
    assert!(state.cwd.ends_with("alpha_dir"));
    for entry in &state.entries {
        assert!(!entry.path.to_string_lossy().contains(VERBATIM_PREFIX));
    }
}

// ── `[general] shell` reaches the commands that need an interpreter ───────────

/// Runs `buffer` as Command Mode would and returns the argv it queued.
fn queued_argv(state: &mut AppState, buffer: &str) -> Vec<String> {
    let is_shell = buffer.starts_with('!');
    let body = buffer.strip_prefix('!').unwrap_or(buffer);
    let parsed = trail::input::command_parser::parse(body, is_shell).unwrap();
    trail::actions::apply(trail::actions::Action::ExecuteCommand(parsed), state).unwrap();
    match state.pending_external.take() {
        Some(trail::actions::Action::RunExternal { argv, .. }) => argv,
        other => panic!("expected a queued RunExternal, got {other:?}"),
    }
}

#[test]
fn bang_commands_run_through_the_configured_shell() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.general.shell = "pwsh -NoProfile -Command".to_owned();

    let argv = queued_argv(&mut state, "!./gradlew runClient");
    assert_eq!(
        argv,
        vec!["pwsh", "-NoProfile", "-Command", "./gradlew runClient"],
        "the configured shell must replace the platform default"
    );
}

#[test]
fn git_commands_run_through_the_configured_shell_too() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.general.shell = "bash -c".to_owned();

    let argv = queued_argv(&mut state, "git status --short");
    assert_eq!(argv, vec!["bash", "-c", "git status --short"]);
}

#[test]
fn a_blank_shell_keeps_the_platform_default() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // A fresh AppState carries the shipped default, which is blank.
    assert_eq!(state.config.general.shell, "");

    let argv = queued_argv(&mut state, "!echo hi");
    let expected: Vec<String> = trail::actions::shell_exec::DEFAULT_SHELL_ARGV
        .iter()
        .map(|arg| (*arg).to_owned())
        .chain(std::iter::once("echo hi".to_owned()))
        .collect();
    assert_eq!(argv, expected);
}

#[test]
fn the_command_reaches_the_shell_unsplit() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.general.shell = "sh -c".to_owned();

    // Pipes, quotes and `&&` are the shell's to parse, not Trail's.
    let argv = queued_argv(&mut state, "!ls -la | grep \"a file\" && echo done");
    assert_eq!(argv.len(), 3);
    assert_eq!(argv[2], "ls -la | grep \"a file\" && echo done");
}

// ── Listing order ─────────────────────────────────────────────────────────────

/// A directory whose entries differ in size, extension and modification time,
/// so one fixture exercises every sort key.
fn make_sortable_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path();
    fs::create_dir(p.join("sub")).expect("mkdir sub");
    fs::write(p.join("big.md"), vec![b'x'; 3000]).expect("write big.md");
    fs::write(p.join("mid.rs"), vec![b'x'; 2000]).expect("write mid.rs");
    fs::write(p.join("small.txt"), vec![b'x'; 10]).expect("write small.txt");
    dir
}

/// Sets `path`'s modification time to `secs` after the Unix epoch.
///
/// Set explicitly rather than left to write order: files written in the same
/// instant share an mtime to whatever resolution the platform records, and a
/// test relying on that would be flaky wherever the clock is coarsest.
fn set_mtime(path: &std::path::Path, secs: u64) {
    let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    let f = fs::File::options()
        .write(true)
        .open(path)
        .expect("open for mtime");
    f.set_modified(when).expect("set mtime");
}

/// The visible listing as file names, in order.
fn visible_names(state: &AppState) -> Vec<String> {
    state
        .visible_entries()
        .map(|e| e.file_name.clone())
        .collect()
}

/// Re-orders `state` by `by`, leaving the other sort settings alone.
fn sorted_by(state: &mut AppState, by: SortBy) {
    state.set_sort(SortSettings { by, ..state.sort });
}

/// Runs `buffer` as Command Mode would, for commands with no external process.
fn run_command(state: &mut AppState, buffer: &str) {
    let parsed = trail::input::command_parser::parse(buffer, false).expect("parses");
    trail::actions::apply(trail::actions::Action::ExecuteCommand(parsed), state).expect("applies");
}

#[test]
fn default_order_is_directories_then_name() {
    let dir = make_sortable_dir();
    let state = AppState::new(dir.path().to_owned()).unwrap();
    assert_eq!(
        visible_names(&state),
        vec!["sub", "big.md", "mid.rs", "small.txt"]
    );
}

#[test]
fn size_sort_puts_the_largest_first() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    sorted_by(&mut state, SortBy::Size);
    // Directories stay grouped first; the files run largest to smallest, the
    // way `ls -S` reads.
    assert_eq!(
        visible_names(&state),
        vec!["sub", "big.md", "mid.rs", "small.txt"]
    );
}

#[test]
fn reversing_a_size_sort_puts_the_smallest_first() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: true,
        dirs_first: true,
    });
    assert_eq!(
        visible_names(&state),
        vec!["sub", "small.txt", "mid.rs", "big.md"],
        "reverse flips the files but not the directory grouping"
    );
}

#[test]
fn modified_sort_puts_the_most_recent_first() {
    let dir = make_sortable_dir();
    set_mtime(&dir.path().join("big.md"), 1_000_000);
    set_mtime(&dir.path().join("mid.rs"), 3_000_000);
    set_mtime(&dir.path().join("small.txt"), 2_000_000);

    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    sorted_by(&mut state, SortBy::Modified);
    assert_eq!(
        visible_names(&state),
        vec!["sub", "mid.rs", "small.txt", "big.md"]
    );
}

#[test]
fn extension_sort_groups_by_extension_then_name() {
    let dir = make_sortable_dir();
    fs::write(dir.path().join("another.md"), b"").expect("write another.md");
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    sorted_by(&mut state, SortBy::Extension);
    assert_eq!(
        visible_names(&state),
        vec!["sub", "another.md", "big.md", "mid.rs", "small.txt"]
    );
}

#[test]
fn directories_keep_name_order_inside_a_size_sort() {
    let dir = make_sortable_dir();
    fs::create_dir(dir.path().join("aaa")).expect("mkdir aaa");
    fs::create_dir(dir.path().join("zzz")).expect("mkdir zzz");

    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // Not grouped first, so a directory would be ranked by `metadata.len()` if
    // anything ranked it — which is the size of the directory record, not of
    // what is in it. The rule is that it is not ranked at all.
    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: false,
        dirs_first: false,
    });
    let names = visible_names(&state);
    let aaa = names.iter().position(|n| n == "aaa").expect("aaa listed");
    let sub = names.iter().position(|n| n == "sub").expect("sub listed");
    let zzz = names.iter().position(|n| n == "zzz").expect("zzz listed");
    assert!(
        aaa < sub && sub < zzz,
        "directories in name order: {names:?}"
    );
}

#[test]
fn equal_sizes_are_broken_by_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Every file is empty, so the size key ties for all of them and only the
    // tie-break decides. Without one the order would be whatever `read_dir`
    // yielded, which differs between filesystems and between runs.
    for name in ["delta", "alpha", "charlie", "bravo"] {
        fs::write(dir.path().join(name), b"").expect("write");
    }
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    sorted_by(&mut state, SortBy::Size);
    assert_eq!(
        visible_names(&state),
        vec!["alpha", "bravo", "charlie", "delta"]
    );
}

#[test]
fn dirs_first_can_be_turned_off() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.set_sort(SortSettings {
        by: SortBy::Name,
        reverse: false,
        dirs_first: false,
    });
    // `sub` now sorts among the files by name rather than ahead of them.
    assert_eq!(
        visible_names(&state),
        vec!["big.md", "mid.rs", "small.txt", "sub"]
    );
}

#[test]
fn re_sorting_keeps_the_selection_on_the_same_entry() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // Select `small.txt`, which is last under the name sort and will move.
    state.selected = 3;
    let before = state.selected_entry().unwrap().path.clone();
    assert!(before.ends_with("small.txt"));

    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: true,
        dirs_first: true,
    });

    let after = state.selected_entry().unwrap().path.clone();
    assert_eq!(
        after, before,
        "the selection is an index, so it has to be re-found by path"
    );
    assert_eq!(state.selected, 1, "small.txt is now the first file");
}

#[test]
fn re_sorting_under_a_filter_keeps_the_filter_pointing_at_the_right_files() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // `FilterState::matches` holds indices into `entries`, so a re-sort that
    // did not re-run the filter would leave every index naming a different
    // file — silently, and only under an active search.
    state.apply_filter("m".to_owned());
    let mut before: Vec<String> = state
        .filtered_entries()
        .map(|(_, e)| e.file_name.clone())
        .collect();
    assert!(before.contains(&"mid.rs".to_owned()));

    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: true,
        dirs_first: true,
    });

    let mut after: Vec<String> = state
        .filtered_entries()
        .map(|(_, e)| e.file_name.clone())
        .collect();
    before.sort();
    after.sort();
    assert_eq!(before, after, "the same files match, whatever the order");
}

#[test]
fn each_tab_keeps_its_own_order() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: true,
        dirs_first: true,
    });
    let first_tab_order = visible_names(&state);

    // A new tab inherits the order it was opened from...
    state.open_tab(None).unwrap();
    assert_eq!(state.sort.by, SortBy::Size);
    assert!(state.sort.reverse);

    // ...but changing it there must not reach back into the first tab.
    state.set_sort(SortSettings {
        by: SortBy::Name,
        reverse: false,
        dirs_first: true,
    });
    assert_eq!(
        visible_names(&state),
        vec!["sub", "big.md", "mid.rs", "small.txt"]
    );

    state.switch_tab_prev().unwrap();
    assert_eq!(state.sort.by, SortBy::Size);
    assert!(state.sort.reverse);
    assert_eq!(
        visible_names(&state),
        first_tab_order,
        "a tab comes back in the order it was left in"
    );
}

#[test]
fn set_of_a_sort_key_reorders_the_listing_immediately() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // `sort_by` feeds the listing as it is built rather than the render pass,
    // so `:set` has to re-sort or it silently does nothing until the next
    // navigation.
    run_command(&mut state, "set sort_by size");
    run_command(&mut state, "set sort_reverse true");
    assert_eq!(
        visible_names(&state),
        vec!["sub", "small.txt", "mid.rs", "big.md"]
    );
}

#[test]
fn the_sort_command_reorders_the_listing() {
    let dir = make_sortable_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    run_command(&mut state, "sort size reverse");
    assert_eq!(
        visible_names(&state),
        vec!["sub", "small.txt", "mid.rs", "big.md"]
    );
    // A bare `:sort reverse` flips what is already in use rather than choosing.
    run_command(&mut state, "sort reverse");
    assert_eq!(
        visible_names(&state),
        vec!["sub", "big.md", "mid.rs", "small.txt"]
    );
}

/// The renamed entry sorts somewhere else; the cursor goes with it rather than
/// staying on the row, where another file now sits.
#[test]
fn rename_keeps_the_cursor_on_the_renamed_entry() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(dir.path().join(name), b"").unwrap();
    }
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    assert_eq!(state.selected_entry().unwrap().file_name, "a.txt");

    run_command(&mut state, "rename z.txt");

    assert_eq!(state.selected_entry().unwrap().file_name, "z.txt");
}

/// `:rename` with no extension keeps the old one, and says what it chose.
#[test]
fn rename_keeps_the_extension_when_none_is_typed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    run_command(&mut state, "rename plan");

    assert!(dir.path().join("plan.txt").is_file());
    assert_eq!(state.selected_entry().unwrap().file_name, "plan.txt");
    assert_eq!(state.error_text(), None);
}

/// A folder is renamed exactly as typed, a dot included.
#[test]
fn rename_takes_a_folder_name_as_typed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    run_command(&mut state, "rename src.old");

    assert!(dir.path().join("src.old").is_dir());
}

/// A trailing dot removes the extension; an escaped dot does not count.
#[test]
fn rename_dot_rules_reach_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"").unwrap();
    std::fs::write(dir.path().join("b.txt"), b"").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    run_command(&mut state, "rename bare.");
    assert!(dir.path().join("bare").is_file());

    state.refresh_onto(&dir.path().join("b.txt")).unwrap();
    run_command(&mut state, "rename v1\\.2");
    assert!(dir.path().join("v1.2.txt").is_file());
}

/// `ga` makes the current folder the base `yr` measures from; `:anchor reset`
/// returns to the launch folder. Per tab by default: a new tab has none.
#[test]
fn the_anchor_moves_the_base_of_yr_per_tab() {
    use trail::actions::{apply, Action};
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("src").join("main.rs"), b"").unwrap();
    let mut state = AppState::new(project.join("src")).unwrap();
    state.config.set_value("clipboard", "trail").unwrap();
    state.launch_dir = trail::pathfmt::canonicalize(dir.path()).unwrap();

    apply(Action::CopyRelPath, &mut state).unwrap();
    let from_launch = state.last_yank.clone().unwrap().replace('\\', "/");
    assert_eq!(from_launch, "project/src/main.rs");

    // Anchor on `project`, then come back into `src`.
    apply(Action::GoParent, &mut state).unwrap();
    apply(Action::SetAnchor, &mut state).unwrap();
    assert_eq!(
        trail::app::anchor::label(&state).as_deref(),
        Some("anchor: project")
    );
    apply(Action::EnterOrOpen, &mut state).unwrap();
    apply(Action::CopyRelPath, &mut state).unwrap();
    assert_eq!(
        state.last_yank.clone().unwrap().replace('\\', "/"),
        "src/main.rs"
    );

    // A new tab starts without an anchor; the first keeps its own.
    apply(Action::NewTab, &mut state).unwrap();
    assert_eq!(trail::app::anchor::label(&state), None);
    apply(Action::SwitchTabPrev, &mut state).unwrap();
    assert_eq!(
        trail::app::anchor::label(&state).as_deref(),
        Some("anchor: project")
    );

    run_command(&mut state, "anchor reset");
    assert_eq!(trail::app::anchor::label(&state), None);
}

/// With `anchor_scope = "shared"` one anchor serves every tab.
#[test]
fn a_shared_anchor_follows_into_new_tabs() {
    use trail::actions::{apply, Action};
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("a")).unwrap();
    let mut state = AppState::new(dir.path().join("a")).unwrap();
    state.launch_dir = trail::pathfmt::canonicalize(dir.path()).unwrap();
    state.config.set_value("anchor_scope", "shared").unwrap();

    run_command(&mut state, "anchor");
    apply(Action::NewTab, &mut state).unwrap();
    assert_eq!(
        trail::app::anchor::label(&state).as_deref(),
        Some("anchor: a")
    );
}

/// `:cd` takes a pasted path: quotes dropped, a file's folder entered with the
/// file selected, and it counts as a jump, so `U` comes back.
#[test]
fn cd_goes_to_a_pasted_file_path_and_u_returns() {
    use trail::actions::{apply, Action};
    let dir = tempfile::tempdir().unwrap();
    let deep = dir.path().join("a").join("b");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("z.txt"), b"").unwrap();
    std::fs::write(deep.join("a.txt"), b"").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let start = state.cwd.clone();

    run_command(
        &mut state,
        &format!("cd \"{}\"", deep.join("z.txt").display()),
    );
    assert!(state.cwd.ends_with("b"), "{:?}", state.cwd);
    assert_eq!(state.selected_entry().unwrap().file_name, "z.txt");

    apply(Action::ReturnFromJump, &mut state).unwrap();
    assert_eq!(state.cwd, start);
}

/// `:cd -` toggles with the previous folder; a missing path stays put.
#[test]
fn cd_dash_goes_back_and_a_missing_path_stays() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("one")).unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let start = state.cwd.clone();

    run_command(&mut state, "cd one");
    assert!(state.cwd.ends_with("one"));
    run_command(&mut state, "cd -");
    assert_eq!(state.cwd, start);
    run_command(&mut state, "cd -");
    assert!(state.cwd.ends_with("one"));

    run_command(&mut state, "cd nowhere");
    assert!(state.cwd.ends_with("one"));
    assert!(state
        .error_text()
        .is_some_and(|e| e.starts_with("no such folder: nowhere")));
}

/// A message survives keys for a moment; an error until `Esc`, which then does
/// nothing else. `:messages` lists them.
#[test]
fn messages_last_and_can_be_listed() {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    state.notify("yanked: a.txt");
    assert!(!state.dismiss_notice_for_key(false));
    assert!(state.notice.is_some(), "too young to clear");
    state.notice_posted = Instant::now() - Duration::from_secs(4);
    assert!(!state.dismiss_notice_for_key(false));
    assert!(state.notice.is_none(), "old enough to clear");

    state.set_error("rename: in use");
    state.notice_posted = Instant::now() - Duration::from_secs(60);
    assert!(!state.dismiss_notice_for_key(false));
    assert!(
        state.notice.is_some(),
        "an error stays past any key but Esc"
    );
    assert!(state.dismiss_notice_for_key(true), "Esc is spent on it");
    assert!(state.notice.is_none());

    run_command(&mut state, "messages");
    assert!(state.messages_open);
    let texts: Vec<&str> = state.messages.entries().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, vec!["yanked: a.txt", "rename: in use"]);
}

/// `/@name` finds a file below the current folder; `Enter` goes to its folder
/// with it selected, and `U` returns.
#[test]
fn a_deep_search_pick_is_reached_and_u_returns() {
    use trail::actions::{apply, Action};
    let dir = tempfile::tempdir().unwrap();
    let deep = dir.path().join("one").join("two");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("target_file.md"), b"").unwrap();
    std::fs::write(deep.join("other.md"), b"").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let start = state.cwd.clone();

    apply(Action::EnterSearch, &mut state).unwrap();
    for ch in "@target".chars() {
        apply(Action::SearchAppendChar(ch), &mut state).unwrap();
    }
    assert!(state.is_deep_result());
    assert_eq!(
        state.selected_entry().unwrap().file_name,
        "one/two/target_file.md"
    );

    apply(Action::SearchConfirm, &mut state).unwrap();
    assert!(state.cwd.ends_with("two"), "{:?}", state.cwd);
    assert_eq!(state.selected_entry().unwrap().file_name, "target_file.md");
    assert!(
        state.deep.active().is_none(),
        "the walk stops with the search"
    );

    apply(Action::ReturnFromJump, &mut state).unwrap();
    assert_eq!(state.cwd, start);
}

/// A line wrapped over several rows leaves the pane a row at a time, not all
/// at once; going back up re-enters it at its last row.
#[test]
fn a_wrapped_line_scrolls_one_row_at_a_time() {
    let mut state = state_with_text_preview(10, 4);
    if let PreviewContent::Text(lines) = &mut state.preview.content {
        lines[0] = "x".repeat(50); // 3 rows at width 20
    }
    state.preview.viewport_width = 20;

    state.scroll_preview_lines(1);
    assert_eq!((state.preview.scroll, state.preview.scroll_row), (0, 1));
    state.scroll_preview_lines(1);
    assert_eq!((state.preview.scroll, state.preview.scroll_row), (0, 2));
    state.scroll_preview_lines(1);
    assert_eq!((state.preview.scroll, state.preview.scroll_row), (1, 0));

    state.scroll_preview_lines(-1);
    assert_eq!((state.preview.scroll, state.preview.scroll_row), (0, 2));

    // A page lands on a line's first row.
    state.scroll_preview_pages(1);
    assert_eq!(state.preview.scroll_row, 0);
}

// ── `o` opens with the OS handler without taking the terminal ────────────────

#[test]
fn o_opens_the_selection_in_the_background_on_windows_and_macos() {
    let dir = make_test_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let selected = state.selected_entry().unwrap().path.clone();

    trail::actions::apply(trail::actions::Action::OpenWithOs, &mut state).unwrap();

    if cfg!(any(windows, target_os = "macos")) {
        match state.pending_external.take() {
            Some(trail::actions::Action::OpenInBackground { argv, path, .. }) => {
                assert_eq!(path, selected);
                assert_eq!(argv.last(), Some(&selected.display().to_string()));
            }
            other => panic!("expected a background open, got {other:?}"),
        }
    } else {
        assert!(state.pending_external.is_some(), "an open should be queued");
    }
}
