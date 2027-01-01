//! Action system: the `Action` enum and `apply(action, state)`.
//!
//! Every user-initiated mutation flows through an `Action` value, keeping
//! the state machine testable independently of input handling.

pub mod cd;
pub mod clipboard;
pub mod clipboard_route;
pub mod deletion;
pub mod fs_ops;
pub mod os_open;
pub mod progress;
pub mod rename_name;
pub mod run_report;
pub mod shell_exec;
pub mod transfer;

use std::path::{Path, PathBuf};

use crate::app::mode::Mode;
use crate::app::state::{AppState, StateError};
use crate::input::command_parser::ParsedCommand;
use crate::plugin::announce;
use crate::plugin::request::Origin;
use crate::plugin::results::FinishedRun;
use transfer::{TransferItem, TransferKind};

/// Every user-initiated state change is represented as one of these variants.
///
/// Phase 1 implements the navigation actions; Phase 2 the search actions;
/// Phase 3 adds filesystem mutations, clipboard, and command execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    // ── Navigation ──────────────────────────────────────────────────────────
    /// Move the selection cursor down one row.
    MoveDown,
    /// Move the selection cursor up one row.
    MoveUp,
    /// Jump the selection to the first entry.
    JumpTop,
    /// Jump the selection to the last entry.
    JumpBottom,
    /// Enter the selected directory, or open the selected file in the configured
    /// editor. For directories this is handled synchronously in `apply`; for
    /// files it returns [`Action::RunExternal`] via the `apply_enter_or_open`
    /// helper so the event loop can call `shell_exec::run_external` on the
    /// async path.
    EnterOrOpen,
    /// Navigate to the parent directory.
    GoParent,
    /// Navigate back in the directory history (`u`).
    HistoryBack,
    /// Navigate forward in the directory history (`Ctrl-r`).
    HistoryForward,
    /// Return to where the newest jump (`:jump`) was made from (`U`),
    /// skipping the directories visited since.
    ReturnFromJump,
    /// Reload the current directory listing.
    Refresh,
    /// Toggle visibility of hidden files.
    ToggleHidden,

    // ── Listing order ───────────────────────────────────────────────────────
    /// Re-order the active tab's listing by the given key.
    SetSortBy(crate::app::sort::SortBy),
    /// Flip the active tab's listing order.
    ToggleSortReverse,
    /// Toggle whether directories are grouped ahead of files in the active tab.
    ToggleDirsFirst,
    /// Step the details column through `none → size → modified → both → none`.
    CycleEntryDetails,

    // ── Preview scrolling ───────────────────────────────────────────────────
    /// Scroll the preview pane down one line, leaving the selection alone.
    PreviewScrollDown,
    /// Scroll the preview pane up one line, leaving the selection alone.
    PreviewScrollUp,
    /// Scroll the preview pane down one screenful (less a two-line overlap).
    PreviewPageDown,
    /// Scroll the preview pane up one screenful (less a two-line overlap).
    PreviewPageUp,
    /// Scroll the preview pane back to its first line.
    PreviewScrollTop,
    /// Scroll the preview pane to the last loaded line, which is the end of the
    /// file only when the preview is not truncated.
    PreviewScrollBottom,

    // ── Mode transitions ──────────────────────────────────────────────────
    /// Enter Search Mode (Phase 2 wires the actual filter logic).
    EnterSearch,
    /// Enter Command Mode (Phase 3 wires the actual command parser).
    EnterCommand,
    /// Exit the current mode, returning to Navigation.
    ExitMode,

    // ── Search Mode ───────────────────────────────────────────────────────
    /// Insert `char` at the Search Mode query's cursor and re-run the fuzzy
    /// filter.
    SearchAppendChar(char),
    /// Insert Trail's clipboard (the last yank) at the query's cursor, on one
    /// line. `Ctrl-v`.
    SearchPaste,
    /// Delete the character before the cursor in the Search Mode query and
    /// re-run the fuzzy filter. No-op at the start of the query. `Backspace`.
    SearchDeleteChar,
    /// Delete the character under the cursor. `Delete`.
    SearchDeleteForward,
    /// Move the query's cursor one character left. `←`.
    SearchCursorLeft,
    /// Move the query's cursor one character right, or at the end of the
    /// query confirm, as [`Action::SearchConfirm`]. `→`.
    SearchCursorRight,
    /// Move the query's cursor to its start. `Home`.
    SearchCursorHome,
    /// Move the query's cursor to its end. `End`.
    SearchCursorEnd,
    /// Move the filtered-list selection down by one row.
    SearchMoveDown,
    /// Move the filtered-list selection up by one row.
    SearchMoveUp,
    /// Confirm the current filtered selection: enter a directory or leave
    /// Search Mode if the selected entry is a file (file open is Phase 6).
    SearchConfirm,

    // ── Command Mode ──────────────────────────────────────────────────────
    /// Feed a single key event into the Command Mode buffer.
    CommandKey(crossterm::event::KeyEvent),
    /// Do the last file operation again (`@`): the newest `:`/`!` command, or
    /// `dd`, `pp` or `pm`, whichever came last — see [`Repeatable`]. Like
    /// Vim's `.`, it acts on whatever is selected — or marked — now.
    RepeatLastCommand,

    // ── Filesystem mutations (Phase 3) ────────────────────────────────────
    /// Execute a validated, parsed command (dispatched after Command Mode submit).
    ExecuteCommand(ParsedCommand),
    /// Run a plugin's action from a key it bound. Unlike typing `:plugin`, `@`
    /// repeats it only if the plugin asked for that.
    RunPlugin {
        /// The action's registered name.
        name: String,
        /// The argument the binding gives it.
        arg: String,
    },
    /// Copy the absolute path of the selected entry to the yank buffer.
    CopyAbsPath,
    /// Copy the relative path of the selected entry to the yank buffer.
    CopyRelPath,
    /// Copy the filename of the selected entry to the yank buffer.
    CopyFilename,
    /// Copy the content of the selected entry to the yank buffer: the text of
    /// a file, or the listing of a directory.
    CopyContent,
    /// Begin the `dd` delete flow — sets `pending_delete = true`.
    BeginDelete,
    /// Confirm and execute the pending delete.
    ConfirmDelete,
    /// Cancel the pending delete confirmation.
    CancelDelete,
    /// Mark or unmark the selected entry (`Space`). The selection stays put;
    /// a run of entries is marked with visual mode (`v`).
    ToggleMark,
    /// Unmark everything (`Esc` in Navigation Mode, `:unmark`). While the git
    /// view is showing, `Esc` closes it instead and leaves the marks.
    ClearMarks,
    /// Show or hide the git view in the status bar (`gi`).
    ToggleGitView,
    /// Make the current folder the anchor `yr` measures from (`ga`).
    SetAnchor,
    /// Copy (`pp`) or move (`pm`) every marked entry into `cwd`.
    PasteMarks(TransferKind),
    /// Enter visual mode (`v`), anchoring a range at the selection.
    EnterVisual,
    /// Add the visual range to the marks and return to Navigation Mode, then
    /// apply the follow-up action if there is one — so `h`/`l` in visual mode
    /// mark the range and navigate in one key.
    CommitVisual(Option<Box<Action>>),
    /// Set `state.pending_nav_key` to begin a multi-key Navigation Mode
    /// sequence (`y` for clipboard, `d` for delete). The following key
    /// resolves the sequence in `keymap::navigation`.
    SetPendingNavKey(char),

    // ── Shell integration (Phase 6) ───────────────────────────────────────
    /// Run an external process using the terminal suspend/resume sequence.
    ///
    /// Produced by `apply` for file-open and `!<shell command>` actions;
    /// handled by the event loop in `main.rs` which calls
    /// `shell_exec::run_external` and forces a full redraw on return.
    RunExternal {
        /// The argument vector: `argv[0]` is the program, `argv[1..]` are args.
        argv: Vec<String>,
        /// Working directory for the subprocess. Typically `state.cwd`.
        cwd: std::path::PathBuf,
        /// Whether to hold the screen after the command finishes so its output
        /// can be read. Resolved from `[general] shell_pause` for `!` and
        /// `:git`, and always [`shell_exec::ShellPause::Never`] for the editor
        /// and OS-handler opens, which draw their own screens.
        pause: shell_exec::ShellPause,
        /// The command as typed, `!cargo test` or `:git status`, for the result
        /// block and the status bar. `None` for the editor and OS-handler opens,
        /// which report only when they fail.
        label: Option<String>,
        /// The file handed to the editor or the OS handler, for the exit
        /// summary's count of files opened and edited. `None` for commands.
        opens: Option<crate::summary::Opens>,
        /// Who asked for it, which decides who hears how it went.
        origin: Origin,
    },

    /// Open `path` with the OS handler without handing the terminal over.
    ///
    /// Produced by `apply` for `o` where [`os_open::runs_in_background`] holds;
    /// the event loop starts it with [`os_open::spawn`] and its outcome comes
    /// back as [`crate::workers::WorkerMsg::Opened`]. Queued in
    /// `pending_external`, like [`Action::RunExternal`].
    OpenInBackground {
        /// The handler's argument vector, from [`os_open::handler_argv`].
        argv: Vec<String>,
        /// Working directory for the handler. Typically `state.cwd`.
        cwd: std::path::PathBuf,
        /// The entry opened, for the exit summary and the error message.
        path: std::path::PathBuf,
        /// Who asked for it, which decides who hears how it went.
        origin: Origin,
    },

    // ── Quit ─────────────────────────────────────────────────────────────
    /// Quit the application normally (writes `--cwd-file` in Phase 6).
    Quit,
    /// Cancel the application without writing `--cwd-file`.
    ///
    /// Mapped to `Ctrl-C`. The shell wrapper does nothing and the parent
    /// shell stays in its original directory.
    Cancel,

    // ── OS open ─────────────────────────────────────────────────────────
    /// Open the selected entry with the OS default handler.
    ///
    /// On macOS uses `open`, on Linux `xdg-open`, on Windows `cmd /C start`.
    /// Bound to `o` in Navigation Mode. See [`os_open`].
    OpenWithOs,

    // ── Tab management (Phase 8) ──────────────────────────────────────
    /// Open a new tab rooted at the current working directory.
    NewTab,
    /// Close the currently active tab. No-op if only one tab is open.
    CloseTab,
    /// Switch focus to the next tab, wrapping from the last to the first.
    SwitchTabNext,
    /// Switch focus to the previous tab, wrapping from the first to the last.
    SwitchTabPrev,
    /// Open the tab panel from Navigation Mode, or close it without switching.
    ToggleTabPanel,
    /// Move the tab panel's selector one tab down, stopping at the last.
    TabPanelDown,
    /// Move the tab panel's selector one tab up, stopping at the first.
    TabPanelUp,
    /// Move the tab panel's selector to the first tab.
    TabPanelTop,
    /// Move the tab panel's selector to the last tab.
    TabPanelBottom,
    /// Switch to the tab under the selector and close the panel.
    TabPanelEnter,
}

/// What `@` repeats: the last file operation, typed or pressed.
///
/// Only operations are recorded — commands and the keys that change files
/// (`dd`, `pp`, `pm`, and a plugin's if it asks). Moving, marking and yanking are not, so `j` between a
/// `dd` and an `@` does not replace the `dd`; it is what makes `dd`, `j`, `@`
/// work the way Vim's `.` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repeatable {
    /// A `:` command without its `:`, or a `!` command with its `!`.
    CommandLine(String),
    /// A key's action, replayed as if the key were pressed again. A repeated
    /// `dd` therefore still asks for confirmation.
    Key(Action),
}

/// Reports the last run of an external command in the status bar: a failure in
/// the error colour, a success as an ordinary notice.
///
/// Whatever `[general] shell_pause` says: the result block is out of sight as
/// soon as the alternate screen returns, and under `never` this is the only
/// report there is. The editor and the OS file handler report only a failure.
///
/// `origin` asked for it, and it ran in `cwd`: plugins that want to know how a
/// command went are told both.
pub fn report_run(
    state: &mut AppState,
    report: &run_report::RunReport,
    cwd: PathBuf,
    origin: Origin,
) {
    // A labelled run of the user's is a `!` or `:git` command, already counted
    // when it was dispatched; only now is it known whether it failed.
    if report.label.is_some() && !report.succeeded() && origin == Origin::User {
        state.stats.failed_commands += 1;
    }
    if let Some(line) = report.status_line() {
        if report.succeeded() {
            state.notify(line);
        } else {
            state.set_error(line);
        }
    }
    announce::note_run(
        state,
        FinishedRun {
            report: report.clone(),
            cwd,
            origin,
        },
    );
}

/// Applies `action` to `state`, returning an error if a filesystem operation
/// fails.
///
/// This is the single entry point for all state mutations from the UI thread.
/// Callers should call this rather than mutating `AppState` directly, so that
/// tests can drive state through `Action` values without a running terminal.
///
/// # Errors
///
/// Returns [`StateError`] if a navigation or directory-loading action fails.
pub fn apply(action: Action, state: &mut AppState) -> Result<(), StateError> {
    match action {
        Action::MoveDown => state.move_down(),
        Action::MoveUp => state.move_up(),
        Action::JumpTop => state.jump_top(),
        Action::JumpBottom => state.jump_bottom(),

        Action::PreviewScrollDown => state.scroll_preview_lines(1),
        Action::PreviewScrollUp => state.scroll_preview_lines(-1),
        Action::PreviewPageDown => state.scroll_preview_pages(1),
        Action::PreviewPageUp => state.scroll_preview_pages(-1),
        Action::PreviewScrollTop => state.scroll_preview_to_edge(false),
        Action::PreviewScrollBottom => state.scroll_preview_to_edge(true),

        Action::EnterOrOpen => {
            if let Some(entry) = state.selected_entry().cloned() {
                use crate::app::state::EntryKind;
                match entry.kind {
                    EntryKind::Dir => {
                        state.enter_dir(entry.path)?;
                    }
                    EntryKind::File | EntryKind::Symlink => {
                        // Phase 6: open the file in the configured editor.
                        // We cannot call shell_exec::run_external here because
                        // apply() is synchronous and run_external manipulates
                        // the terminal. Instead we store the RunExternal action
                        // in state so the event loop can execute it.
                        let editor = state.config.general.editor.clone();
                        state.pending_external = Some(Action::RunExternal {
                            argv: vec![editor, entry.path.display().to_string()],
                            cwd: state.cwd.clone(),
                            // An editor owns the screen while it runs and leaves
                            // nothing to read behind it.
                            pause: shell_exec::ShellPause::Never,
                            label: None,
                            opens: Some(crate::summary::Opens::Editor(entry.path.clone())),
                            origin: announce::acting(state),
                        });
                        state.dirty = true;
                    }
                }
            }
        }

        Action::GoParent => {
            state.go_parent()?;
        }

        // At either end of the history these used to do nothing at all, which
        // reads as a key that is not working — the same reason a tab switch
        // with one tab says so.
        Action::HistoryBack => {
            if state.history.can_go_back() {
                state.history_back()?;
            } else {
                state.notify("no earlier directory — u goes back once you have moved");
            }
        }

        Action::HistoryForward => {
            if state.history.can_go_forward() {
                state.history_forward()?;
            } else {
                state.notify("no later directory — Ctrl-r goes forward after u");
            }
        }

        Action::ReturnFromJump => {
            let before = state.cwd.clone();
            match state.return_from_jump()? {
                None => state.notify("no jump to return from — :jump makes one"),
                Some(0) => {}
                Some(skipped) if state.cwd == before => state.notify(format!(
                    "no jump to return from — {skipped} led to directories that are gone"
                )),
                Some(skipped) => state.notify(format!(
                    "skipped {skipped} jump(s) to directories that are gone"
                )),
            }
        }

        Action::Refresh => {
            state.refresh()?;
        }

        Action::ToggleHidden => {
            state.toggle_hidden()?;
        }

        Action::SetSortBy(by) => {
            apply_sort(state, |s| s.by = by);
        }

        Action::ToggleSortReverse => {
            apply_sort(state, |s| s.reverse = !s.reverse);
        }

        Action::ToggleDirsFirst => {
            apply_sort(state, |s| s.dirs_first = !s.dirs_first);
        }

        Action::CycleEntryDetails => {
            // Read at render time, so unlike the sort keys this needs nothing
            // rebuilt — the next frame simply draws the new column.
            let next = state.config.navigation.details().next();
            state.config.navigation.entry_details = next.as_str().to_owned();
            state.notify(format!("details: {}", next.as_str()));
            state.dirty = true;
        }

        // Mode transitions.
        Action::EnterSearch => {
            state.mode = Mode::Search {
                query: String::new(),
                matches: Vec::new(),
                cursor: 0,
            };
            // Entering Search Mode with an empty query shows all entries.
            state.apply_filter(String::new());
            state.dirty = true;
        }

        Action::EnterCommand => {
            state.mode = Mode::Command {
                buffer: String::new(),
                cursor: 0,
                history_index: None,
            };
            state.clear_notice();
            state.dirty = true;
        }

        Action::ExitMode => {
            if state.mode != Mode::Navigation {
                state.mode = Mode::Navigation;
                state.clear_filter();
                state.pending_delete = false;
                state.clear_notice();
                state.pending_nav_key = None;
                state.dirty = true;
            }
        }

        // Search Mode actions.
        Action::SearchAppendChar(ch) => edit_search(state, |query, cursor| {
            query.insert(*cursor, ch);
            *cursor += ch.len_utf8();
        }),

        Action::SearchPaste => {
            let Some(text) = state.last_yank.as_deref().map(clipboard_route::one_line) else {
                state.notify(NOTHING_YANKED_HINT);
                return Ok(());
            };
            edit_search(state, |query, cursor| {
                query.insert_str(*cursor, &text);
                *cursor += text.len();
            });
        }

        Action::SearchDeleteChar => edit_search(state, |query, cursor| {
            if let Some((at, _)) = query[..*cursor].char_indices().next_back() {
                query.remove(at);
                *cursor = at;
            }
        }),

        Action::SearchDeleteForward => edit_search(state, |query, cursor| {
            if *cursor < query.len() {
                query.remove(*cursor);
            }
        }),

        Action::SearchCursorLeft => edit_search(state, |query, cursor| {
            if let Some((at, _)) = query[..*cursor].char_indices().next_back() {
                *cursor = at;
            }
        }),

        Action::SearchCursorHome => edit_search(state, |_, cursor| *cursor = 0),

        Action::SearchCursorEnd => edit_search(state, |query, cursor| *cursor = query.len()),

        // `→` moves through the query, and at its end confirms, as it always
        // did before the query had a cursor.
        Action::SearchCursorRight => {
            let at_end = match &state.mode {
                Mode::Search { query, cursor, .. } => *cursor >= query.len(),
                _ => return Ok(()),
            };
            if at_end {
                return apply(Action::SearchConfirm, state);
            }
            edit_search(state, |query, cursor| {
                if let Some(ch) = query[*cursor..].chars().next() {
                    *cursor += ch.len_utf8();
                }
            });
        }

        Action::SearchMoveDown => {
            state.move_down();
        }

        Action::SearchMoveUp => {
            state.move_up();
        }

        Action::SearchConfirm if state.is_deep_result() => {
            // A match from below: go to its folder and select it, as a jump,
            // so `U` returns to where the search began.
            let Some(entry) = state.selected_entry().cloned() else {
                return Ok(());
            };
            state.mode = Mode::Navigation;
            state.clear_filter();
            if let Some(dir) = entry.path.parent().map(Path::to_path_buf) {
                if dir != state.cwd {
                    state.history.push_jump(state.cwd.clone());
                    state.enter_dir(dir)?;
                }
                state.refresh_onto(&entry.path)?;
            }
        }

        Action::SearchConfirm => {
            if let Some(entry) = state.selected_entry().cloned() {
                use crate::app::state::EntryKind;
                match entry.kind {
                    EntryKind::Dir => {
                        // Exit Search Mode first, then enter the directory —
                        // with the selection still on it, so that is what the
                        // parent remembers and `h` comes back to.
                        state.mode = Mode::Navigation;
                        state.clear_filter();
                        state.enter_dir(entry.path)?;
                    }
                    EntryKind::File | EntryKind::Symlink => {
                        // Phase 6: open in editor via the RunExternal mechanism.
                        state.mode = Mode::Navigation;
                        state.clear_filter();
                        let editor = state.config.general.editor.clone();
                        state.pending_external = Some(Action::RunExternal {
                            argv: vec![editor, entry.path.display().to_string()],
                            cwd: state.cwd.clone(),
                            pause: shell_exec::ShellPause::Never,
                            label: None,
                            opens: Some(crate::summary::Opens::Editor(entry.path.clone())),
                            origin: announce::acting(state),
                        });
                        state.dirty = true;
                    }
                }
            }
        }

        // ── Command Mode ─────────────────────────────────────────────────────
        Action::CommandKey(key) if is_paste_key(&key) => {
            let Some(text) = state.last_yank.as_deref().map(clipboard_route::one_line) else {
                state.notify(NOTHING_YANKED_HINT);
                return Ok(());
            };
            if let Mode::Command { buffer, cursor, .. } = &mut state.mode {
                buffer.insert_str(*cursor, &text);
                *cursor += text.len();
                state.dirty = true;
            }
        }

        Action::CommandKey(key) => {
            use crate::input::command_parser::{feed_with_sources, CompletionSources, FeedResult};

            // Extract buffer/cursor/history_index from the mode.
            let (buffer, cursor, history_index, is_shell) = if let Mode::Command {
                buffer,
                cursor,
                history_index,
            } = &mut state.mode
            {
                // Determine shell mode from the buffer's leading character.
                let is_shell = buffer.starts_with('!') || {
                    // Check if the raw key was '!' during initial entry.
                    // The mode's buffer is always the text after the sentinel,
                    // so we check the stored sentinel flag via the buffer prefix.
                    false
                };
                (buffer, cursor, history_index, is_shell)
            } else {
                return Ok(());
            };

            // We need owned copies to avoid borrow-checker issues when also
            // needing state for history/tab.
            let mut buf_owned = buffer.clone();
            let mut cur_owned = *cursor;
            let mut hist_owned = *history_index;
            let cwd = state.cwd.clone();

            let plugin_actions: Vec<String> = state
                .plugin_engine
                .as_ref()
                .map(|e| e.action_names())
                .unwrap_or_default();
            let plugin_action_refs: Vec<&str> = plugin_actions.iter().map(|s| s.as_str()).collect();
            let bookmarks: Vec<(String, PathBuf)> = state
                .bookmark_store
                .as_ref()
                .map(|store| {
                    store
                        .list()
                        .map(|(name, path)| (name.to_owned(), path.to_owned()))
                        .collect()
                })
                .unwrap_or_default();

            let result = {
                // Temporarily move command_history and tab_state out of state.
                // They are put back below.
                let hist = std::mem::take(&mut state.command_history);
                let mut tab = std::mem::take(&mut state.tab_state);

                let res = feed_with_sources(
                    key,
                    &mut buf_owned,
                    &mut cur_owned,
                    &mut hist_owned,
                    &mut tab,
                    &hist,
                    &cwd,
                    is_shell,
                    &CompletionSources {
                        plugin_actions: &plugin_action_refs,
                        bookmarks: &bookmarks,
                    },
                );

                state.command_history = hist;
                state.tab_state = tab;
                res
            };

            // Write the possibly-mutated buffer back into the mode.
            if let Mode::Command {
                buffer,
                cursor,
                history_index,
            } = &mut state.mode
            {
                *buffer = buf_owned;
                *cursor = cur_owned;
                *history_index = hist_owned;
            }

            match result {
                FeedResult::Updated | FeedResult::Completion { .. } => {
                    state.dirty = true;
                }
                FeedResult::Cancel => {
                    state.mode = Mode::Navigation;
                    state.clear_notice();
                    state.dirty = true;
                }
                FeedResult::Submit(submitted_buf) => {
                    // Push to history regardless of validity (so the user can
                    // edit and re-submit — but only non-empty strings).
                    if !submitted_buf.trim().is_empty() {
                        state.command_history.push(submitted_buf.clone());
                    }

                    // Exit Command Mode regardless.
                    state.mode = Mode::Navigation;
                    state.dirty = true;

                    if !submitted_buf.trim().is_empty() {
                        state.last_repeatable =
                            Some(Repeatable::CommandLine(submitted_buf.clone()));
                    }
                    run_command_line(state, &submitted_buf)?;
                }
            }
        }

        Action::RepeatLastCommand => match state.last_repeatable.clone() {
            Some(Repeatable::CommandLine(line)) => {
                state.clear_notice();
                run_command_line(state, &line)?;
            }
            Some(Repeatable::Key(action)) => apply(action, state)?,
            None => state.notify("nothing to repeat yet — @ repeats a command, dd, pp or pm"),
        },

        // ── Filesystem command execution ──────────────────────────────────────
        Action::ExecuteCommand(cmd) => {
            execute_parsed_command(cmd, state)?;
        }

        Action::RunPlugin { name, arg } => {
            run_plugin_action(state, &name, &arg);
            // The action has had its range, so visual mode ends, as after `dd`.
            // What it asked for is applied afterwards, in Navigation Mode.
            if matches!(state.mode, Mode::Visual { .. }) {
                state.mode = Mode::Navigation;
                state.dirty = true;
            }
            let repeatable = state
                .plugin_engine
                .as_ref()
                .is_some_and(|e| e.is_repeatable(&name));
            if repeatable {
                let again = Action::RunPlugin { name, arg };
                state.last_repeatable = Some(Repeatable::Key(again));
            }
        }

        // ── Clipboard ─────────────────────────────────────────────────────────
        Action::CopyAbsPath => {
            if let Some(entry) = state.selected_entry().cloned() {
                record_yank(state, clipboard::absolute_path_text(&entry.path));
            }
        }

        Action::CopyRelPath => {
            if let Some(entry) = state.selected_entry().cloned() {
                // Relative to the anchor, which is where Trail was launched
                // unless `:anchor` moved it — not to the directory being
                // browsed: against `cwd` this yanked the bare file name,
                // duplicating `yn`.
                let base = crate::app::anchor::base(state).to_path_buf();
                record_yank(state, clipboard::relative_path_text(&entry.path, &base));
            }
        }

        Action::CopyFilename => {
            if let Some(entry) = state.selected_entry().cloned() {
                record_yank(state, clipboard::filename_text(&entry.path));
            }
        }

        Action::CopyContent => {
            if let Some(entry) = state.selected_entry().cloned() {
                let show_hidden = state.show_hidden;
                record_yank(state, clipboard::content_text(&entry.path, show_hidden));
            }
        }

        // ── Delete with confirmation ───────────────────────────────────────────
        Action::BeginDelete => {
            let has_target = state.selected_entry().is_some()
                || !state.marks.is_empty()
                || matches!(state.mode, Mode::Visual { .. });
            if has_target {
                state.last_repeatable = Some(Repeatable::Key(Action::BeginDelete));
                state.pending_delete = true;
                state.clear_notice();
                state.dirty = true;
                // Counted in the background; the prompt shows it once known.
                let targets = deletion::targets(state);
                deletion::count_for_prompt(state, targets);
            }
        }

        Action::ConfirmDelete => {
            if !state.pending_delete {
                return Ok(());
            }
            state.pending_delete = false;
            // What `dd` deletes, most specific first: a visual range is what the
            // user is looking at right now, then the marks, then the selection.
            let targets = deletion::targets(state);
            if matches!(state.mode, Mode::Visual { .. }) {
                state.mode = Mode::Navigation;
            } else if !state.marks.is_empty() {
                state.stats.mark_used(targets.iter().cloned());
            }
            // Runs on the worker pool: a large folder takes a while, and the
            // status bar shows how far it has got.
            let mode = configured_delete_mode(state);
            deletion::start(state, mode, targets);
        }

        Action::CancelDelete => {
            state.pending_delete = false;
            state.clear_notice();
            state.dirty = true;
        }

        Action::ToggleMark => {
            if let Some(entry) = state.selected_entry().cloned() {
                state.marks.toggle(&entry.path);
                state.dirty = true;
            }
        }

        Action::ClearMarks if state.git_view.is_on() => {
            state.git_view.close();
            state.dirty = true;
        }

        Action::ClearMarks => clear_marks(state),

        Action::ToggleGitView => {
            state.git_view.toggle();
            state.dirty = true;
        }

        Action::SetAnchor => set_anchor_here(state),

        Action::EnterVisual => {
            if state.mode == Mode::Navigation {
                if let Some(entry) = state.selected_entry() {
                    state.mode = Mode::Visual {
                        anchor: entry.path.clone(),
                    };
                    state.dirty = true;
                }
            }
        }

        Action::CommitVisual(then) => {
            if matches!(state.mode, Mode::Visual { .. }) {
                let range = crate::app::marks::visual_paths(state);
                state.marks.extend(range);
                state.mode = Mode::Navigation;
                state.dirty = true;
            }
            if let Some(next) = then {
                apply(*next, state)?;
            }
        }

        Action::PasteMarks(kind) => {
            state.last_repeatable = Some(Repeatable::Key(Action::PasteMarks(kind)));
            paste_marks(state, kind);
        }

        Action::SetPendingNavKey(ch) => {
            state.pending_nav_key = Some(ch);
            state.dirty = true;
        }

        Action::RunExternal { .. } | Action::OpenInBackground { .. } => {
            // Neither is dispatched through apply(): the event loop in main.rs
            // takes them from `pending_external` and runs them itself. If one
            // reaches here, it's a caller bug; log and ignore.
            tracing::debug!("an external run reached apply() — should be handled by event loop");
        }

        Action::Quit | Action::Cancel => {
            // Handled by the event loop; nothing to do at the state level.
        }

        // ── OS open ───────────────────────────────────────────────────────────
        Action::OpenWithOs => {
            if let Some(entry) = state.selected_entry().cloned() {
                let argv = os_open::handler_argv(&entry.path);
                state.pending_external = Some(if os_open::runs_in_background() {
                    // The handler opens its own window: Trail keeps the screen.
                    Action::OpenInBackground {
                        argv,
                        cwd: state.cwd.clone(),
                        path: entry.path.clone(),
                        origin: announce::acting(state),
                    }
                } else {
                    // A Unix without a desktop: `xdg-open` may run a terminal
                    // program, so it gets the terminal, as `!` commands do.
                    Action::RunExternal {
                        argv,
                        cwd: state.cwd.clone(),
                        pause: shell_exec::ShellPause::Never,
                        label: None,
                        opens: Some(crate::summary::Opens::OsHandler(entry.path.clone())),
                        origin: announce::acting(state),
                    }
                });
                state.dirty = true;
            }
        }

        // ── Tab management (Phase 8) ──────────────────────────────────────────
        Action::NewTab => {
            state.open_tab(None)?;
            state.dirty = true;
        }

        Action::CloseTab => {
            if !state.close_tab()? {
                state.notify(LAST_TAB_HINT);
            }
            state.dirty = true;
        }

        Action::SwitchTabNext => {
            if state.tab_manager.is_single() {
                state.notify(SINGLE_TAB_HINT);
            } else {
                state.switch_tab_next()?;
            }
            state.dirty = true;
        }

        Action::SwitchTabPrev => {
            if state.tab_manager.is_single() {
                state.notify(SINGLE_TAB_HINT);
            } else {
                state.switch_tab_prev()?;
            }
            state.dirty = true;
        }

        Action::ToggleTabPanel => {
            match state.mode {
                Mode::Tabs { .. } => state.mode = Mode::Navigation,
                Mode::Navigation => {
                    let maximized = state.terminal.is_visible() && state.terminal.is_maximized();
                    if maximized || state.file_area_rows < crate::ui::TAB_PANEL_MIN_ROWS {
                        state.notify(NO_ROOM_FOR_TAB_PANEL);
                    } else {
                        state.mode = Mode::Tabs {
                            selected: state.tab_manager.active,
                            offset: 0,
                        };
                    }
                }
                _ => {}
            }
            state.dirty = true;
        }

        Action::TabPanelDown => {
            let last = state.tab_manager.len() - 1;
            move_tab_selector(state, |selected| (selected + 1).min(last));
        }

        Action::TabPanelUp => move_tab_selector(state, |selected| selected.saturating_sub(1)),

        Action::TabPanelTop => move_tab_selector(state, |_| 0),

        Action::TabPanelBottom => {
            let last = state.tab_manager.len() - 1;
            move_tab_selector(state, |_| last);
        }

        Action::TabPanelEnter => {
            if let Mode::Tabs { selected, .. } = state.mode {
                state.mode = Mode::Navigation;
                state.dirty = true;
                state.switch_tab_to(selected)?;
            }
        }
    }
    Ok(())
}

/// Moves the tab panel's selector to where `to` says, given where it is.
fn move_tab_selector(state: &mut AppState, to: impl FnOnce(usize) -> usize) {
    if let Mode::Tabs { selected, .. } = &mut state.mode {
        *selected = to(*selected);
        state.dirty = true;
    }
}

/// Parses and runs one command line exactly as typed — `:` commands without
/// their `:`, shell commands with their `!`. Shared by `Enter` in Command Mode
/// and by `@`, so a repeated command cannot behave differently from the
/// original.
///
/// # Errors
///
/// Returns [`StateError`] if the command's own action fails that way; a parse
/// error is reported in the status bar instead.
fn run_command_line(state: &mut AppState, line: &str) -> Result<(), StateError> {
    let (text, is_shell) = match line.strip_prefix('!') {
        Some(rest) => (rest, true),
        None => (line, false),
    };
    state.stats.commands += 1;
    match crate::input::command_parser::parse(text, is_shell) {
        Ok(cmd) => {
            state.clear_notice();
            let counted_before = state.stats.failed_commands;
            let result = apply(Action::ExecuteCommand(cmd), state);
            // A command that fails says so in the status bar before returning;
            // a `!` command's result and a copy's come back later and are
            // counted there. A copy that finished inline, as it does without a
            // worker channel, has counted itself already.
            let reported_failure = state
                .notice
                .as_ref()
                .is_some_and(|notice| notice.level == crate::app::state::NoticeLevel::Error);
            if (result.is_err() || reported_failure)
                && state.stats.failed_commands == counted_before
            {
                state.stats.failed_commands += 1;
            }
            result
        }
        Err(e) => {
            state.stats.failed_commands += 1;
            state.set_error(e.to_string());
            Ok(())
        }
    }
}

/// Expands an `@name` destination through the bookmark store, or returns
/// `dest` unchanged when it does not start with `@`.
///
/// `@docs` is the bookmark's directory and `@docs\next\route` a route under it.
/// An unknown name is an error, reported here — never a folder literally named
/// `@docs`, which is reached as `.\@docs` instead. Returns `None` after
/// reporting.
fn expand_destination(state: &mut AppState, kind: TransferKind, dest: &str) -> Option<PathBuf> {
    match state.expand_bookmark(dest) {
        Ok(path) => Some(path),
        Err(name) => {
            state.set_error(format!(
                "{}: no bookmark named '{name}' — :bookmark {name} makes one",
                transfer_verb(kind)
            ));
            None
        }
    }
}

/// Saves this session's `:set` changes into the config file (`:config write`).
///
/// Into the file this session loaded; with none, into `trail.toml` in the
/// config directory, which is then remembered so the next start loads it —
/// a written setting that the next start ignored would be worse than none.
fn write_config(state: &mut AppState) {
    if state.settings.changes().is_empty() {
        state.notify("nothing to write — no :set changes this session");
        return;
    }
    let changes = state.settings.changes().to_vec();
    match save_settings(state, &changes) {
        Ok(path) => {
            state.settings.clear();
            state.notify(format!(
                "wrote {} setting(s) to {}",
                changes.len(),
                crate::pathfmt::display(&path)
            ));
        }
        Err(e) => state.set_error(format!("config: {e}")),
    }
}

/// Writes `changes`, as `(section.key, value)`, into the config file, and
/// returns which file that was.
///
/// # Errors
///
/// Returns what went wrong, for the status bar.
pub(crate) fn save_settings(
    state: &mut AppState,
    changes: &[(String, String)],
) -> Result<PathBuf, String> {
    use crate::config::persist;

    let config_dir = crate::paths::config_dir();
    let path = persist::target_file(state.settings.file.as_deref(), config_dir.as_deref())
        .ok_or("no config file loaded, and no config directory to create one in")?;
    persist::write_settings(&path, changes).map_err(|e| e.to_string())?;
    if state.settings.file.is_none() {
        if let Some(state_file) = state.settings.remember_in.clone() {
            crate::config::last_used::remember(&state_file, &path).map_err(|e| {
                format!(
                    "wrote {}, but could not remember it for next time: {e}",
                    crate::pathfmt::display(&path)
                )
            })?;
        }
        state.settings.file = Some(path.clone());
    }
    Ok(path)
}

/// Unmarks everything, saying how many marks went. Silent when there were
/// none, because `Esc` reaches here on every press in Navigation Mode.
fn clear_marks(state: &mut AppState) {
    let count = state.marks.clear();
    if count > 0 {
        state.notify(format!("{count} unmarked"));
    }
}

/// Copies or moves every marked entry into `cwd`, under its own name.
///
/// Marks that have vanished since they were made go into the job anyway, so
/// the report counts them and [`transfer::finish`] drops them from the set.
fn paste_marks(state: &mut AppState, kind: TransferKind) {
    if state.marks.is_empty() {
        state.notify(NOTHING_MARKED_HINT);
        return;
    }
    let cwd = state.cwd.clone();
    let marked: Vec<PathBuf> = state.marks.paths().cloned().collect();
    state.stats.mark_used(marked.iter().cloned());
    let items = marked
        .iter()
        .map(|source| TransferItem {
            source: source.clone(),
            dest: cwd.join(source.file_name().unwrap_or_default()),
        })
        .collect();
    let origin = announce::acting(state);
    transfer::start(state, kind, "paste", origin, items);
}

/// Makes the current folder the anchor, and says so.
fn set_anchor_here(state: &mut AppState) {
    let here = state.cwd.clone();
    crate::app::anchor::set(state, Some(here.clone()));
    if here == state.launch_dir {
        state.notify("anchor: the folder Trail started in — yr is relative to it");
    } else {
        state.notify(format!(
            "anchor: {} — yr is relative to it",
            crate::pathfmt::display(&here)
        ));
    }
}

/// Edits the Search Mode query and its cursor with `edit`, re-running the
/// filter when the query changed. Outside Search Mode it does nothing. The
/// cursor `edit` sees is on a character boundary, and the one it leaves is
/// put back on one, so a bad edit cannot make a later `insert` panic.
fn edit_search(state: &mut AppState, edit: impl FnOnce(&mut String, &mut usize)) {
    let Mode::Search { query, cursor, .. } = &state.mode else {
        return;
    };
    let mut query = query.clone();
    let mut at = boundary_at_or_before(&query, *cursor);
    let before = query.clone();
    edit(&mut query, &mut at);
    let at = boundary_at_or_before(&query, at);
    if query != before {
        state.apply_filter(query);
    }
    if let Mode::Search { cursor, .. } = &mut state.mode {
        *cursor = at;
    }
    state.dirty = true;
}

/// `at`, or the nearest character boundary before it, within `text`.
fn boundary_at_or_before(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Shown when `Ctrl-v` is pressed before anything has been yanked.
const NOTHING_YANKED_HINT: &str = "nothing yanked yet — ya, yr, yn or yc copies";

/// Shown when a paste is asked for with nothing marked.
const NOTHING_MARKED_HINT: &str = "nothing is marked — Space marks the selection";

/// The verb a transfer is reported under: `cp` or `mv`.
fn transfer_verb(kind: TransferKind) -> &'static str {
    match kind {
        TransferKind::Copy => "cp",
        TransferKind::Move => "mv",
    }
}

/// Starts a `:cp`/`:mv` of the selected entry to `dest`.
///
/// Only the destination is resolved here; the copy or move itself runs in the
/// background (see [`transfer`]) and reports when it is done.
fn transfer_selection(state: &mut AppState, kind: TransferKind, dest: &str) {
    let Some(dest) = expand_destination(state, kind, dest) else {
        return;
    };
    if !state.marks.is_empty() {
        transfer_marks(state, kind, &dest);
        return;
    }
    let Some(entry) = state.selected_entry().cloned() else {
        return;
    };
    let target = fs_ops::resolve_target(&entry.path, &dest, &state.cwd);
    let origin = announce::acting(state);
    transfer::start(
        state,
        kind,
        transfer_verb(kind),
        origin,
        vec![TransferItem {
            source: entry.path,
            dest: target,
        }],
    );
}

/// Starts a `:cp`/`:mv` of every marked entry to `dest`.
///
/// One mark behaves exactly like the selection would: `dest` may be a new
/// name. Several need `dest` to be an existing directory, for the same reason
/// a pattern does — several entries cannot all become one path.
fn transfer_marks(state: &mut AppState, kind: TransferKind, dest: &Path) {
    let verb = transfer_verb(kind);
    let marked: Vec<PathBuf> = state.marks.paths().cloned().collect();
    if marked.len() > 1 && !fs_ops::resolve_dest(dest, &state.cwd).is_dir() {
        state.set_error(format!(
            "{verb}: '{}' is not a directory, and {} entries are marked",
            crate::pathfmt::display(dest),
            marked.len()
        ));
        return;
    }
    state.stats.mark_used(marked.iter().cloned());
    let items = marked
        .into_iter()
        .map(|source| TransferItem {
            dest: fs_ops::resolve_target(&source, dest, &state.cwd),
            source,
        })
        .collect();
    let origin = announce::acting(state);
    transfer::start(state, kind, verb, origin, items);
}

/// Starts a `:cp`/`:mv` of every entry in `cwd` matching `pattern`.
///
/// `dest` must be an existing directory: a pattern names several files, and
/// several files cannot be moved onto one path. Checking it first is what stops
/// `:mv *.md notes.md` from copying each match over the last.
///
/// A failure part-way through does not undo what already succeeded -- there is
/// no transaction to roll back to -- so the report says what became of each.
fn transfer_matches(state: &mut AppState, kind: TransferKind, pattern: &str, dest: &str) {
    let verb = transfer_verb(kind);
    let cwd = state.cwd.clone();
    let Some(dest_expanded) = expand_destination(state, kind, dest) else {
        return;
    };

    let matches = match fs_ops::matching_entries(&cwd, pattern) {
        Ok(matches) => matches,
        Err(e) => {
            state.set_error(format!("{verb}: {e}"));
            return;
        }
    };
    if matches.is_empty() {
        state.set_error(format!("{verb}: nothing matches '{pattern}'"));
        return;
    }

    let dest_path = fs_ops::resolve_dest(&dest_expanded, &cwd);
    if !dest_path.is_dir() {
        state.set_error(format!(
            "{verb}: '{dest}' is not a directory, and '{pattern}' matches {} entries",
            matches.len()
        ));
        return;
    }

    let items = matches
        .into_iter()
        .map(|source| TransferItem {
            dest: dest_path.join(source.file_name().unwrap_or_default()),
            source,
        })
        .collect();
    let origin = announce::acting(state);
    transfer::start(state, kind, verb, origin, items);
}

/// Where `dd` sends an entry, from `[general] delete_mode`.
///
/// An unparseable value cannot normally reach here -- it is rejected at load and
/// by `:set` -- so the fallback is the recoverable option: a config Trail cannot
/// read must not be the reason a file cannot be got back.
/// Applies `change` to the active tab's sort settings, re-orders the listing,
/// and says what the new order is.
///
/// Every sort binding and `:sort` go through here so that the notice, the
/// re-sort and the per-tab bookkeeping cannot be done by one caller and
/// forgotten by the next. The settings are read back from `state.sort` rather
/// than from the config, because they are per tab: the config only ever seeded
/// the first one.
fn apply_sort(state: &mut AppState, change: impl FnOnce(&mut crate::app::sort::SortSettings)) {
    let mut settings = state.sort;
    change(&mut settings);
    state.set_sort(settings);
    state.notify(settings.describe());
}

fn configured_delete_mode(state: &AppState) -> fs_ops::DeleteMode {
    fs_ops::DeleteMode::parse(&state.config.general.delete_mode)
        .unwrap_or(fs_ops::DeleteMode::Trash)
}

/// The pause policy for a command whose output the user is expecting to read.
///
/// An unparseable value cannot normally reach here -- `TrailConfig::validate`
/// rejects one at load and `:set` rejects one at runtime -- so falling back to
/// waiting is the conservative answer for a config that somehow got past both:
/// output kept is recoverable, output erased is not.
pub(crate) fn configured_pause(state: &AppState) -> shell_exec::ShellPause {
    shell_exec::ShellPause::parse(&state.config.general.shell_pause)
        .unwrap_or(shell_exec::ShellPause::Always)
}

/// Shown when a tab switch is asked for and there is nothing to switch to.
///
/// Switching used to be a silent no-op here, which is indistinguishable from a
/// binding that is not working — and was reported as exactly that.
const SINGLE_TAB_HINT: &str = "only one tab open — Ctrl-t opens another";

/// Shown when `t` is pressed with too few rows to draw the tab panel in.
const NO_ROOM_FOR_TAB_PANEL: &str = "no room for the tab panel";

/// Shown when the last remaining tab is asked to close.
const LAST_TAB_HINT: &str = "the last tab stays open — q quits Trail";

/// Records the outcome of a yank operation in `state`.
///
/// `text` is the already-computed string to yank — a path from one of the
/// `*_text` functions in [`clipboard`], or an entry's content from
/// `clipboard::content_text`. On success the string is stored in
/// `AppState::last_yank` **whether or not** the OS clipboard accepted it: the
/// text was computed correctly, and only the hand-off to the OS can fail. That
/// keeps the status bar honest on machines with no reachable clipboard
/// (headless servers, bare TTYs) while still reporting the failure, rather
/// than silently doing nothing.
pub(crate) fn record_yank(state: &mut AppState, text: Result<String, clipboard::ClipboardError>) {
    match text {
        Ok(s) => {
            use clipboard_route::{ClipboardMode, Landed};
            // validate() and `:set` reject anything else, so this is the default.
            let mode = ClipboardMode::parse(&state.config.general.clipboard)
                .unwrap_or(ClipboardMode::Auto);
            let mut landed = None;
            state.system_clipboard = Some(false);
            if mode == ClipboardMode::Auto {
                match clipboard::set_clipboard(&s) {
                    Ok(()) => {
                        state.system_clipboard = Some(true);
                        landed = Some(Landed::System);
                    }
                    Err(e) => {
                        // Not an error any more: the yank goes elsewhere.
                        tracing::info!("no system clipboard, trying the terminal's: {e}");
                    }
                }
            }
            let term = std::env::var("TERM").ok();
            let landed = landed.unwrap_or_else(|| {
                if mode != ClipboardMode::Trail && clipboard_route::fits_osc52(&s, term.as_deref())
                {
                    state.pending_osc52 = Some(clipboard_route::osc52(&s));
                    Landed::Terminal
                } else {
                    Landed::TrailOnly
                }
            });
            // Summarized here rather than in the status bar: a `yc` of a whole
            // file must not put the file in a one-line widget, and the notice
            // is the thing that gets logged.
            state.notify(landed.notice(&clipboard::summarize(&s)));
            state.last_yank = Some(s);
        }
        Err(e) => {
            state.set_error(format!("yank: {e}"));
        }
    }
    state.dirty = true;
}

/// Changes a setting for this session and rebuilds whatever was built from it.
///
/// Does not remember the change for `:config write`: that is for `:set`, which
/// the user typed, and not for a plugin's `trail.set_config`.
///
/// # Errors
///
/// Returns why the key or the value was refused.
pub(crate) fn change_setting(state: &mut AppState, key: &str, value: &str) -> Result<(), String> {
    state
        .config
        .set_value(key, value)
        .map_err(|e| e.to_string())?;
    // `preview.*` keys feed process-wide graphics state rather than being read
    // out of the config at render time, so it has to be rebuilt here. Cheap,
    // and applies to the next preview.
    if key.contains("image_") {
        crate::preview::graphics::configure(
            &state.config.preview.image_protocol,
            (
                state.config.preview.image_cell_width,
                state.config.preview.image_cell_height,
            ),
        );
    }
    // The sort keys decide the order the listing was *built* in, so setting one
    // has no effect until something re-sorts — without this, `:set sort_by size`
    // would appear to do nothing until the next navigation. `entry_details`
    // needs no such rebuild: the renderer reads it every frame.
    if matches!(
        key,
        "navigation.sort_by"
            | "sort_by"
            | "navigation.sort_reverse"
            | "sort_reverse"
            | "navigation.dirs_first"
            | "dirs_first"
    ) {
        state.set_sort(state.config.navigation.sort_settings());
    }
    // The budget lives on the engine, not in the config it came from, so it has
    // to be handed over or `:set` does nothing.
    if matches!(key, "plugins.budget_ms" | "budget_ms") {
        let budget = std::time::Duration::from_millis(state.config.plugins.budget_ms);
        if let Some(engine) = state.plugin_engine.as_mut() {
            engine.set_budget(budget);
        }
    }
    state.dirty = true;
    Ok(())
}

/// Runs a plugin's action and reports what it returned.
fn run_plugin_action(state: &mut AppState, name: &str, arg: &str) {
    use crate::plugin::ActionOutcome;
    let outcome = match &state.plugin_engine {
        Some(engine) => engine.fire_action(state, name, arg),
        None => ActionOutcome::NotFound,
    };
    // What the handler queued is applied by the event loop's plugin
    // settle once this returns; only its own verdict is reported here.
    match outcome {
        ActionOutcome::Done(None) => {}
        ActionOutcome::Done(Some(message)) => state.notify(message),
        ActionOutcome::Failed(reason) => {
            state.set_error(format!("plugin {name}: {reason}"));
        }
        ActionOutcome::NotFound if state.plugin_engine.is_none() => {
            state.set_error(format!("plugin action '{name}' failed: no plugins loaded"));
        }
        ActionOutcome::NotFound => {
            state.set_error(format!("plugin action '{name}' not found"));
        }
    }
}

/// Executes a [`ParsedCommand`] against `state`, performing the corresponding
/// filesystem mutation (or surfacing a stub message for Phase-4+ commands).
fn execute_parsed_command(cmd: ParsedCommand, state: &mut AppState) -> Result<(), StateError> {
    let cwd = state.cwd.clone();

    match cmd {
        ParsedCommand::Mkdir(name) => match fs_ops::mkdir(&cwd, &name) {
            Ok(_) => {
                state.stats.created += 1;
                state.clear_notice();
                state.refresh()?;
            }
            Err(e) => {
                state.set_error(format!("mkdir: {e}"));
            }
        },

        ParsedCommand::Touch(name) => match fs_ops::touch(&cwd, &name) {
            Ok(_) => {
                state.stats.created += 1;
                state.clear_notice();
                state.refresh()?;
            }
            Err(e) => {
                state.set_error(format!("touch: {e}"));
            }
        },

        ParsedCommand::Rename(new_name) => {
            if let Some(entry) = state.selected_entry().cloned() {
                let is_dir = entry.path.is_dir();
                let name =
                    match rename_name::new_name(&new_name, &entry.file_name, is_dir, cfg!(windows))
                    {
                        Ok(name) => name,
                        Err(e) => {
                            state.set_error(format!("rename: {e}"));
                            return Ok(());
                        }
                    };
                match fs_ops::rename(&entry.path, &name) {
                    Ok(renamed) => {
                        state.stats.renamed += 1;
                        state.notify(format!("renamed to {name}"));
                        // The old path is gone, so a plain refresh would keep
                        // the row and land on whichever entry now sorts there.
                        state.refresh_onto(&renamed)?;
                    }
                    Err(e) => {
                        state.set_error(format!("rename: {e}"));
                    }
                }
            }
        }

        ParsedCommand::Mv(dest) => transfer_selection(state, TransferKind::Move, &dest),

        ParsedCommand::Cp(dest) => transfer_selection(state, TransferKind::Copy, &dest),

        ParsedCommand::MvMatching { pattern, dest } => {
            transfer_matches(state, TransferKind::Move, &pattern, &dest);
        }

        ParsedCommand::CpMatching { pattern, dest } => {
            transfer_matches(state, TransferKind::Copy, &pattern, &dest);
        }

        ParsedCommand::Git(subcmd) => {
            state.pending_external = Some(Action::RunExternal {
                argv: shell_exec::shell_argv(&state.config.general.shell, &format!("git {subcmd}")),
                cwd: state.cwd.clone(),
                pause: configured_pause(state),
                label: Some(format!(":git {subcmd}")),
                opens: None,
                origin: announce::acting(state),
            });
            state.dirty = true;
        }

        ParsedCommand::Sort { by, reverse } => {
            apply_sort(state, |s| {
                if let Some(by) = by {
                    s.by = by;
                }
                if reverse {
                    s.reverse = !s.reverse;
                }
            });
        }

        ParsedCommand::Set { key, value } => match change_setting(state, &key, &value) {
            Ok(()) => {
                state.settings.record(&key, &value);
                state.clear_notice();
            }
            Err(e) => {
                state.set_error(format!("set: {e}"));
            }
        },

        ParsedCommand::Shell(cmd_str) => {
            // Phase 6: run via shell_exec::run_external through the event loop.
            // Route through a shell interpreter so that builtins, pipelines,
            // quoted arguments, and variable expansions all work correctly.
            // Direct argv-split would fail for any non-trivial shell command.
            // Which interpreter is `[general] shell`'s call, not ours.
            if cmd_str.trim().is_empty() {
                state.set_error("!: empty command".to_owned());
            } else {
                state.pending_external = Some(Action::RunExternal {
                    argv: shell_exec::shell_argv(&state.config.general.shell, &cmd_str),
                    cwd: state.cwd.clone(),
                    pause: configured_pause(state),
                    label: Some(format!("!{cmd_str}")),
                    opens: None,
                    origin: announce::acting(state),
                });
                state.dirty = true;
            }
        }

        ParsedCommand::Bookmark(name) => {
            // Use the supplied name, or fall back to the cwd base-name.
            let bookmark_name = if name.is_empty() {
                state
                    .cwd
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("bookmark")
                    .to_owned()
            } else {
                name
            };
            match state.bookmark_add(bookmark_name.clone()) {
                Ok(()) => {
                    state.notify(format!("bookmark added: {bookmark_name}"));
                }
                Err(e) => {
                    state.set_error(format!("bookmark: {e}"));
                }
            }
        }

        ParsedCommand::Cd(arg) => cd::run(state, &arg)?,

        ParsedCommand::Messages => {
            if state.messages.is_empty() {
                state.notify("no messages yet this session");
            } else {
                state.messages_open = true;
                state.dirty = true;
            }
        }

        ParsedCommand::Anchor { reset: false } => set_anchor_here(state),

        ParsedCommand::Anchor { reset: true } => {
            crate::app::anchor::set(state, None);
            state.notify(format!(
                "anchor reset — yr is relative to {}",
                crate::pathfmt::display(&state.launch_dir)
            ));
        }

        ParsedCommand::Jump(name) => match state.bookmark_jump(&name) {
            Ok(true) => {
                state.clear_notice();
            }
            Ok(false) => {
                state.set_error(format!("bookmark '{name}' not found"));
            }
            Err(e) => {
                state.set_error(format!("jump: {e}"));
            }
        },

        ParsedCommand::Term(command) => crate::terminal::run_command(state, command),

        ParsedCommand::ConfigWrite => write_config(state),

        ParsedCommand::Unmark => {
            if state.marks.is_empty() {
                state.notify(NOTHING_MARKED_HINT);
            } else {
                clear_marks(state);
            }
        }

        ParsedCommand::Plugin { name, arg } => run_plugin_action(state, &name, &arg),
    }

    Ok(())
}

/// Whether `key` is `Ctrl-v`, which pastes Trail's clipboard into a text
/// field. AltGr (Ctrl+Alt on Windows) is text, never a paste.
pub fn is_paste_key(key: &crossterm::event::KeyEvent) -> bool {
    use crossterm::event::{KeyCode, KeyModifiers};
    matches!(key.code, KeyCode::Char('v' | 'V'))
        && key.modifiers.contains(KeyModifiers::CONTROL)
        && !crate::input::is_text_modifiers(key.modifiers)
}
