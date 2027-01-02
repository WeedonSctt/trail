# Trail — Upcoming Features

Assessed improvements, in the order they are worth doing. Each entry says what the
defect or gap actually is (with the code that proves it), the shape of the fix, and
what it costs.

Source: field notes kept while using Trail, triaged against the code on 2026-09-28 and
again on 2026-09-29. Items already shipped are recorded in [§6](#6-already-resolved)
rather than deleted, so a note that resurfaces can be checked against what was done
about it.

**First round (2026-09-28, items 1–12).** Ten of the twelve were built in the pass that
followed; each has a commit of its own, and the entries below are kept as the reasoning
behind them.

**Second round (2026-09-29, items 13–17).** Two were built and shipped in v1.8.0 — the
listing's sort order and its details column. Two are assessed and not yet started: the
scroll margin, which is a defect with a provable cause (since shipped in v1.9.0), and the plugin API, which is a
scope decision rather than a fix. Item 17 was found while building the sort keys rather
than reported. A further note from this round turned out to be
[§5.2](#52-a-second-window-for-commands) resurfacing unchanged, and is recorded there
rather than re-triaged.

**Third round (2026-09-29, items 18–19).** Both are about what the frame tells you rather
than what it does: which build you are looking at, and where you are while you type a
command. Both shipped, in v1.8.2 and v1.8.3. They share a question — which surface carries standing
information — and §2.17 is where the answer has to be decided, because it revisits
[§2.8](#28-the-path-is-drawn-twice).

**Fourth round (2026-10-05, item 21).** A feature request rather than a defect: external
previewer tools per file type, switchable with a key. The design decisions were put to the
maintainer and answered before this entry was written; §2.19 records the answers alongside
the plan, and the release gate it carries is stricter than the others' — a branch, a manual
test by the maintainer, and performance budgets, before anything reaches `main`.

**Fifth round (2026-10-13 and 2026-10-18, items 22–25).** Four feature requests, all
about doing more with fewer keystrokes. The largest, item 22, is
[§5.3](#53-marking-entries-for-bulk-operations) resurfacing with the decision it was
waiting on: marks survive navigation, so you can select here and paste there. It also gains
a Vim-style visual mode for selecting ranges. The maintainer accepted the recommended
answers to §2.20's decisions, and on 2026-10-19 settled the rest: `Shift`-arrows keep
scrolling the preview (so the release stays MINOR), `Esc` clears the marks, `@` repeats
the last command, `@name` names a bookmark on the command line, and `U` returns from
jumps. Items 23–25 are smaller and independent. All of the round shipped in v1.11.0,
together with `:config write` (§5.1).

**Sixth round (2026-11-02, item 26).** A feature request to see the open tabs rather than
count them. First written down as a tab bar across the top. On 2026-11-03 the maintainer
replaced that with a panel you open with a key and pick a tab from, which costs no row until
it is asked for, so the objection of §2.6 and §2.17 no longer applies. §2.24 is the new shape.
Shipped in v1.14.0.

**Seventh round (2026-11-02, item 27).** The prompt after a `!` command says nothing about
the command. The design was settled with the maintainer before this entry was written, and
§2.25 records the answers. Shipped in v1.13.0.

**Eighth round (2026-11-13, items 28–29).** Two feature requests about what Trail reports.
Item 28 is a short summary printed to the shell when Trail exits; on 2026-11-13 the
maintainer chose its four levels and its fields, and §2.26 records them. Item 29 came up
while discussing it: copies and moves should show how much is left, not only how many
entries are done. Both shipped in v1.15.0.

**Ninth round (2026-12-21, items 30–40).** Field notes from several weeks, triaged against
v1.15.1. Seven bugs (30–36), whose causes an investigation pass traced in the code before
any fix was written (§2.28), and four feature requests (37–40), each settled with the
maintainer point by point (§2.29–§2.32). The bugs go first, in the order of the table.
Item 40 waits on the status bar's normal layout, which is discussed after the bugs.

Status values: **planned** (agreed, not started), **in progress**, **done** (shipped,
kept here for provenance), **deferred** (needs a decision or a terminal Trail cannot
test itself).

---

## 1. Rank

| # | Improvement | Fixes | Status |
|---|---|---|---|
| 1 | One notification channel, separate from errors | success reported as an error, sticky `yanked:`, errors missing from the log | **done** |
| 2 | Selection identity by path, not index | toggling hidden files moves the selection | **done** |
| 3 | Responsiveness: stop the per-frame clear and the per-preview rebuilds | the "flash" and the late reaction under load | **done** |
| 4 | Tab completion that actually cycles | only ever the first candidate | **done** |
| 5 | Command line with a cursor and room to read | blind mid-string editing, truncated messages | **done** |
| 6 | Active-tab indicator | no way to tell which tab is focused | **done** |
| 7 | Pause before returning from `!command` | command output wiped on exit | **done** — `[general] shell_pause` |
| 8 | One path on screen, not two | redundant path top and bottom | **done** |
| 9 | Recycle bin instead of permanent delete | `dd` is irreversible | **done** — `[general] delete_mode` |
| 10 | Globs for `:mv` and `:cp` | `:mv *.md` unsupported | **done** — patterns only; marking entries is still open, §5.3 |
| 11 | `:set` persistence | `:set` is session-only | **done** — v1.11.0, `:config write`; §5.1 |
| 12 | Run a command without leaving the view | wanted a second window | **done** — a built-in terminal panel, shipped in v1.10.0; spec in [`terminal_panel.md`](terminal_panel.md); §5.2 |
| 13 | Sort the listing by size, time or extension | no way to find the biggest or newest file | **done** — v1.8.0, `[navigation] sort_by` |
| 14 | Size and modification time in the listing | both visible only one file at a time, in the preview | **done** — v1.8.0, `[navigation] entry_details` |
| 15 | A scroll margin, so the selection leaves the last row | the selection is pinned to the bottom for the whole lower part of a listing | **done** — v1.9.0, `[navigation] scroll_margin` |
| 16 | A plugin API that can act, not just observe | a plugin can watch and log and do nothing else | **in progress** — built 2026-09-29, design choices approved 2026-11-03, replayed onto v1.15.1 as the `feat/plugins` branch 2026-12-14, awaiting the maintainer's test; §2.14 |
| 17 | `t` and `c` silently swallow the next keystroke | a named-key binding makes its first letter a prefix | **done** — v1.9.1; the pending-key indicator followed on 2026-10-19, §2.15 |
| 18 | An optional version indicator in the view | no way to tell which build a running session is | **done** — v1.8.2, `[general] show_version` |
| 19 | Keep the path on screen during Command Mode | the command line covers the only copy of it | **done** — v1.8.3, the nav panel's bottom border |
| 20 | `\` missing from a pasted path | AltGr characters dropped from the command line and search | **done** — v1.9.2, §2.18 |
| 21 | External previewer tools per file type, toggled with `P` | PDFs show only metadata; Markdown only as source; no way to use `pdftotext`, `glow`, `chafa`, `ffprobe` | **built, awaiting the maintainer's test** — on the `feat/external-previewers` branch since 2026-10-05, not yet on `main`; §2.19 |
| 22 | Marks that survive navigation, a visual mode, and copy / move here | no way to pick files in one place and paste them in another; `:mv`/`:cp` act on one entry or a pattern | **done** — v1.11.0; §2.20 |
| 23 | Repeat the last command with one key | re-running a `:` or `!` command means `:`, `↑`, `Enter` | **done** — v1.11.0, `@` (also repeats `dd`, `pp`, `pm`); §2.21 |
| 24 | Bookmarks as `:mv` / `:cp` destinations | `:mv` to a bookmarked place means typing its full path | **done** — v1.11.0, `@name`; §2.22 |
| 25 | Return from jumps with `U` | `u` steps back through every directory, not only through jumps | **done** — v1.11.0, `U`; §2.23 |
| 26 | A panel that lists the open tabs, toggled with `t` | `[2/3]` says how many tabs exist, not what is in them | **done** — v1.14.0, `t`; §2.24 |
| 27 | A result block after a `!` command, with `r` to run it again | `[trail] press Enter to return…` gives no result, and runs merge together on the screen | **done** — v1.13.0; §2.25 |
| 28 | A session summary printed when Trail exits | nothing says what a session did, or warns about what it left behind: busy shells, unused marks, a copy still running | **done** — v1.15.0, `[general] exit_summary`; §2.26 |
| 29 | A progress bar for copies and moves: files left, percentage, bytes | `copying 3/10` counts entries, so one large file looks frozen and there is no idea of how much is left | **done** — v1.15.0; §2.27 |
| 30 | `Ctrl` combinations stop working after a `!` command, on Windows | `Ctrl+.` arrives as `.`, until a new terminal tab is opened | **`Ctrl+F`/`Ctrl+B` shipped in v1.15.2**; `Ctrl+.` is WezTerm's bundled console layer, worked around by renaming its `conpty.dll` and `OpenConsole.exe`; §2.28.1 |
| 31 | The whole screen flashes around image previews | `.`, `R`, the terminal panel, the tab panel, switching tabs and sorting blank and redraw everything | **shipped in v1.15.2** — only the preview is erased; confirmed in WezTerm; §2.28.2 |
| 32 | A crash when the layout and the frame disagree on the terminal size | `index outside of buffer` on return from a `!` command | **shipped in v1.15.2** — confirmed in WezTerm; §2.28.3 |
| 33 | `:rename` leaves the cursor on the old row | the cursor may point at another file afterwards | **shipped in v1.15.2** — confirmed in WezTerm; §2.28.4 |
| 34 | A `!` command can blank the terminal tab title in WezTerm | the title does not come back | **resolved** — no longer seen once WezTerm's old console files were renamed (2026-12-23); §2.28.5 |
| 35 | A tiny image is drawn outside the preview panel | a few-pixel image lands in the bottom-right corner | **shipped in v1.19.5** — ConPTY places the image right only while the cursor is visible, so it is shown for the image; confirmed by the maintainer; §2.28.6, §2.34 |
| 36 | Preview lines shift sideways after a combining accent | text after `моло́ко́` is drawn in the wrong columns, into the left panel | **shipped in v1.19.0** — accents composed or dropped; not hand-tested; §2.28.7 |
| 37 | `:rename` keeps the extension unless a new one is given, with `\.` for a plain dot | renaming means retyping the extension | **shipped in v1.16.0** — confirmed by the maintainer; §2.29 |
| 38 | Deleting runs in the background, with progress and a clearer prompt | Trail freezes during a large delete, with no sign it is working | **shipped in v1.17.0** — confirmed by the maintainer; §2.30 |
| 39 | A clipboard inside Trail where there is no system clipboard | `ya`/`yn`/`yc` fail without a desktop | **shipped in v1.18.1** — confirmed by the maintainer; §2.31 |
| 40 | A git view in the status bar, toggled with `gi` | nothing says who last touched a file, when, or why | **shipped in v1.19.0** — tested by the maintainer; the bar showing one thing at a time is item 49; §2.32 |
| 41 | `Ctrl+C` in a `!` command also closes Trail | stopping a server run with `!` ends Trail with it | **shipped in v1.15.2** — §2.28.8 |
| 42 | Sixel stalls the file list on each move | moving through images in Windows Terminal hitches briefly | **shipped in v1.19.0** — encoded in the worker; confirmed in Windows Terminal; §2.33 |
| 43 | Sixel chosen by itself in Windows Terminal | images need `:set image_protocol sixel` there | **dropped** — the maintainer uses WezTerm, and `:set image_protocol sixel` covers Windows Terminal; §2.34 |
| 44 | `:anchor` makes the current folder the base for relative paths | `yr` is always relative to where Trail started | **shipped in v1.19.0** — per tab by default, `Ctrl+C` unaffected; tested by the maintainer; §2.35 |
| 45 | The preview jumps two rows past a wrapped line | scrolling moves a whole line, however many rows it takes | **shipped in v1.19.0** — not hand-tested; §2.36 |
| 46 | The status bar message disappears at the next key | a message is easy to lose before reading it | **shipped in v1.19.0** — tested by the maintainer; §2.37 |
| 47 | `:cd` goes to a typed or pasted path | a path in the clipboard has to be walked to by hand | **shipped in v1.19.0** — tested by the maintainer; `:cd -` switches between two folders, kept on purpose; §2.38 |
| 48 | Find a file anywhere below the current folder | finding a deep file means walking back up and running `!fzf`, whose pick Trail then ignores | **shipped in v1.19.0** — `/@…`; the typing freeze found in the test fixed before release; §2.39 |
| 49 | The status bar shows one thing at a time | with `gi` on, or a message or error showing, the search text and the mark count are hidden | **planned** — waits on a status bar redesign, as the maintainer asked (2026-12-23) |
| 50 | `gi` says `not a git repository` on a folder that is one | outside a repository, a selected folder that is a repository looks like it is not | **shipped in v1.19.1** — the selection's own lookup decides, and names its branch |
| 51 | `Tab` after `:cd` matches case | `:cd doc` + `Tab` misses `Documents` on Windows, where paths ignore case | **shipped in v1.19.2** — case ignored on Windows, as `:mv` patterns already did |
| 52 | The search box has no cursor | a typo in the middle of a search means erasing back to it | **shipped in v1.19.3** — `←`/`→`, `Home`/`End`, `Delete`; `→` at the end still confirms |
| 53 | Changes to the `:messages` list | flagged by the maintainer, low priority | **planned** — details to come from the maintainer |
| 54 | Programs stop taking `Enter` in a terminal tab where Trail has run | `nvim` and `python` (from `!`, from `o`, and later even from the shell in that tab) ignore `Enter`; tabs where Trail never ran are fine | **shipped in v1.19.4** — win32-input-mode left on; now switched off on hand-over and exit; confirmed by the maintainer; §2.40 |
| 55 | Trail flashes on every `o` | the shell's screen shows for an instant while the system opens the file or folder | **shipped in v1.19.8** — confirmed by the maintainer; the handler runs in the background; `decisions.md` D-605; §2.41 |
| 56 | A folder's date, in the details column and the `modified` sort, is not its newest file's | a folder can look old while a file inside it was just edited | **kept as designed** — it is the folder's own date, as Explorer and `ls` show it; decided by the maintainer 2026-12-31, explained in the user guide; `decisions.md` D-401; §2.42 |
| 57 | `gi` shows a different commit than `git log` | for a file changed on a merged branch, `gi` names the merge | **shipped in v1.19.8** — `gi` names the commit `git log -1 -- <path>` names; `decisions.md` D-101, D-502; §2.43 |
| 58 | Git integration: what it is and where it stops | the idea behind `gi` (git usable from inside Trail) grew feature by feature and was never written down | **settled 2026-12-31** — with item 59; git is the reference only in git features (D-101); when a tool earns a place: D-108; §2.44 |
| 59 | Separate Trail's navigation from its other features | not every feature is about navigation; some may have to leave the core and become plugins, to keep navigation the primary principle | **settled 2026-12-31** — navigation defined, features ranked, nothing moves to plugins; `decisions.md` D-104 to D-107; §2.44 |

---

## 2. The defects behind them

### 2.1 Success is reported as an error

`actions/mod.rs` sets `error_message` on the **success** branch of `:bookmark`, and the
status bar renders `error_message` as `Error: …` in the error colour. A bookmark that
saved correctly says `Error: bookmark added: name`. Success has no channel of its own,
so it borrows the failure one.

`last_yank` has the mirror problem: it is only ever assigned, never cleared, so one `ya`
keeps printing `yanked: …` in directories the user never yanked from.

And `state.error_message = Some(…)` never logs. Level counts across `src/` are 53
`debug!` against 6 `info!`, 1 `warn!` and 2 `error!`, while the subscriber's default
filter is INFO — so every failure the user sees is absent from `trail.log` unless
`RUST_LOG` is set.

**Fix.** One pair of helpers on `AppState` — `notify(msg)` and `set_error(msg)` — each
carrying a level and an expiry, each logging on the way through. The status bar renders
info in the normal colour and errors in the error colour, and a notice ages out instead
of pinning the section. Every current `error_message = Some(…)` site becomes one of the
two, which is what gets errors into the log in one pass.

### 2.2 Toggling hidden files moves the selection

`toggle_hidden` keeps the selection **index** and clamps it to the new count, but hidden
entries sort in among the visible ones, so index N addresses a different file afterwards.
`refresh()` has the same bug: a file created above the selection shifts it.

**Fix.** Resolve the selected entry's path before the listing changes and re-find it
after, falling back to a clamped index when it is gone. `selection_memory` is already
keyed by path, so the pattern exists in the codebase.

### 2.3 The flash, and the late reaction under load

Four independent causes, all in code rather than in the terminal:

1. `ui::render` calls `terminal.clear()` on **every** frame — a physical clear-screen and
   a full repaint of every cell, per keystroke. This is the flicker.
2. The highlight worker rebuilds `SyntaxSet::load_defaults_newlines()` and
   `ThemeSet::load_defaults()` **per preview**, i.e. once per row scrolled past.
3. `load_dir` opens every regular file and reads 8 KB of it to classify text vs binary,
   on the UI thread. 500 files is 500 opens per navigation.
4. Every `FsChanged` drops and recreates the `notify` watcher, re-lists the directory
   (cause 3 again) and respawns the git worker.

**Fix.** 2 and 3 and 4 are independent and safe: hoist the syntect sets into a
`OnceLock`, classify lazily off the UI thread, and re-subscribe the watcher only when the
watched directory actually changed.

Cause 1 is load-bearing and must go **last**: the per-frame clear is the mitigation for
the stray-character artifacts (§5.4), so the artifacts need their own fix first.
Preview text is currently rendered raw — the highlight worker trims only trailing
`\n`/`\r`, and `content_inspector` calls a file text as long as it has no NULs, so an ESC
or BEL byte in a "text" file goes straight to the terminal. Sanitizing control characters
where the preview is built removes the reason for the blanket clear; then ratatui's own
buffer diff can do its job and the flicker goes with it.

### 2.4 Tab completion never reaches the second candidate

`apply_completion` overwrites the buffer with the candidate, and the next `Tab` recomputes
candidates from that mutated buffer. `:m` + Tab becomes `mkdir ` — which contains a
space, so the second Tab takes the path branch, finds `mkdir` is not `mv`/`cp`, and
returns nothing. `mv` is unreachable. Paths behave the same way: after `mv foo.txt`, the
only candidate matching prefix `foo.txt` is itself. `TabState::advance` is correct; it is
simply never given the same list twice.

**Fix.** Keep the prefix that opened the cycle in `TabState` and compute candidates from
it until a non-Tab keystroke resets it.

### 2.5 The command line is one line, 30 % wide, with no cursor

`frame.set_cursor_position` is called nowhere. Command mode tracks a byte offset and
`Left`/`Right`/`Home`/`End`/`Delete` all move it, so editing mid-string is blind. The same
30 % centre section holds error messages, so a long parse error is cut mid-word with no
ellipsis, and a long `:mv` is invisible past the cut.

**Fix.** These are one job. Give Command mode the full bar width, scroll the buffer
horizontally around the cursor, and place a real cursor with `set_cursor_position`
(shown only in Command mode). Errors get the room in the same change, with an ellipsis
when they still do not fit.

### 2.6 No active-tab indicator

Nothing under `src/ui/` mentions tabs. `TabManager::is_single` is documented as the thing
"the UI uses to decide whether to render the tab bar"; nothing calls it. Shift-Tab
reaching `switch_tab_prev` is therefore invisible, and a no-op with one tab open.

**Fix.** A `[2/3]` badge in the status bar's left section — no row lost, no layout
change. A full tab bar can follow if tabs get heavier use; it costs a screen row.

### 2.7 Command output is wiped before it can be read

`run_external` re-enters raw mode and the alternate screen immediately after
`child.wait()`, so `!ls` paints its output and erases it in the same breath.

**Fix.** Pause between the wait and the restore, while the terminal is still in cooked
mode with the alternate screen inactive — writing a prompt there is legal, which it would
not be a moment later. The design point is that the same path opens the editor, where a
pause would be a nuisance: `Action::RunExternal` needs a `pause_after` flag, true for `!`
and `:git`, false for editor and OS-open. Behaviour belongs in
`[general] shell_pause = "always" | "on_error" | "never"`.

### 2.8 The path is drawn twice

The nav panel puts the full `cwd` in its border title and the status bar prints it again
bottom-left.

**Fix.** Title shows the directory's own name; the status bar keeps the full path. It
recovers title width rather than a screen row — the border is drawn either way.

### 2.9 Delete is irreversible

`fs_ops::delete` is `remove_file` / `remove_dir_all` after a single `y`, and on a
directory it is recursive.

**Fix.** The `trash` crate, not a hand-rolled folder: a home-made bin has to solve name
collisions, cross-device moves, growth and a purge policy, and the platform recycle bin
has already solved all four. `[general] delete_mode = "trash" | "permanent"`, defaulting
to `trash`. New dependency, so it needs a Decision Log entry.

### 2.10 `:mv` takes no glob

`:mv` treats everything after the verb as one destination string, and `fs_ops::mv` acts
on the single selected entry, so `:mv *.md docs/` resolves a destination literally named
`*.md docs/`. Related: `mv` uses `fs::rename`, which fails across drives on Windows.

**Fix.** Expand a pattern against `cwd` and apply the move to each match, requiring the
destination to be a directory when more than one file matches, and reporting the count
through the notification channel. The deeper feature — marking entries with `Space` and
letting `:mv`/`:cp`/`dd` act on the mark set — is the file-manager-idiomatic answer and
would make globs optional sugar; it is a larger change and is not in this pass.

### 2.11 One sort order, and it was the only one

`load_dir` sorted directories-first then name, case-insensitive, in a closure written
inline — the only entry sort in the codebase. There was no way to ask which file in a
directory was the biggest or which had changed most recently, which is most of what a
downloads folder or a build output directory is browsed *for*.

The cost turned out to be close to zero, which is what settled it. `Entry::from_dir_entry`
already calls `de.metadata().ok()` for every entry, unconditionally, because the kind
(file / dir / symlink) has to come from somewhere — so size and mtime were already in
hand. Sorting by them adds no syscall, which is why a re-sort can happen on the UI thread
without touching invariant 1.

**Fix, shipped in v1.8.0.** `src/app/sort.rs` owns `SortBy`, `SortSettings` and
`sort_entries`; `[navigation] sort_by`, `sort_reverse` and `dirs_first` configure it;
`:sort` and the `sn`/`ss`/`st`/`se`/`sr`/`sd` bindings change it at runtime. Held **per
tab**, on `TabState`, so a downloads tab in `st` does not re-sort the source tree in the
tab beside it.

Three traps were worth the time they took to find:

- `FilterState::matches` holds **indices** into `entries`. A re-sort that did not re-run
  the filter would leave every index naming a different file — silently, and only while a
  search was active. `set_sort` re-applies the filter rather than re-indexing it.
- The selection is an index too, so it is resolved to a path and looked up again after the
  re-sort. This is §2.2's bug in a new place; the fix is §2.2's `restore_selection`.
- `[navigation] sort_by` feeds the listing as it is *built*, not at render time, so the
  `set_value` caller in `actions/mod.rs` has to re-sort. Without it `:set sort_by size`
  appears to do nothing until the next navigation — exactly the failure `CLAUDE.md` §5
  warns about.

### 2.12 Size and modification time, one file at a time

Both were already displayed — in the preview pane, for the selected entry only. Comparing
four files meant selecting each in turn and remembering the last three.

The blocker was never the data, it was the width. The nav panel is 40% of the screen: 28
usable columns on an 80-column terminal, after the border and the `"> "` highlight symbol.
A size is 9 of those and a full timestamp 16, so `both` wants 26 of 28 and would leave two
columns of file name.

**Fix, shipped in v1.8.0.** `[navigation] entry_details = none | size | modified | both`,
defaulting to `none` so the release changes nothing for anyone who does not ask. The
column is budgeted rather than assumed: `EntryDetails::fit` degrades `both` to a bare date
before it degrades to nothing, and stands down entirely rather than leave a name fewer
than 12 columns. A directory shows `—` rather than `metadata.len()`, which describes its
directory record and not its contents. Formatting moved to `src/metafmt.rs`, shared with
the binary and image previews so the same file cannot be described two ways.

Known limitation, stated in the code: padding counts `char`s, not display width, so a name
containing double-width characters leaves that one row's column a little ragged. Fixing it
means taking `unicode-width` as a direct dependency; the same trade-off is already
documented in `status_bar::draw_command_line`, and it is not worth a dependency yet.

### 2.13 The selection is pinned to the last row

> "When navigating in the same directory the selection is ALWAYS at the bottom. When it's
> already at the bottom, the selector keeps being at the bottom, even if I scroll up."

Provable, and the cause is two lines. `nav_panel::draw` builds a **fresh**
`ListState::default()` on every frame and sets only `select(...)` — the offset is never
carried over, so it is `0` at the start of every render.

ratatui's `List` computes its window from that offset: it fills forward from `offset` for
as many rows as fit, and then, while `selected >= last_visible`, scrolls down one row at a
time until the selection is on screen. Starting from `0`, the cheapest window that
contains selection *N* always ends at *N* — so for every selection index at or past the
viewport height, the selection renders on the **bottom row**. Moving up from index 40 to
39 re-runs the same arithmetic and lands on the bottom row again, which is precisely the
report: the list scrolls under a selection that never moves.

It stops only once the index falls below the viewport height, which is why the top of a
listing behaves normally and the rest does not.

**Fix.** Two parts, and they have to go together:

1. **Persist the offset.** It belongs on `TabState` next to `selected`, for the reason the
   preview's scroll lives on `PreviewSlot`: only the renderer knows the pane height, so
   the renderer records it and the movement actions clamp against it. A `ListState` rebuilt
   per frame can hold no scroll position by construction.
2. **A scroll margin.** Keep 2–3 rows between the selection and either edge, collapsing to
   zero within that distance of the true top or bottom of the list — so the selection
   reaches row 0 for the first entry and the last row for the last entry, and floats in
   between. This is vim's `scrolloff`; the note asks for exactly it.

Worth a `[navigation] scroll_margin` key, defaulting to 3, with 0 restoring today's
behaviour for anyone who prefers it. Both parts are on the UI thread and cost nothing;
the render tests can assert the selected row's position at a given viewport height, which
makes this one of the more testable items in this file.

**Shipped in v1.9.0**, with two departures from the plan above. The offset lives on
`AppState` rather than `TabState`, keyed by the directory it was computed in
(`src/app/scroll.rs`): comparing directories at render time catches navigation, tab
switches and tab closes without each of them having to reset it, and a directory without
a recorded offset centres its selection, which puts a remembered entry in context rather
than on an edge. And `0` does not restore the old behaviour — the old behaviour was the
bug. It means no margin: the selection may reach either edge, and stays where it is when
you reverse direction.

### 2.14 A plugin can observe and nothing else

> "for minor release, expand the trail API for plugins"

The current surface is four functions — `trail.on_select(fn)`, `trail.on_enter_dir(fn)`,
`trail.register_action(name, fn)`, `trail.log(msg)` — and the two hooks receive a path
string and return nothing. `fire_action` discards its callback's return value entirely.

So a plugin can be told where the user went and write a line to the log. It cannot read
the selection's size or kind, navigate anywhere, report a result to the status bar, read a
config key, register a preview provider, or tell Trail that an action failed. The engine's
own comment says the API is "intentionally minimal for v1 — resist expanding it until"
there is a reason; bookmarks, the one example plugin, works only because it was also built
as a core module.

**Fix.** Designed in full in [`plugin_api_plan.md`](plugin_api_plan.md), which settles the
shape: a plugin cannot be handed `&mut AppState` — the engine lives *in* it, so reaching
it borrows the whole struct — and so plugins request `Action`s onto a queue that is
drained after the hook returns, the same deferral `pending_external` already uses for
`RunExternal`. That makes the plugin write surface exactly the `Action` enum: a plugin can
do what a keybinding can do and nothing else.

The smallest set that makes a plugin able to do a job, in the order they are worth adding:

- **Read the world.** `trail.selection()` and `trail.cwd()` returning a table
  (`path`, `name`, `kind`, `size`, `modified`, `is_hidden`) rather than a bare string.
  Pure reads of state the UI thread already holds.
- **Report.** `trail.notify(msg)` and `trail.error(msg)` onto the notice channel built in
  §2.1, so a plugin action can say what it did in the place every other outcome is
  reported.
- **Act.** `trail.navigate(path)`, `trail.refresh()`, and letting a `register_action`
  handler return `false`/`nil` plus a message so a failure reaches the user instead of the
  debug log.
- **Read config.** `trail.config(key)` against the same key vocabulary `:set` uses, so a
  plugin can respect the user's theme and editor instead of hard-coding.

Each is additive, so this is MINOR. Two things need deciding before it is built, which is
why it is *planned* rather than started: whether a plugin may **mutate** the filesystem
(a `trail.move`/`trail.delete` pair is a much larger blast radius than everything above,
and the recycle-bin routing of §2.9 would have to apply to it), and whether hooks may run
anywhere but the UI thread — today they are called synchronously from it, so a slow hook
blocks rendering, which invariant 1 forbids for everything else. A plugin that does real
work will hit that ceiling, and moving hooks to the worker pool changes what the API can
promise about ordering.

**Decided 2026-11-03.** The maintainer left both questions to the agent. Both are answered
the way the `feat/plugins` branch already builds them, so the decisions cost no rework.

- **A plugin may change files, and there is no permission setting for it.** Plugins run in a
  full Lua with `io` and `os`, so `os.remove` works whatever Trail offers, and an `allow_fs`
  switch would limit Trail's own helpers while leaving the direct route open. Plugins are
  trusted code, loaded only when named in `[plugins] enabled`, the same model as Vim and
  Neovim, and the documentation says so on its first page. Trail adds `trail.command`, which
  goes through `fs_ops` and reports like any other command. There is no `trail.delete`, and a
  plugin cannot raise the delete confirmation. The cost, accepted: a plugin calling `os.remove`
  skips the recycle bin.
- **Hooks stay on the UI thread, stopped past `[plugins] budget_ms`** (default 50 ms). Slow
  work goes off the thread through `trail.spawn`. Hooks keep their ordering and their read
  access to the session, and the release stays MINOR, where moving hooks to the worker pool
  would make it MAJOR. The cost, accepted: the budget cannot interrupt one blocking call such
  as `os.execute("sleep 10")`, which still freezes the frame. That is an exception to
  invariant 1 that a plugin author has to choose, and it is documented rather than prevented.

**Status.** Built on `feat/plugin-api`, which forked from `main` at v1.9.1 and fell 114
commits behind. On 2026-12-14 its commits were replayed onto `main` at v1.15.1 as the
`feat/plugins` branch, which passes all five checks; the
old branch was deleted (last commit `53b9324`). It waits on the maintainer's test. Its
version of [`plugin_api_plan.md`](plugin_api_plan.md) records these answers and replaces the
one on `main`, which still lists them as open.

### 2.15 `t` and `c` swallow the next keystroke

Found while building §2.11's `s` prefix, and confirmed against the running
binary rather than by reading: pressing `t` or `c` in Navigation Mode returns
`SetPendingNavKey`, so Trail waits for a second key that can never complete a
sequence, and the keystroke after it is discarded.

`configured_nav_prefix` decides a character is a prefix like this:

```rust
binding.len() > ch.len_utf8() && binding.starts_with(ch)
```

which is right for `gg`, `ya` and `dd` and wrong for every **named-key**
binding. The shipped defaults include `tab`, `ctrl-r`, `ctrl-t`, `ctrl-w`,
`shift-tab`, `shift-home` and `shift-end` — so `t` is "the start of `tab`", `c`
is "the start of `ctrl-r`", and both become prefixes. A probe over the default
keymap returns:

```text
't' -> Some(SetPendingNavKey('t'))     # from "tab"
'c' -> Some(SetPendingNavKey('c'))     # from "ctrl-r" / "ctrl-t" / "ctrl-w"
's' -> Some(SetPendingNavKey('s'))     # from "shift-tab" before v1.8.0; now the sort prefix
'g' -> Some(SetPendingNavKey('g'))     # correct: "gg"
```

This predates v1.8.0 — `s` behaved the same way because of `shift-tab`, which is
why giving `s` a real meaning cost no keymap plumbing and broke nothing. What it
means today is that two ordinary letters are dead keys that also eat the letter
after them, with nothing on screen to say so.

**Fix.** A binding is a multi-key sequence only when it is a run of single
characters — i.e. it contains no `-` and is not one of the named keys
`key_to_config_string` can produce. Reject the named ones before the prefix test
rather than after. Cheap, and `keymap.rs` already has the list of names to
check against.

Worth pairing with the other half of the same gap: there is no visual sign that
a prefix is pending. Vim shows the partial sequence in the corner; Trail shows
nothing, so a swallowed keystroke and a genuine `g`-waiting-for-`g` look
identical. `state.pending_nav_key` is already on `AppState`, so the status bar
could render it in the space the tab indicator uses.

**Fixed in v1.9.1**, as described: `configured_nav_prefix` skips any binding
`is_named_key` recognises — a bare key name from `NAMED_KEYS`, or one prefixed with
`ctrl-` or `shift-` — before the prefix test. A unit test walks every key
`key_to_config_string` can name and asserts `is_named_key` accepts it, so a named key
added later cannot quietly reopen the bug. The pending-prefix indicator was not part of
the patch; it adds something to the frame rather than fixing it. It was built on
2026-10-19: the status bar shows `g…` after the mode badge while a sequence waits for its
second key.

### 2.16 No way to tell which build you are looking at

> "add an optional indicator to show the trail version inside the tool view. (it'd be
> like a dev option, available at the config toml)"

`trail --version` answers the question from outside, but a running session cannot be
asked: nothing under `src/ui/` mentions the version, so two Trail windows side by side are
indistinguishable however far apart their builds are.

That is not a hypothetical. During the v1.8.1 session the maintainer had four Trail
processes running **three different binaries** at once — 1.7.2, 1.8.0 and 1.8.1 — because
Windows will not let a running `trail.exe` be overwritten, so each upgrade renames the old
image aside and the open sessions keep it until they exit (see `CLAUDE.md` §8). Every one
of those windows looked identical. A window that did not have the sort badge was on an old
build, which is a diagnosis by absence, and only works while a feature is new.

**Cost: almost none.** `src/cli.rs` already declares `#[command(version)]`, which clap
fills from `CARGO_PKG_VERSION`, so the string is a compile-time constant already in the
binary. There is nothing to plumb, no state to hold and nothing to recompute per frame.

**Fix.** `[general] show_version = false`, a dev-facing diagnostic rather than chrome, so
the default leaves the frame exactly as it is.

Where it goes matters more than whether it exists, because the surfaces are full:

- The **status bar's right section** is 20% of the row and already overflows at 80
  columns — `  branch*  12 items ` is 20 characters in 16 columns. Adding to it pushes
  the entry count off.
- The **navigation panel's top border** now carries the directory name on the left and
  the sort badge on the right (v1.8.1).
- The **preview panel's top border** carries the selected file's name on the left and
  **nothing on the right**. Its bottom-right holds the scroll footer; its top-right is
  the one unoccupied surface in the frame.

So: `title_top` on the preview panel, right-aligned, in the dim status style — the same
call the scroll footer uses one border away. Costs no screen row and nothing at render
time.

Worth deciding at the same time: whether the indicator shows the version alone (`v1.8.1`)
or is a general diagnostics slot that could later carry a frame counter or the resolved
image protocol, which is the other thing that is invisible from inside and hard to
diagnose from outside (§5.4). If the second, name the key for the slot rather than for the
version.

### 2.17 The command line covers the only copy of the path

> "maybe the absolute path of trail may be shown on top, since the bottom part is undrew
> when the command mode is used"

Exactly right, and the code says why. `status_bar::draw` opens with:

```rust
if let Mode::Command { buffer, cursor, .. } = &state.mode {
    draw_command_line(frame, area, buffer, *cursor, styles.command);
    return;
}
```

Command Mode returns before the three sections are laid out, so the left section — which
is the only place the full `cwd` is drawn — is not rendered at all while a command is
being typed. The navigation panel's border still shows the directory's *name*, so the leaf
survives; the full path does not.

This is [§2.8](#28-the-path-is-drawn-twice) coming back around, and worth stating plainly
rather than treating as a new bug. §2.8 removed the path from the nav panel title because
it was drawn twice, leaving the status bar as the single copy. §2.5 then gave Command Mode
the whole status bar, because a `:mv` destination is longer than 30% of a terminal. Each
decision was right on its own; together they put the only copy of the path on the one
surface that Command Mode covers. The path is least visible exactly when a relative
destination is being typed against it.

**The fix is a choice about which surface carries standing information**, and it should be
made once rather than per-feature:

- **The navigation panel's bottom border.** Free today — `╰────╯` and nothing else — and
  Command Mode does not touch it, so the path survives. `title_bottom` with a right- or
  left-aligned `Line`, exactly as the preview panel's scroll footer already does. Costs no
  screen row. The trade-off is width: the nav panel is 40% of the screen against the
  status bar's 50%, so a deep path elides sooner. This is the recommendation.
- **A dedicated row at the top**, as the note suggests. Full width, always legible, and
  the only option that never elides. It costs a screen row permanently, which this project
  has refused twice — §2.6 chose a `[2/3]` badge over a tab bar, §2.8 chose to recover
  title width rather than a row. Refusing it a third time should be a decision, not a
  reflex, but the reasoning has not changed.
- **Re-split the status bar during Command Mode.** Cheapest to write and wrong: it undoes
  §2.5 and puts a long `:mv` back into a third of a row.

Whichever is chosen, the path should move rather than be duplicated — §2.8's point stands.
If it moves to the nav panel's bottom border, the status bar's left section is left with
the mode badge and the tab indicator, which frees room the right section currently does
not have (§2.16).

### 2.18 A pasted path loses every `\`

> "Every time i want to copy an absolute path with 'ya' in windows and i have to paste it
> in the command line, every single time i found the path is pasted without the '\'."

The clipboard was never the problem; `ya` copies the backslashes. The keystrokes drop them.
Without bracketed paste, the Windows console replays a paste as one key event per
character, and for each one it sets the modifiers the active layout would need to type
it. On Spanish (Latin America), `\` is AltGr plus the key left of `1`, and Windows reports
AltGr as Ctrl+Alt. Command Mode inserted a character only when Ctrl was **not** held, and
Search Mode only when neither Ctrl nor Alt was, so both threw away `\`, along with `@`,
`|`, `~` and anything else that layout puts behind AltGr. Typing `\` by hand failed the
same way.

**Fixed in v1.9.2.** `input::is_text_modifiers` treats Ctrl+Alt as text and a bare Ctrl or
Alt as a chord, and both typing modes use it. Command Mode still accepts Alt+char as text,
as it always did. Navigation Mode is unchanged: it binds keys, not text.

### 2.19 External previewer tools per file type

> "add an optional previewer tool for various type of files (pdf, png, jpg, md, etc.).
> this can be switchable from default in config (for each type of file) and live with a
> key that toggles the preview of the selected item."

**The gap.** The preview pane knows four kinds of thing: directories, images (by
extension, `preview/image.rs`), text (`workers/highlight.rs`) and binary metadata
(`preview/binary.rs`). A PDF is binary, so it gets size and timestamp and nothing about
its content; Markdown is text, so it gets highlighted source rather than a rendering; a
video gets the same metadata block as a PDF. Tools that do each of these well already
exist — `pdftotext`, `glow`, `chafa`, `ffprobe`, `7z l` — and the usual way a terminal
file manager reaches them (lf, yazi, ranger) is to run them and show their output in the
preview pane. On the maintainer's machine `pdftotext`, `bat` and `ffprobe` are installed;
`glow` and `chafa` are not.

This is not `o` (`open_with_os`), which hands the file to a GUI application and stays as
it is.

**Status.** All five steps of the order of work below, and the performance budgets, are
built on `feat/external-previewers` (7 commits, 2026-10-05). It waits on the maintainer's
manual pass, then has to be rebased onto `main`, which is 107 commits ahead as of
2026-12-14 and now includes the terminal panel ([`terminal_panel.md`](terminal_panel.md) §12).

#### Decisions

Put to the maintainer on 2026-10-05; these are settled, not open.

| Question | Answer |
|---|---|
| What the toggle key switches | **The whole file type, for the session.** `P` on one `.md` switches every `.md` until `P` again or quit |
| How a command is written | **Both forms.** A list runs directly; a string runs through `[general] shell` |
| What Trail ships with | **Commented examples only.** No rule is active until the user writes one |
| What a failed tool shows | **The error and the file's metadata**, since the preview did not load |
| The toggle key | **`P`** (Shift-p), leaving `p` free |
| Whether toggles survive a restart | **Session only**, the same as `:set` (§5.1) |
| How it ships | **Branch → maintainer tests → performance budgets pass → `main` → release** |

#### Configuration

One rule per tool, as an array of tables, so one image tool can cover several
extensions:

```toml
[[preview.tool]]
extensions = ["pdf"]
command    = ["pdftotext", "-l", "10", "-layout", "{path}", "-"]
default    = "external"          # external | builtin; omitted means external

[[preview.tool]]
extensions = ["png", "jpg", "jpeg", "webp"]
command    = ["chafa", "-f", "symbols", "--size", "{width}x{height}", "{path}"]
default    = "builtin"           # keep the inline image; P switches to chafa

[[preview.tool]]
extensions = ["md"]
command    = "glow -s dark -w $TRAIL_PREVIEW_WIDTH \"$TRAIL_PREVIEW_PATH\""

[preview]
external_timeout_ms = 3000       # 100..=60000
```

- **List form** is spawned directly, no shell. Placeholders `{path}`, `{width}`,
  `{height}` are substituted per argument, so a file name can never become a second
  argument or a second command. Any other `{…}` is a config error. A `.cmd`/`.bat` tool
  (npm shims) cannot be spawned without an interpreter and is written as
  `["cmd", "/C", "tool", …]`; the configuration guide says so.
- **String form** runs through `shell_exec::shell_argv`, i.e. the `[general] shell` the
  user already configured, so pipes work. Placeholders are **a config error** in the
  string form: substituting a file name into shell text is injection (a file called
  `x & del /s *.pdf`), and quoting rules differ between cmd, PowerShell and sh. The string
  reads the path from the environment instead — `TRAIL_PREVIEW_PATH`,
  `TRAIL_PREVIEW_WIDTH`, `TRAIL_PREVIEW_HEIGHT` — written `"$TRAIL_PREVIEW_PATH"` in sh
  and PowerShell, `"%TRAIL_PREVIEW_PATH%"` in cmd. Both forms get the variables.
- **Validation** (`TrailConfig::validate`): `deny_unknown_fields` on the rule; empty
  command rejected; an extension in two rules rejected; extensions lowercased and a
  leading `.` stripped; `default` is `external` or `builtin`.
- **Shipped default:** `tool = []`, with the four examples above commented out in
  `default.toml`. Trail never probes `PATH` — not at startup, not at config load — so
  startup is unaffected whether or not rules exist.
- **`:set`.** `preview.external_timeout_ms` gets a `set_value` arm like any key. The rule
  list cannot be expressed as `key value`, so `:set preview.tool…` returns an error naming
  `P` and the config file. This is a deliberate exception to the six-places rule in
  `CLAUDE.md` §5 and is stated in `configuration_guide.md`.
- **Overrides** (`config/mod.rs`): a user's `tool` list replaces the default list whole;
  rules are not merged by extension.

#### Architecture

**Provider contract.** `PreviewProvider::can_handle(&self, entry)` sees no state, so a
provider cannot know the config or the session's toggles. It becomes
`can_handle(&self, entry, ctx)` — a one-line change to each of the four existing
providers and their tests. `PreviewCtx` gains `external: Option<ExternalSpec>`: the
command for this entry, already resolved. Resolution — the rule for the extension, then
the session override, else the rule's `default` — is a pure function in the library
(`preview::external::resolve`), not in `main.rs`, so it is unit-testable;
`refresh_preview` calls it. The alternative, branching around the registry in
`refresh_preview`, would make this the one provider that is not registered, which is the
trap `CLAUDE.md` §5 names.

**`preview/external.rs`** — `ExternalProvider`, registered second (after
`DirectoryProvider`, before `ImageProvider`, so it can take images when asked to).
`can_handle` is `ctx.external.is_some()` for a file; `preview` always spawns and returns
`Deferred`. Nothing runs on the UI thread.

**`workers/external_preview.rs`** — `tokio::process::Command` (tokio's `full` feature
already includes `process`; no new dependency).

- *Isolated from the terminal:* stdin null, stdout and stderr piped — a child that
  inherited them would draw over the alternate screen (invariant 7) and read keystrokes.
  On Windows, `CREATE_NO_WINDOW` through the safe `creation_flags`, so no console flashes.
  Working directory is the file's parent.
- *Bounded:* stdout is read until `[preview] max_lines` lines or `text_sync_threshold_kb`
  bytes, then the child is killed — a `cat`-like tool on a 2 GB file costs the cap, not the
  file. `external_timeout_ms` kills a hung tool.
- *Cancelled when stale:* the generation guard already drops a late result, but not the
  process behind it; holding `j` through a folder of PDFs would leave one `pdftotext` per
  file running. `PreviewSlot` keeps the running task's `AbortHandle`, `refresh_preview`
  aborts it before starting the next, and the child is spawned `kill_on_drop(true)`, so
  aborting the task kills the process. A live-child counter in the worker exists for the
  performance test below.
- Results come back as `WorkerMsg::Preview` with the generation, through the existing
  `merge` guard — no new message type.

**`preview/ansi.rs`** — SGR escape sequences to styled spans: 16, 256 and 24-bit colour,
foreground and background, bold, dim, italic, underline, reverse, and their resets. Every
other sequence (cursor movement, clears, OSC titles, sixel/kitty image payloads) is
discarded, and what is left goes through `provider::sanitize`. Written in the crate
(~200 lines) rather than taking `ansi-to-tui`, whose releases each pin a `ratatui` major
— the two-ratatui trap in `CLAUDE.md` §9. Recorded in the Decision Log.

**`StyledSpan`** gains `bg: Option<Color>` and `modifiers: Modifier`. `chafa` draws almost
entirely with background colours; `glow` uses bold and italic. The highlight worker passes
`None` and empty, so its output is unchanged.

**New content variants.**
- `PreviewContent::External { lines, tool }` — drawn **without the line-number gutter**
  (numbering character art or rendered Markdown wrecks it), scrolls with `J`/`K` like
  text, clips long lines at the pane edge. `tool` (the program's file stem) is shown on
  the pane's top border — `─ pdftotext ─` — so it is always visible which preview is up.
- `PreviewContent::ExternalFailed { error, metadata }` — the failure answer: the error
  lines in the theme's `error` colour (`pdftotext: not found on PATH`, `timed out after
  3000 ms`, `exited with status 1` plus the first lines of stderr, or `produced no
  output`), a blank line, then the same metadata block `binary::build_binary_preview`
  gives today. `P` returns to the built-in preview.

**Pane size.** `{width}` needs the pane's width; the renderer records only
`viewport_height`. `PreviewSlot` gains `viewport_width`, written the same way, with
80×24 assumed before the first frame.

#### The toggle

`toggle_preview_tool = "P"` in `[keymap.navigation]` → `Action::TogglePreviewTool`. It
flips `AppState::preview_mode_overrides` (extension → mode) for the selected file's
extension, then re-previews in place keeping the scroll position, as `R` does. With no
rule for the extension it posts `no previewer configured for .xyz` on the notice channel
and changes nothing. Overrides are process-wide (not per tab) and are not saved.
`P` is a bare character, so the `NAMED_KEYS` trap does not apply; the existing keymap test
still runs over it.

#### Order of work

On a branch, `feat/external-previewers`, pushed after every commit so the work exists
somewhere other than this machine:

1. `[~] feat>` give preview spans a background colour and text modifiers — no visible
   change; render tests prove it.
2. `[+] feat>` ANSI SGR parser for external previewer output — unit tests only.
3. `[+] feat>` `[[preview.tool]]` rules and `external_timeout_ms` — the six places,
   commented examples, configuration guide.
4. `[+] feat>` external previewer provider and worker — the `can_handle` change, the
   worker with cancellation, both content variants, pane width, registration.
5. `[+] feat>` toggle a file type's previewer with `P` — keymap, border label,
   `user_guide.md`, `README.md` key table, `CHANGELOG.md`, the architecture doc's module
   tables, the Decision Log.

#### Tests

- *Parser:* each colour form, resets, discarded non-SGR sequences, CR and tab, a sequence
  cut off at end of input.
- *Config:* both command forms; rejection of an unknown field, empty command, duplicate
  extension, unknown placeholder, any placeholder in the string form; extension
  normalisation; `:set preview.tool…` refused; `:set preview.external_timeout_ms` bounded.
- *Resolution:* override beats `default`, `default` applies without one, `P` on an
  extension with no rule notifies and changes nothing.
- *Worker, against real processes* (`cmd /C type` on Windows, `cat` elsewhere): normal
  output, missing program, timeout, output past the line cap, non-zero exit with stderr,
  abort mid-run.
- *Merge:* a stale external result is dropped.
- *Render (`TestBackend`):* no gutter on `External`, the border label, error lines then
  metadata on `ExternalFailed`.

#### Performance budgets — the release gate

In `tests/integration/perf_external_preview.rs`, every test `#[ignore]`d and run with
`cargo test --release --test integration perf_external_preview:: -- --ignored`. Timing assertions are
flaky on shared CI runners, so they gate the release locally rather than CI.

| # | Measures | Budget |
|---|---|---|
| B1 | UI-thread cost of previewing an entry with an external rule (resolve + `preview_for`), median of 1000 | < 1 ms — it only spawns |
| B2 | Config load with 20 rules vs none | < 1 ms difference; zero processes spawned |
| B3 | 200 selection changes 10 ms apart, tool sleeps 5 s | ≤ 1 live child 500 ms after the last change |
| B4 | A tool printing 10 MB | read stops at the byte cap, child killed, result within 200 ms of the cap |
| B5 | ANSI parse of 2000 lines (~200 KB) of `bat --color=always` output | < 20 ms |
| B6 | One frame of a 2000-line `External` preview in `TestBackend` | < 2 ms — only the visible slice is drawn |

Then the maintainer's own pass, against a release build run beside the installed one
(`target\release\trail.exe --config <test config>`, which leaves `%LOCALAPPDATA%\trail`
untouched): hold `j` through a folder of 100+ PDFs with the `pdftotext` rule — the listing
keeps pace and Task Manager shows no more than one or two `pdftotext.exe`; `P` on a `.md`
and back; no console window flashes; a rule naming a missing program shows the error and
the metadata.

#### Shipping

After the maintainer's pass and B1–B6: rebase onto `main` if it has moved,
`merge --ff-only`, push, delete the branch locally and remotely (SHA printed first), then
the release sequence in `CLAUDE.md` §8 as the next minor version (first planned as
v1.10.0, a number the terminal panel took when it shipped first), including the post-release doc
update and the `trail.exe` replacement on this machine. Until then the branch stays open
on purpose, and is reported as such at the end of every session that touches it.

#### Cannot be verified here

`glow` and `chafa` output (not installed); how character-art images look in a given
terminal — related to the open image-terminal question in §5.4; whether a console window
still flashes on some Windows configuration only the maintainer's terminal shows.

### 2.20 Marks, visual mode, and copy / move here

> *"select an item and keep it selected while navigating … then navigate to another dir
> and 'copy here' or 'move here'"* — and *"a visual mode as vim, which adds support for
> SHIFT or other keybindings to select various items easily."*

This is [§5.3](#53-marking-entries-for-bulk-operations), and it answers the question §5.3
was waiting on: marks **survive navigation**, which is the whole point. Today
`ParsedCommand::Mv` / `Cp` act on `state.selected_entry()` alone
(`src/actions/mod.rs:819`), and the only way to act on several entries is a pattern, which
cannot cross directories.

#### The shape

1. **Mark.** `Space` toggles a mark on the selected entry and leaves the selection on it; a run
   is marked with visual mode (`v`). Marked rows carry a marker in the listing.
2. **Visual mode.** `v` sets an anchor at the cursor. `j`/`k`/`G`/`gg` (and the arrows) then
   extend a highlighted range from the anchor, the way Vim's visual mode does. In it:
   - `Space` or `v` adds the range to the marks and returns to Navigation Mode;
   - `Esc` cancels and leaves the marks as they were;
   - `h`/`l` add the range to the marks and then navigate, so "select, then go elsewhere"
     takes no extra key;
   - `dd` deletes the range, with one confirmation for the whole range.

   It is a new `Mode::Visual { anchor }`, drawn like a selection that spans rows. The range is
   over the **visible** entries, so it follows the current sort, the hidden-files setting and
   any search filter.
3. **Navigate anywhere** — `h`/`l`, `:jump`, `u`, another tab. The status bar shows
   `3 marked` for as long as the mark set is non-empty, because the marked files are usually
   out of sight.
4. **Paste.** `pp` copies every marked entry into `cwd`; `pm` moves them there. `p` becomes
   a prefix, the same way `s` did in v1.8.0. `P` stays free for §2.19's previewer toggle.
5. **The other commands too.** While marks exist, `:mv <dest>`, `:cp <dest>` and `dd` act on
   the mark set rather than the selection, so §2.22's `:mv @docs\next\` works on several
   files at once.

#### Decisions — answered 2026-10-18 (the recommendations were accepted)

| Question | Answer |
|---|---|
| Marking key | `Space`, toggling in place (it moved down until v1.11.4; runs are marked with `v`) |
| Paste keys | `pp` copy here, `pm` move here |
| Marks after pasting | cleared after a move (those paths no longer exist); kept after a copy, so the same set can be pasted twice |
| Clearing by hand | `:unmark`, and `Esc` in Navigation Mode (unbound before) — answered 2026-10-19 |
| Scope | one mark set shared by every tab, so you can mark in one tab and paste in another |
| Name already taken at the destination | skip that entry and report it (`2 copied, 1 skipped: exists`); never overwrite, as `:mv` does today |
| `dd` with marks | one confirmation for the set: `delete 4 marked? y/n` |
| A marked file disappears before the paste | dropped from the set and counted in the report |
| Across sessions | not persisted; marks end when Trail does |

#### `Shift`-arrows — answered 2026-10-19: they keep scrolling the preview

Selection is `v` alone, and the release stays MINOR. `Shift`-selection may be offered as
opt-in configuration later. The original question follows.

The maintainer asked for `Shift` to select, as in a GUI file manager: `Shift-↓`/`Shift-↑`
extending a range straight from Navigation Mode, entering visual mode implicitly. Those two
chords are **already taken**: they are hard-coded aliases for preview scrolling
(`src/input/keymap.rs:48`), documented in `default.toml` and the user guide. The two ways
forward:

- **Give them to selection.** `J`/`K` keep scrolling the preview, so nothing is lost but the
  alias. This changes a default binding to something incompatible, and by `CLAUDE.md` §8
  that makes the release **MAJOR** (v2.0.0). The notes would have to lead with it.
- **Keep them for the preview, and select with `v` alone.** The release stays MINOR.
  `Shift`-selection could be offered as opt-in configuration later.

Whichever is chosen, whether a given terminal delivers `Shift`-arrows to Trail at all cannot
be tested here.

#### What it costs

- **Copying blocks the UI thread today.** `fs_ops::cp` copies a whole directory tree
  synchronously (`src/actions/fs_ops.rs:186`). For one file you picked, that is tolerable;
  for "paste my 2 GB folder here" it freezes Trail for the duration, which breaks
  invariant 1 (`CLAUDE.md` §4). Bulk paste has to run on the worker pool and report progress
  and its result over `WorkerMsg`, with the listing refreshed when it lands. This is the
  largest piece of the work, and the single-entry `:cp` should move onto it too.
- **Moving across drives fails on Windows today.** `fs_ops::mv` is a bare `fs::rename`
  (line 171), which cannot cross volumes — already noted in §2.10. "Move here" from `C:` to
  `D:` is the common case, so it needs a copy-then-delete fallback, deleting the source only
  once the copy succeeded.
- **All of the mark state is new**: the set (paths, not indices — the §2.2 lesson), the
  marker in the nav panel, the status bar count, and the visual-mode range drawing.
- New bindings (`Space`, `v`, `pp`, `pm`, the clearing key) go through `keymap.rs`,
  `docs/user_guide.md` and `README.md`. `space` is a named key, so it must be in
  `NAMED_KEYS` (`CLAUDE.md` §9).

#### Order of work

The background copy and the cross-drive move first — they fix today's `:cp` and `:mv` on
their own, and every later step depends on them. Then the mark set with `Space` and the
status bar count; then `pp`/`pm`; then `:mv`/`:cp`/`dd` acting on marks; and visual mode
last, since it is a way of filling a mark set that by then already works.

#### Tests

State tests for the mark set: toggling, surviving `enter_dir` and a tab switch, clearing
after a move but not a copy, dropping a path that vanished. A visual-mode test that `G` from
an anchor marks through the last visible entry, and that `Esc` changes nothing. `fs_ops`
tests for a name collision being skipped, and for the copy-then-delete fallback (forced by
injecting the rename failure, since a second volume is not available in CI). Render tests
for the marker, the range highlight and the `3 marked` count.

### 2.21 Repeat the last command

> *"a key for repeating the last command immediately, whether '!' or trail command."*

> **Widened 2026-10-19**, after the maintainer tested it: `@` also repeats the keys that
> change files — `dd`, `pp`, `pm` — whichever operation came last. Movement, marking and
> yanking are not recorded, so `dd`, `j`, `@` works like Vim's `.`; a repeated `dd` still
> asks for confirmation.

Every submitted command already lands in one history, prefix included
(`state.command_history.push`, `src/actions/mod.rs:453`). A repeat key takes the newest
entry and runs it through the same parse-and-execute path as `Enter`, without opening the
command line.

Because `:mv` / `:cp` act on the selection, this behaves like Vim's `.`: `:mv archive\`,
`j`, repeat — the next file follows. With §2.20's marks, a repeated `:mv` acts on the marks.

- **Key:** `@` — confirmed 2026-10-19. Free, and Vim users know `@:` as "repeat last
  command". `.` is taken by `toggle_hidden`. The maintainer asked that it work on every
  keyboard layout: on Spanish and Latin American layouts `@` is an AltGr chord, which
  Windows reports as Ctrl+Alt (the §2.18 trap), so Navigation Mode has to read Ctrl+Alt+char
  as the bare character, as Command and Search Mode already do.
- **Empty history:** the history is not persisted yet (`CommandHistory::with_path` is unused,
  marked for Phase 7), so in a fresh session the key reports that there is nothing to repeat.

Small: a new action, a binding, and the three binding documents.

### 2.22 Bookmarks as `:mv` / `:cp` destinations

> *"writing something like `:mv <bookmark>\next\route\`"*

Every destination goes through one function, `resolve_dest` in `fs_ops.rs`, so one change
covers `:mv`, `:cp` and their pattern forms. A bare name is ambiguous — `:mv docs\next\` may
mean a bookmark or a local folder called `docs` — so the bookmark needs a marker:

- `:mv @docs\next\route\` — `@name` at the start resolves through the bookmark store, and the
  rest is joined onto it.
- An unknown `@name` is an **error**, never a folder literally named `@docs`.
- A real folder whose name starts with `@` is reached as `.\@folder`.
- Tab completion offers bookmark names after `@`.

The `@` prefix was confirmed on 2026-10-19. It does not collide with §2.21's `@`
key: one is typed on the command line, the other pressed in Navigation Mode.

Small, and independent of §2.20 — though the two together are where it pays off.

### 2.23 `u` for jumps

> *"'u' key but for jumps?"*

Part of this already works: `:jump` goes through `enter_dir`, which pushes the history
(`src/app/state.rs:805`), so `u` straight after a jump returns to where you were. What `u`
does not do is skip the steps in between — jump, then `l` three times, and getting back takes
four `u`. A Vim-style jump list (`Ctrl-o` / `Ctrl-i`) would record only the long moves —
`:jump`, a pasted path — and walk those alone.

**Answered 2026-10-19: a separate jump list.** The maintainer's example: in `dir1`, jump to a
bookmark (`dir2`), wander on to `dir3`, `dir4`, `dir5` — one key should return to `dir1`,
because it returns from *jumps*, not from every directory entered. The key was left to the
implementer: **`U`**, the shifted `u`, unbound today and a plain letter on every layout.

- A *jump* is a move that does not follow the tree: today that is `:jump` to a bookmark, and
  any later way of going straight to a path should record one too. `h`/`l`, `u` and
  `ctrl-r` are not jumps. The directory left behind is pushed onto
  a jump list.
- `U` pops the list and goes back there, repeatedly; it does not itself push.
- A directory that no longer exists is skipped with a notice. Held per tab, like `u`'s
  history, and not persisted.
- The Vim pair `Ctrl-o`/`Ctrl-i` was rejected: terminals send `Ctrl-i` as `Tab`, which
  switches tabs.

### 2.24 A tab panel

> *"i imagine it as a togglable panel at the bottom (right above the [3/6] tab indicator) that
> enables a selector for the tabs opened. the more tabs, that panel will grow vertically upward
> to the top. if the top is reached, it just scrolls. the selector from the navigation panel
> should be deactivated or at least the highlight should be, just to keep a difference between
> the navigation selector and the tab selector. when the user enters a tab, the panel hides. the
> tabs in te panel are just labeled with the current directory they're in."*

The only sign of tabs today is the `[2/3]` badge in the status bar
(`src/ui/status_bar.rs`), so finding out which directories are open means switching through
them, and reaching a tab means pressing `Tab` until it comes round.

This replaces the tab bar first written here on 2026-11-02, and with it the `[general] tab_bar`
key that bar would have needed. §2.6 and §2.17 refused a tab bar because it costs a screen row
for good. This panel costs nothing until it is opened and gives the rows back when it closes.

#### The shape

```
╭ src ──────────────╮╭ main.rs ────────────────╮
│   app/            ││ ...                     │
│   main.rs         ││                         │
╰───────────────────╯╰─────────────────────────╯
╭ Tabs ────────────────────────────────────────╮
│   C:\Users\weedo\proj\it\util\trail\src       │
│ > C:\Users\weedo\Downloads                     │
│   C:\Users\weedo\proj\it\util\trail\docs      │
╰──────────────────────────────────────────────╯
TABS [1/3] ...
```

- **Where.** Full width, directly above the status bar, so above the `[3/6]` badge. The badge
  stays.
- **Height.** One row per tab plus the border. Its top grows upward with the number of tabs.
- **Scrolling.** Once its top reaches the top of the file area, it stops growing and scrolls,
  keeping the selector in view. The listing and preview are then not drawn until it closes.
- **Labels.** Only the directory the tab is in, as a full path through `pathfmt`, so two tabs
  on folders called `src` can be told apart. A path too long for the row loses its start, so
  the folder's own name stays visible.
- **The tab you are in** is underlined, so it is still findable once the selector has moved off it.
  Bold and then italics were tried first; both were too hard to notice in use.
- **The navigation panel's highlight is off** while the panel is open, so only one selector is
  on screen. File names do not shift sideways: the column the `> ` takes stays reserved.

#### Keys

| Key | What it does |
|---|---|
| `t` | Opens the panel from Navigation Mode, with the selector on the current tab. Pressed again, closes it without switching |
| `j` / `k` (and the arrows) | Move the selector. They stop at either end rather than wrapping |
| `gg` / `G` | First / last tab |
| `Enter` or `l` | Enters the selected tab and hides the panel |
| `Esc` | Closes it without switching. The marks are kept, unlike `Esc` in Navigation Mode |

Every other key does nothing while it is open. It is a new `Mode::Tabs`, shown in the status bar
as `TABS`, and it opens only from Navigation Mode. Movement keys follow the user's
`[keymap.navigation]` choices rather than being hard-coded.

#### Decided by the implementer

The maintainer's description left these open, so they can be changed cheaply if they read wrong
in use:

- **The key is `t`** (`toggle_tab_panel` in `[keymap.navigation]`). It has been free since v1.9.1
  and is a plain letter on every layout, so it needs no AltGr handling (§2.21) and no `NAMED_KEYS`
  entry.
- **Moving the selector does not switch tabs.** The listing behind it stays put until `Enter`, so
  arrowing through ten tabs does not load ten directories and start ten previews.
- **With one tab open, `t` still opens the panel**, showing that one row, rather than refusing.
- **No closing or opening tabs from the panel.** `ctrl-t` and `ctrl-w` remain the way, and neither
  works while it is open.
- **No config key.** The panel only appears when asked for, so there is nothing to turn off.

#### What it costs

Small: no worker, no dependency, no new thread. `Panes::new` in `src/ui/mod.rs` gains a conditional
row, and the rest needs care in these places:

- **The active tab's stored directory is stale.** `TabState::cwd` is written only by
  `save_to_active_tab` when leaving a tab; the live value is `state.cwd`. The panel must read
  `state.cwd` for the active tab and `TabState::cwd` for the others, or the active label shows the
  directory the tab was last switched away from.
- **The rows come off the file area only.** An open terminal panel moves up and keeps its size. If
  it gave up rows too, every `t` would resize its shells (`resize_all` runs from the draw) and
  reflow their output. So with the terminal panel open, the top of the file area is as far as the
  tab panel grows.
- **No room.** With a maximized terminal panel, or fewer than three rows of file area, `t` posts a
  notice and does not open.
- **Scrolling must keep its offset between frames.** A `ListState` rebuilt per frame pins the
  selection to the last row, which is the §2.13 bug. The offset is kept in the mode, or computed the
  way `src/app/scroll.rs` does it.
- **Images.** Opening and closing changes the preview pane's height, so an image re-encodes as on any
  resize. Taking rows rather than drawing on top of the file area is deliberate: a real image is
  drawn by the terminal and would sit over a panel drawn across it. The clearing added in v1.12.2
  already handles the pane moving.
- **Documents.** The new key goes in `keymap.rs`, `docs/user_guide.md` and the `README.md` key table.

#### Tests

State tests for `Mode::Tabs`: opening starts on the current tab, `j`/`k` stop at the ends, `Enter`
switches and leaves the mode, `Esc` and `t` leave it without switching and keep the marks, and no
other key has any effect. Render tests: the panel is absent until opened; its height follows the tab
count; it scrolls with the selector visible once it reaches the top; the active label follows
navigation done before opening; the navigation panel draws no highlight while it is open and its
names stay in the same columns; an open terminal panel keeps its size; a maximized one refuses with a
notice.

#### Cannot be verified here

How the panel looks in a real terminal, and how image previews behave as it opens and closes in
terminals that draw real images, such as WezTerm. Only half-blocks can be tested here, so the
maintainer has to try that by hand before this ships.

### 2.25 The prompt after a `!` command

> *"the '[trail] press Enter to return' is plain, i don't get any other information rather
> than i was in trail."*

`shell_exec::PAUSE_PROMPT` is a fixed string (`src/actions/shell_exec.rs:48`): no command, no
result, no time. Two further defects sit behind it:

- **The exit status is thrown away.** `run_external` uses it to decide whether to pause, then
  drops it with `wait_result.map(|_| ())`. With `shell_pause = "never"`, a failed command
  returns to Trail with no sign that anything went wrong; with `on_error`, a success looks the
  same as nothing having happened.
- **Runs merge together.** The normal screen is not wiped between commands, so one command's
  output starts right after the previous run's prompt.

#### The result block

Five lines, printed whole as soon as the command exits, with the cursor left below them:

```
...output of the command...

── !cargo test ───────────────────── failed: exit 101 · 12.4s
C:\Users\weedo\proj\it\util\trail
r: run again · Enter: back to Trail
─────────────────────────────────────────────────────────────

...output of the next command...
```

- **Header.** The command as typed, then the result and the elapsed time: `ok` in green, or
  `failed: exit N` in red. The words carry the meaning, so it still reads correctly without
  colour. A long command is shortened with `…` to the terminal's width.
- **Folder.** Where it ran, through `pathfmt`, so no `\\?\`.
- **Keys.** The line that tells you what you can do next.
- **Closing line.** A plain rule, like Markdown's `---`, chosen by the maintainer over a
  three-line block. It is what keeps several runs readable as separate blocks: the header
  marks where a block starts, and this stops the next command's output running into it.

The `[trail]` label goes; the header makes it clear this is not the command's output.

#### Run again with `r`

`r` runs the same command again in the same folder, without returning to Trail. The new output
appears below the closing line and ends in a block of its own, with its own result and time.

**The keys count only while the block is on screen.** This is the maintainer's rule, and it is
what makes a one-letter re-run safe:

- Anything typed while the command runs is discarded before the block is printed. Otherwise an
  `r` typed during a long command would be read the moment it finished and repeat something
  like `!del old.log`, and an early Enter would dismiss the result before it was seen.
- Only actual key **presses** count. Windows also reports key releases, and the release of the
  Enter that launched the command must not read as an answer (`KeyEventKind::Press`).
- Holding `r` runs the command once. `KeyEventKind` cannot promise this, because Windows reports
  a held key as more presses, so `RerunKey` counts a press only after a release, or after about
  a second of silence where no release arrives.
- `r` or `R` runs it again, so Caps Lock does not get in the way. Enter or `Esc` goes back to
  Trail. Every other key does nothing.
- `shell_pause` still decides whether there is a block to answer. With `on_error`, a command
  that succeeds goes straight back to Trail, with no chance to press `r`.
- As today, a stdin that is closed or redirected means "do not wait": Trail must not refuse to
  come back because it could not ask a question.

#### The result back in Trail

On return, the status bar reports the last run — `!cargo test failed: exit 101 (12.4s)`. A
failure uses the error colour and a success the normal notice. This applies whatever
`shell_pause` says, including `always`, because the block is out of sight as soon as the
alternate screen returns, and under `never` it is the only report there is. Opening a file in
the editor reports nothing unless it failed, as it never pauses either.

#### What it costs

Small: no config key and no dependency, and no Navigation Mode key changes. `run_external` has
to be given the command as typed and to return the outcome rather than `()`.

The delicate part is `r`. Waiting for Enter is a `read_line` in cooked mode; reading one key
means switching the terminal to raw mode for the wait, and back again before a re-run hands the
terminal to the command. The decision itself should be a pure function from a key event to
run again / return / ignore, so that it can be tested without a terminal.

**The exit code comes from the shell.** Commands run through `[general] shell`, and
PowerShell's `-Command` can report a failed tool as plain `1` rather than the tool's own code.
`ok` or `failed` should still be right in most cases; the number may not be the exact one.

`docs/user_guide.md`, `README.md` and the `shell_pause` description in
`docs/configuration_guide.md` and `default.toml` all need to mention the block and `r`.

#### Tests

Unit tests for the key decision (`r`, `R`, Enter, `Esc`, another key, and a release event of
each), for the block's wording on success, failure and a failed spawn, for shortening a long
command to the width, and for the status bar report under each `shell_pause` value.

#### Cannot be verified here

How the colours and the rule look in a real terminal, whether keys pressed during a command are
really discarded, and whether the terminal modes come back cleanly after a program that changed
them. The maintainer has to try those by hand before this ships.

### 2.26 A summary when the session ends

> *"i imagine a 'final feedback' that shows (details depends on config value) concisely
> information about a trail session."*

When Trail exits, nothing is said about the session: how long it ran, what it changed, or
what it left behind. Some of that is worth a warning. A shell busy in the terminal panel is
killed when Trail closes, marks that were never used are lost, and a copy still running
holds the process open with nothing on screen (see *Unfinished copies and moves* below).

#### Where it prints

After `LeaveAlternateScreen` and `disable_raw_mode` in `main.rs`, next to where the
`--cwd-file` is written. From that point on, printing is allowed (invariant 7 covers only
the alternate screen). The text stays in the shell's scrollback, just above the next prompt.
The wrappers do not capture Trail's stdout. `shell/trail.ps1` runs
`& $trailApp.Path --cwd-file $tmp $args`, and the other three behave the same way, so
nothing in them changes. It goes to **stdout**, so `2>$null` cannot hide it by accident.

It prints on **both** ways out, `q` and `Ctrl-c`/`Esc`. A cancel is exactly when the last
folder matters, because the shell does not move there. It does not print after a panic:
the panic hook owns that exit, and a summary would bury the error.

#### The setting

`[general] exit_summary`, chosen by the maintainer:

| Value | Prints |
|---|---|
| `off` | nothing; today's behaviour, and the **default**, because extra lines in every shell are a change in behaviour |
| `warnings` | only when something needs attention (below); otherwise nothing |
| `brief` | the first line: version, length, last folder; plus any warnings |
| `full` | every field that is not zero |

`:set exit_summary` works at runtime. The value is read at exit, so no process-wide state
needs rebuilding.

#### The fields

All of the maintainer's suggestions, plus marks never used, unfinished copies and moves,
and file operations:

| Field | Source | Shown as |
|---|---|---|
| Version | `trail::version`, already there | `trail 1.15.0` (a dev build shows its full label) |
| Session length | an `Instant` taken at startup; new, one field | `42m 10s`, `1h 05m`, `8s` |
| Last folder | `state.cwd`, through `pathfmt` | `ended in C:\…\trail`; after a cancel, `still in C:\…\trail (shell not moved)` |
| Commands run | a counter where `:` and `!` commands are dispatched; `!` results already come back as a `RunReport` | `12 commands (1 failed)` |
| Shells opened | a counter in `TerminalPanel::new_shell`; new | `4 shells opened` |
| Shells open at exit | `TerminalPanel::sessions()`, already there, and the busy check the panel already does | `2 open at exit`; a busy one is a warning, `shell 2 was still running cargo` (the process table gives the program's name, not its arguments) |
| Files opened / edited | counted where the editor is launched (`RunExternal`), only when the open actually happened | `3 files opened, 2 edited` |
| File operations | counters where each operation reports success: copy, move, rename, create (`mkdir`, `touch`), delete | `5 copied · 2 moved · 1 renamed · 3 deleted (recycle bin)` |
| Marks never used | `state.marks` at exit, less the marks a `pp`, `pm`, `:cp`, `:mv` or `dd` used. A move or delete removes its marks, but a copy keeps them so the same set can be pasted twice, so what is still marked is not enough: the uses are recorded | `4 marks never used`, a warning |
| Unfinished copies and moves | `state.transfers.active()`, already there | a warning, below |

**Files opened against files edited.** "Opened" counts only a file the editor was actually
started on, never a failed launch. "Edited" can be told only for an editor Trail waits for
(a terminal editor such as nvim): Trail records the file's modification time before the
launch and compares it afterwards. Trail cannot know when a GUI program opened with `o` is
finished, so those count as opened and never as edited. Each file counts once per session,
however many times it is opened.

**What counts.** Only what Trail did itself. Files edited or deleted inside a terminal panel
shell, or by a `!` command, are invisible to Trail and are not counted. The configuration
guide must say so, or the numbers will look wrong.

**Zeroes are left out.** At `full`, a quick look around (`tt`, `l`, `l`, `q`) prints one line:

```
trail 1.15.0 · 3m 12s · ended in C:\Users\weedo\proj\it\util\trail
```

A busy session prints at most four lines:

```
trail 1.15.0 · 42m 10s · ended in C:\Users\weedo\proj\it\util\trail
12 commands (1 failed) · 3 files opened, 2 edited · 4 shells opened, 2 open at exit
5 copied · 2 moved · 3 deleted (recycle bin)
! shell 2 was still running cargo · 4 marks never used
```

#### Warnings

These are what `warnings` prints, and the last line at `brief` and `full`:

- a terminal shell that was **busy** when Trail closed, by number and command;
- **marks never used**;
- **failed commands**, when any `:` or `!` command failed;
- a **copy or move still running** at exit.

Each starts with `!`, so it still reads as a warning without colour. Colour (the theme's
error colour) is used only when stdout is a terminal and `NO_COLOR` is not set.

#### Unfinished copies and moves

`#[tokio::main]` drops the runtime when `main` returns, and tokio waits for
`spawn_blocking` work to finish. `transfer::start` uses `spawn_blocking`, so quitting during
a copy almost certainly leaves the screen and then holds the shell, with no prompt and no
sign of why, until the copy is done. This was read from the code and tokio's documented
behaviour, not tried. The summary turns that into something visible:

```
! copying 3/10 into D:\backup — waiting for it to finish (Ctrl-c stops it, and may leave a file half-copied)
```

That line is printed **whatever `exit_summary` says, `off` included**, because it explains a
wait that is happening anyway. Once item 29 exists, the line can say how much is left.

**Decided by the implementer: `Ctrl-c` there is left to the OS**, which ends the process. A
file being copied at that moment is left half-written at the destination; the source is never
touched, and a move that has not reached an entry leaves it where it was. The line says so
rather than promising a clean stop. Stopping cleanly would mean a handler for `Ctrl-c` and a
copy that checks for it between chunks and deletes its partial file, which belongs with item
29's byte-level copy if it is wanted.

#### What it costs

Small to medium. One config key, touching the six places in `CLAUDE.md` §5. A
`SessionStats` struct on `AppState`, with plain counters bumped where each action already
reports success. A pure `fn summary(stats, level, width) -> Vec<String>` that is tested
without a terminal, and a few lines in `main.rs` to print it. No dependency.
`docs/configuration_guide.md`, `default.toml`, `docs/user_guide.md` and the CHANGELOG need
the new key.

#### Tests

Unit tests for `summary`:

- each level against the same stats;
- zero fields left out;
- the cancel wording of the last folder;
- each warning on its own;
- the transfer line printed under `off`;
- a long path shortened to the width;
- no colour codes when colour is off.

State tests that each counter moves: a copy, a move, a rename, a `mkdir`, a `touch`, a
delete, a failed command, a new shell. And that a failed editor launch counts nothing.

#### Cannot be verified here

How it looks in the maintainer's own shell through `tt`, the colours, and the wait after
quitting during a long copy. All three need a hand test before this ships.

### 2.27 A progress bar for copies and moves

> *"implementing a bar that lets user know about number of files missing, percentage,
> storage units, as B or GB, to complete"*

Today the status bar centre says `copying 3/10` (`ui/status_bar.rs`, `activity`). The count
is of the **entries** in the job, and `transfer::run` reports after each one. A folder is
one entry, however many files it holds, and so is a single 8 GB file, so the counter can sit
still for minutes. It says nothing about how much data is left.

#### The shape

The same place in the status bar, with more in it:

```
copying ▕██████░░░░▏ 58% · 1.7 / 2.9 GB · 214 files left
```

- **Files left**: files, not entries, so a folder counts by what is inside it.
- **Percentage and the bar**: by **bytes**, which is what takes the time. Counting files
  would make a hundred small files look like most of the work next to one large one.
- **Bytes done and total**: in binary units, B, KB, MB, GB, TB, with one decimal from MB
  up, and both numbers in the total's unit (`1.7 / 2.9 GB`, not `1700 MB / 2.9 GB`).
- **Narrow terminals**: the parts drop in this order: files left, bytes, the bar. The
  percentage stays, so `copying 58%` is the shortest form.
- Two transfers at once: one bar each, as the counters are today.

#### Where the numbers come from

- **Total**: the worker walks the sources before copying anything and adds up file sizes
  and counts. The walk runs in the worker, never on the UI thread (invariant 1). Until it
  finishes the bar shows `copying · counting…`, so a large folder starts reporting at once.
- **Done**: `fs::copy` (used in `fs_ops::copy_path`, now `copy_path_reporting`, and `copy_dir_recursive`) gives no
  progress for a single file. A large file needs a chunked copy, a read and write loop with
  a buffer of about 1 MB, that reports bytes as it goes. Small files can keep `fs::copy`:
  below about 4 MB, counting the file once it is done is precise enough.
- **Messages**: `WorkerMsg::TransferProgress` gains bytes and files. Progress is sent at
  most about ten times a second rather than per chunk, so a fast copy cannot flood the
  channel. It already uses `try_send`, which drops a message rather than block.

**Moves.** A move on the same drive is a `rename` and finishes at once; the bar does not
appear for it. A move between drives is a copy and then a delete, and reports like a copy.

**Not decided by the maintainer, so the implementer's choice.** No estimated time left at
first: a copy's speed changes too much between small and large files for the guess to be
honest. No config key. The bar uses the block characters `█` and `░`, with a plain `#` and `-`
form left for a later key if a terminal turns out not to draw them.

**Decided while building it (2026-11-20).**

- *Which moves are measured.* Telling a rename from a copy needs knowing whether two paths are
  on one drive: the device number on Unix, the drive or share a path starts with on Windows. Only
  entries going to another drive are measured. A folder mounted inside another drive can fool the
  Windows check; being wrong shows the plain `moving 3/10`, never a wrong percentage, because bytes
  count only for an entry that was measured.
- *A skipped or failed entry* takes its files and bytes out of the totals, so the bar still reaches
  the end.
- *A failed chunked copy* deletes its half-written file. `fs::copy` left one behind before.
- *What a chunked copy loses*, checked and written in `fs_ops::copy_file_chunked` and the user
  guide: it keeps the contents, the modification time and the read-only flag (the mode bits on
  Unix), but on Windows not the hidden, system and archive attributes or alternate data streams,
  such as the mark that a file was downloaded, and on macOS not the extended attributes. Files
  under 4 MB still go through `fs::copy` and keep everything.
- *§2.26's exit line* now says how much is left: `waiting for 1.2 GB to finish`.

#### What it costs

Medium. The chunked copy is the main work, and it must keep what `fs::copy` does that a
plain loop does not: file permissions, and on Windows the attributes that `CopyFileEx` keeps.
The simplest way is to copy the data in chunks and then copy the permissions afterwards
with `fs::set_permissions`. What the chunked path loses compared with `CopyFileEx` has to
be checked and written down. No new dependency.

It also makes §2.26's exit warning more useful (`waiting for 1.2 GB to finish`), and it
gives a natural place to stop a copy cleanly later.

#### Tests

- Unit tests for the formatting: the units at each boundary, the same unit for both
  numbers, 0 % and 100 %, and each narrower form.
- Transfer tests on a temporary folder: totals are right before the first byte is copied,
  bytes add up to the total at the end, a same-drive move reports no bar, and a copied file
  keeps its contents and its read-only flag.
- A test that progress messages are limited to about ten a second.

#### Cannot be verified here

How fast it feels on a real large copy, a USB drive or a network share, and how the bar
looks in the maintainer's terminal.

### 2.28 Seven bugs from the field notes

Traced on 2026-12-21 by reading the code at v1.15.1 and the screenshots in `screenshots/`;
nothing was built for the trace. Each entry says how sure the cause is.

#### 2.28.1 `Ctrl` combinations lost after a `!` command (confirmed)

On Windows, Trail sees `Ctrl+.` only because the terminal sends full key events through
ConPTY's win32-input-mode (`CSI ?9001h`); without it `Ctrl+.` arrives as a plain `.`
(`docs/terminal_panel.md` already notes the dependency). Trail never sets the mode itself.
A program run with `!` can switch it off on exit (Claude Code's binary carries `?9001l`
and the kitty keyboard pops), and it stays off for the whole terminal tab, so even a fresh
Trail started in that tab is affected. The maintainer confirmed it: `Ctrl+.` works in a new
tab, fails after running and exiting `claude`. `Ctrl+F`/`Ctrl+B` failing at times fits
kitty keyboard flags left set by a child; plausible, not proven.

**Fix.** On Windows, send `CSI ?9001h` when Trail starts and again after every external
command returns (`run_external`, `src/main.rs`), and reset any kitty keyboard flags at the
same points. Needs the maintainer's WezTerm to verify.

**Tested 2026-12-21: half fixed.** In the maintainer's WezTerm, after `claude`, `Ctrl+F` and
`Ctrl+B` work again (the kitty reset reached the terminal), but `Ctrl+.` still arrives as
`.`. Likely reason, not proven: Trail's output passes through Windows' console layer
(ConPTY) before it reaches WezTerm, and that layer understands `?9001h` itself, so it keeps
it rather than passing it on. Next step: WezTerm's `debug_key_events = true` shows how it
encodes `Ctrl+.` in a fresh tab and after `claude`, which tells whether win32-input-mode is
really off and what switched it off.

**WezTerm's log, 2026-12-22: confirmed.** With `debug_key_events`, a working tab logs every
key as `win32: Encoded input as "\x1b[190;52;0;1;8;1_"` (`Ctrl+.` as a full key event). In
the broken tab the same press logs `key_down: sending ".", Char('.') CTRL`: WezTerm has
win32-input-mode off for that pane and sends a bare `.`. The mode is kept per pane, which is
why a new tab works. A Trail started in the broken pane sent `?9001h` at startup and the pane
stayed off, so Trail's request does not reach WezTerm (the console layer in between keeps
it). What switches the pane off in the first place is still unknown: `claude`, or a reset
sequence it sends on exit. A fix has to make WezTerm turn the mode back on from outside
ConPTY, or give `Ctrl+.` a second key that needs no special mode.

#### 2.28.2 The flash around image previews (cause found)

The v1.12.2 fix for stray image pixels calls `terminal.clear()` (`src/ui/mod.rs`) whenever
the image moved or disappeared: the whole screen is blanked and every cell redrawn. A new
image has no recorded placement, so it always counts as moved, and the `Loading` frame shown
while a preview decodes has no image, so most actions clear twice. That covers the whole
list the maintainer gave: `.` and `R` rebuild the preview; the terminal panel and the tab
panel shrink the preview pane; switching tabs rebuilds it; and a sort clears only when the
selected index changes, because only then is the preview rebuilt, which is exactly what was
observed. The image itself flashing is acceptable; the interface flashing is the bug.

**Fix.** Erase only the old image's rectangle and make ratatui resend just those cells,
instead of clearing the screen; and keep the old image up until the new one is ready rather
than drawing an empty `Loading` frame.

**Done (first half), 2026-12-21.** `ui::render` erases only the preview panes an image left
or arrived in (`EL` from the pane's left edge, since the preview is the rightmost pane), and
hands ratatui its own copy of the last frame with those cells blanked to diff against, so
everything outside them is left alone. The preview itself still blanks briefly, which the
maintainer accepted. Keeping the old image up during `Loading` was not done.

**Narrowed, 2026-12-22.** The maintainer's note: the whole right panel was still redrawn,
which blinked its border line with the version badge, and anything put on that line later
would blink too. The erase now covers only `preview_panel::image_area`, inside the border
and above the caption; the border, its titles and the caption are never erased. A test
checks that no erase touches the preview's top border row.

The maintainer's test then showed part of the right border still blinking: each row was
erased to the end of the line (`EL`), which takes in the border. Each row is now erased
across exactly the image's width (`ECH`, through `ui::EraseCells`), and the test checks the
right border column too. Confirmed by the maintainer in WezTerm 2026-12-22: nothing on the
border blinks and no piece of an old image is left behind.

#### 2.28.3 `index outside of buffer` (cause found, trigger not)

The panes are laid out from one `terminal.size()` before `terminal.draw()`, and the buffer
is sized by a second query inside it. If the size changed between the two, the layout
writes past the buffer: the reported panic, `(0, 52)` on a 48-row buffer, is the status
bar's first cell on a 53-row layout, after returning from a `!claude` left at the result
block for eight hours. Why the size changed is not known; the fix does not depend on it.

**Fix.** Compute the layout inside the draw closure from `frame.area()`, which always
matches the buffer. Only the image-clear decision needs to stay before the draw.

#### 2.28.4 The cursor after `:rename` (cause found)

`ParsedCommand::Rename` calls `state.refresh()`, which keeps the selection by path; the old
path is gone, so it falls back to the old row. `fs_ops::rename` already returns the new
path; select it after the reload. Built together with §2.29.

#### 2.28.5 The tab title blanked by `!` (narrowed, not reproduced)

Not built: the fix below rests on how ConPTY forwards titles, which cannot be checked here,
and writing two titles back to back may be coalesced by ConPTY into the same dropped one.
It needs a reproduction in the maintainer's WezTerm first.

**Resolved, 2026-12-23.** Since WezTerm's bundled `conpty.dll` and `OpenConsole.exe` were
renamed, the maintainer no longer sees it. Nothing changed in Trail; the fix below is kept
only in case it returns.

**Retest first (2026-12-23).** The cause suspected here is ConPTY's copy of the title, and
§2.28.6 found WezTerm's own early-2024 ConPTY at fault for other things. With its
`conpty.dll` and `OpenConsole.exe` renamed, see whether `!` still blanks the title.


Trail forgets its title after a `!` command and writes it again on the next frame, which is
correct. The blank comes from the child (an inner Trail blanks the title on exit). ConPTY
passes a title on only when its own copy changes, so if its copy and WezTerm's have drifted
apart, Trail's identical rewrite is dropped, which would explain "sometimes".

**Fix.** After an external command, write a different title and then the real one, so
ConPTY always sees a change. Needs testing in the maintainer's WezTerm.

#### 2.28.6 A tiny image drawn outside the preview (not explained)

`screenshots/tiny_image_issue.png`: a 16×16 image (3×2 cells) is drawn at the last cell of
the status bar, where the cursor rests at the end of a frame, so its escape sequence took
effect at the cursor rather than its own cell. Nothing found in ratatui-image's iTerm2
encoder or ratatui's draw loop treats a small image differently, and the large-image
screenshot shows a small white block in the same corner, so every image may be affected.

**Still seen 2026-12-21**, after the flash fix. Leading theory: ConPTY redraws text from
its own copy of the screen, but passes an image sequence it does not understand straight
through, at whatever spot its own output's cursor is on, which after a frame is the bottom
right. That would explain why the image sometimes lands there instead of in the preview.

**Next step.** Compare WezTerm through ConPTY with WezTerm without it: run Trail on the Arch
laptop over `wezterm ssh`, which bypasses ConPTY. If the stray image never appears there,
ConPTY is the cause.

**First run on the laptop, 2026-12-22: not conclusive.** Over `wezterm ssh` the image
showed in place, but the status line read `halfblocks`: without ConPTY's environment Trail
did not detect WezTerm and drew with coloured blocks, not the iTerm2 protocol, so the
protocol was never tested. Repeat it with `:set image_protocol iterm2`.

**Second run, 2026-12-22: ConPTY is the cause.** With `iterm2` forced over `wezterm ssh`, the
same images draw perfectly. The maintainer also reports that `fzf`, not only `claude`, loses
`Ctrl+.` (§2.28.1), and that neither problem happens in Windows Terminal. WezTerm
20240203 ships its own `conpty.dll` and `OpenConsole.exe` from early 2024, while Windows
Terminal uses a newer copy, so the old bundled console layer is the likely shared culprit.
Test: move those two files out of WezTerm's folder so it uses the system's ConPTY instead.

**Result, 2026-12-22.** With the system's ConPTY, `Ctrl+.` survives `fzf` and `claude` run
inside Trail, so §2.28.1 is WezTerm's bundled console layer, not Trail. The tiny image still
lands bottom right (perhaps not on the very first image), so the system's ConPTY has the same
ordering problem for iTerm2 images. Next: try `sixel` in WezTerm and in Windows Terminal
(1.25, which draws sixel itself) to see whether any protocol survives ConPTY.

#### 2.28.8 `Ctrl+C` in a `!` command closes Trail too (cause likely)

Reported 2026-12-22: on Arch, `!php -S 0.0.0.0:…` stopped with `Ctrl+C` ended the server and
Trail. While a `!` command runs, Trail leaves raw mode so the command gets a normal
terminal, and in that mode `Ctrl+C` interrupts every process in the foreground group, Trail
included, which has no handler and exits. Windows sends `Ctrl+C` to every process on the
console, so it likely happens there too. Fix: ignore the interrupt in Trail while a `!`
command runs, and restore it afterwards. Not built yet.

**Done 2026-12-22.** `shell_exec::survive_interrupts`, called at startup, catches the
interrupt for the whole session through `tokio::signal::ctrl_c` and only logs it. A handler
cannot be removed again once installed, so it stays for the session rather than only
during commands; outside a command Trail is in raw mode, where `Ctrl+C` is a key and sends
no interrupt, so the only other effect is that `kill -INT` no longer ends Trail on Unix.
The command itself still stops: a child process starts with the default action. No
automated test: raising a real interrupt inside the shared test process would end every
test if the handler were not yet in place. Confirmed by the maintainer by hand in WezTerm, 2026-12-22.

#### 2.28.7 Lines shift after a combining accent (cause likely)

`screenshots/unknown_issue.png`: after a line containing U+0301 (`моло́ко́`), the preview's
following text is drawn in the wrong columns, into the left panel. Ratatui and the terminal
disagree on the width of the combined character. Not reported in the notes; found while
reading the screenshots. Fix to be designed: likely normalise or strip zero-width combining
marks in the preview text, or make ratatui's width agree with the terminal's.

**Fixed 2026-12-23** in `preview::provider::sanitize`, which every previewed line passes
through: the line is composed (NFC), so `e` + U+0301 becomes the single `é`, and any
zero-width mark left over (canonical combining class above zero) is dropped, so `о́` shows as
`о`. Spacing marks, which take a column, stay. The cost is a lost stress mark or diacritic
where Unicode has no precomposed letter; scripts that rely on non-spacing marks (some Indic
vowel signs) lose them in the preview. File names in the list are not changed. Tested with
unit tests, not in the maintainer's WezTerm.

**Retest first (2026-12-23).** The screenshot dates from 2026-11-25, when WezTerm still ran
its own early-2024 console layer, which §2.28.6 later showed to be at fault for other
things. ratatui counts `о́` as one cell, as WezTerm does; an older ConPTY that gives the
combining accent a cell of its own would push the rest of the line right exactly as seen.
Check again with WezTerm's `conpty.dll` and `OpenConsole.exe` renamed before designing a fix.

**Retested 2026-12-23: still seen** with those files renamed, so the system's console layer
splits the accent too, or the disagreement is elsewhere. `о́` has no precomposed form, so
normalising to NFC cannot help. Next: check Windows Terminal; if it draws the line right,
the candidate fix is to drop combining marks from the preview's text on Windows (display
only, the file is untouched), at the cost of showing `молоко` without its accents.

### 2.29 `:rename` keeps the extension

Settled with the maintainer on 2026-12-21.

| Typed, on `notes.txt` | Result | Rule |
|---|---|---|
| `:rename foo` | `foo.txt` | no extension given, so the old one is kept |
| `:rename foo.md` | `foo.md` | the last unescaped dot starts the new extension |
| `:rename foo.` | `foo` | a dot with nothing after it removes the extension |
| `:rename v1\.2` | `v1.2.txt` | `\.` is a plain dot, so no extension was given |
| `:rename a\\b` | `a\b.txt` | `\\` is one backslash (Linux and macOS) |
| `:rename backup\.10\05\2026` | `backup.10\05\2026.txt` | any other `\` is kept as it is |

- The extension is only the last part: `backup.tar.gz` with `:rename old` gives `old.gz`.
- Only the last unescaped dot decides anything; earlier dots are plain already.
- Dot-files such as `.bashrc` count as having no extension.
- Folders are renamed as typed, with no extension logic; `\.` and `\\` still apply.
- Windows: a backslash left in the final name is an error, since Windows forbids it. A
  trailing dot is dropped by Windows anyway, so `foo.` behaves the same everywhere; on Linux
  and macOS a name really ending in a dot is written `foo\.`.
- Today `:rename` refuses every `\`, so no name anyone can type today changes meaning
  through the escapes. `:rename foo` on `notes.txt` does change, from `foo` to `foo.txt`:
  the release notes must say so plainly.
- The cursor follows the renamed entry (§2.28.4).

### 2.30 Deleting in the background

Settled 2026-12-21. Delete runs `fs_ops::delete` on the UI thread today, which is why a
large delete freezes Trail, and is against invariant 1.

- The confirmation says what to press: `delete 3 000 items? y / n`.
- The delete runs on the worker pool and reports progress in the status bar, like copies
  (§2.27): `deleting ▕███░░▏ 1 200 / 3 000`.
- Quitting waits for it and says so, as it does for copies.

**Built 2026-12-22** (`actions/deletion.rs`), waiting on the maintainer's test. Decided while
building:

- An *item* is every file, folder and link that goes, the folder itself included, so a
  folder with two files is three. Links are never followed.
- The prompt keeps naming the entry and the outcome (`Recycle` or `Delete`), and adds the
  count once a background walk has finished: `Recycle 'build' — 3 000 items? y / n`. Counting
  a large tree takes time, so the prompt does not wait for it, and the user can answer first.
- A permanent delete reports every item. The recycle bin takes each selected entry in one
  step, so `recycling` moves once per entry, by that entry's item count.
- A permanent delete now walks the tree itself, to report as it goes, rather than calling
  `remove_dir_all`. On Windows it clears the read-only flag when a file refuses, as
  `remove_dir_all` does, so a git clone (whose object files are read-only) still goes.

### 2.31 A clipboard inside Trail

Settled 2026-12-21. `ya`, `yr`, `yn` and `yc` use only the system clipboard (`arboard`),
and fail where there is none.

- Order: the system clipboard; else the terminal's clipboard (OSC 52, which works over SSH
  and without a desktop in terminals that support it, WezTerm among them); else a clipboard
  inside Trail, with the message `copied (Trail only — no system clipboard)`.
- `Ctrl-v` pastes it everywhere Trail takes text: the `:` command line, search, and the
  terminal panel. The terminal panel takes `Ctrl-v` over only when there is no system
  clipboard, since the shell otherwise owns it.

**Built 2026-12-22** (`actions/clipboard_route.rs`). Decided while building:

- OSC 52 has no reply, so Trail cannot know whether the terminal took the text. The notice
  says `yanked through the terminal`, and Trail keeps its own copy either way. Only
  `TERM=linux` is ruled out, since the Linux console prints an unknown OSC as text.
- `Ctrl-v` pastes Trail's copy, the last yank, not the system clipboard: where there is a
  system clipboard the terminal's own paste already reaches it. Pasted on one line, line
  breaks as spaces, so a multi-line `yc` cannot submit a command halfway.
- A config key, `[general] clipboard = "auto" | "terminal" | "trail"`, not in the plan: over
  SSH with X forwarding the system clipboard is the remote machine's, and `terminal` is the
  way round it. It also lets the fallback be tried on a desktop.
- Yanks over 74 kB are not sent through the terminal, which drops long ones whole.

### 2.32 A git view in the status bar

Settled 2026-12-21. Waits on the status bar's normal layout, to be discussed after the
bugs.

- `gi` toggles it. It stays on while moving, updating for each entry, until `gi` again or
  `Esc`. It replaces everything in the status bar except Trail's mode. Outside a
  repository it shows `not a git repository`.
- What it shows, in priority order; as the bar narrows, the lowest goes first:
  1. the entry's state, the branch, and whether the repository is clean or has changes
  2. the last commit that touched the entry, as a 7-character hash
  3. how long ago, e.g. `3d ago`
  4. the author, dropped whole
  5. the first line of the commit message, shortened with `…` before it is dropped
- For a folder, the last commit that touched anything inside it.
- Computed by the git worker and cached, so moving never waits on git (invariant 1).

**Built 2026-12-23** (`app/git_view.rs`, `workers/git_log.rs`). The maintainer chose to keep
the status bar's normal layout as it is. Decided while building:

- The last commit is found by walking first parents from `HEAD` and comparing the object at
  the entry's path with the parent's, so a merge counts as the change it brought onto the
  branch. *(A choice made while building and never put to the maintainer; overturned
  2026-12-31, `decisions.md` D-501 and D-502, §2.43.)* The walk stops after 20 000 commits and says `no change in the last 20 000 commits`.
- An entry no commit has (new, or ignored) shows `not committed yet`.
- The cache of lookups is emptied whenever the git worker reports, which it does on every
  directory change and filesystem event, and when the view is turned on.
- A message (`yanked: …`, an error) still shows over the view until the next key.

### 2.33 Sixel freezes the file list for a moment (cause likely)

Reported 2026-12-22 in Windows Terminal with `image_protocol = "sixel"`: images draw
correctly, only the preview is redrawn, but the file list stalls briefly on every move.
`ui/preview_panel.rs` draws the image with `StatefulImage` over a resize protocol, which
scales and encodes the image during the draw, on the UI thread. Sixel's encoding (colour
quantisation) is the costly one, so each new image holds the frame back, against invariant 1.
Fix: encode off the UI thread, either with ratatui-image's threaded protocol or by having the
image worker produce the encoded image for the pane's size.

**Fixed 2026-12-23**, the second way. `PreviewCtx::image_area` carries the image area's size
from the last frame, and the image worker calls `needs_resize` / `resize_encode` for it, as
`StatefulImage` would have during the draw. The draw then finds nothing to re-encode and
only places the image. ratatui-image's own `ThreadImage` was passed over: it `unwrap()`s a
channel send, which would panic the UI if the worker were gone. Still encoded on the UI
thread: the very first image after Trail starts, before any frame has recorded the pane, and
one re-encode after the pane changes size (the terminal or tab panel opening). Not verified
in Windows Terminal.

### 2.34 Pick sixel by itself in Windows Terminal

On Windows both WezTerm's and the system's ConPTY misplace iTerm2 images (§2.28.6), but
sixel in Windows Terminal 1.25 draws in place. Detection sees no sixel there today, so the
user has to `:set image_protocol sixel`. Detect Windows Terminal (`WT_SESSION`) and choose
sixel. Whether sixel also survives ConPTY in WezTerm on Windows is untested; if it does,
prefer it over iTerm2 there too.

**Dropped 2026-12-22.** The maintainer uses WezTerm, and `:set image_protocol sixel` is
enough in Windows Terminal. Sixel in WezTerm on Windows was tried: nothing is drawn, so
WezTerm through ConPTY has no protocol that places images correctly, and §2.28.6 has no
fix on Trail's side there yet.

**Sometimes it lands right, 2026-12-22.** Moving the selector fast through a folder of tiny
images in WezTerm and stopping suddenly, the maintainer saw a tiny image drawn in its proper
place in the preview, once, after several tries (screenshot taken). Not reproducible on
demand. It fits the ordering theory: ConPTY passes the image sequence straight through, and
whether it arrives before or after ConPTY's own repaint moves the cursor decides where it
lands. Fast movement changes that timing, so now and then it lands right. If that is it,
a fix would be to make sure ConPTY has finished repainting before the image is sent, for
example by sending it in a later, separate write.

**Tried 2026-12-23 and taken out the same day.** On Windows with the iTerm2 protocol the
image sequence was held out of the frame, and written after the flush in a write of its own
with the cursor moved onto the image's cell. In the maintainer's WezTerm every image then
landed in the same spot, whatever its size: a very small image (`test_b.png`) showed
whole there, but a large one showed only its top-left corner. So moving the cursor first did
not move where the image lands, and the separate write made large images worse; it was
reverted before v1.19.0. Next: find out where that spot is, and whether ConPTY passes the
cursor move through at all.

**The spot, from the screenshots (2026-12-23).** `screenshots/tiny_image_corner.png` and
`large_image_corner.png` (taken with that attempt's build) show the image starting in the
window's very last cell, bottom right, where the last character of each frame is painted. A
large image is cut off by the window's edge, so only its top-left corner shows. So the
cursor move written just before the image never reached WezTerm.

Theory: ConPTY applies a cursor move to its own copy of the screen and tells the terminal
only when it next paints, and when the cursor is hidden, as it is in Trail, it may not send a
bare move at all. The image sequence, which it passes straight through, then lands wherever
ConPTY last painted text. Test without a build: a PowerShell script given to the maintainer
draws an image four ways: cursor hidden or shown, sent at once or 300 ms later. If only
"shown" or "later" puts the image in place, the fix is to show the cursor on the image's cell
for one frame and send the image on the next one.

**Result, 2026-12-23** (`screenshots/image_spot_test.png`): both "shown" tries landed in
place, at once or later; both "hidden" tries went to the corner. The waiting does not matter,
the visible cursor does. **Fix, shipped in v1.19.5, confirmed by the maintainer:** on Windows, `preview_panel::show_cursor_for_iterm2_images` wraps each iTerm2 image's
escape sequence in "show cursor" and "hide cursor". ratatui moves to the image's cell just
before it, and hides or shows the cursor again after every frame, so the search box's cursor
is unaffected.

### 2.35 A starting point for relative paths

Proposed by the maintainer 2026-12-22. `yr` copies a path relative to the folder Trail was
started in (`AppState::launch_dir`). A new command, `:anchor` with no argument, and a
key make the current folder the starting point instead, so `yr` answers relative to it
from then on. The status bar shows it while it differs from the launch folder, and
`:anchor reset` returns to the launch folder. The key is still to choose.

- **Per tab by default.** The maintainer keeps a tab per project (Trail itself, `ld`,
  `proton`, `weedon`), and each wants its own base. A config key chooses between one
  anchor per tab and one shared by all tabs; names still to choose, default per tab. A new
  tab starts at the launch folder.
- **Settled 2026-12-22: it does not change where `Ctrl+C` leaves the shell.** `Ctrl+C`
  means leave without moving the shell; `q` already leaves it wherever Trail is.
- It changes `yr`, and later features that need a base folder the same way, a git view
  for instance.

**Built 2026-12-23** (`app/anchor.rs`). The open names, chosen while building: the key is
`ga` (`set_anchor` in `[keymap.navigation]`), and the config key is `[navigation]
anchor_scope = "tab" | "shared"`, default `tab`. The status bar's right section reads
`anchor: <folder name>` while one is set. Anchoring on the launch folder clears it.

### 2.36 The preview jumps two rows past a wrapped line (cause found)

Reported 2026-12-23: scrolling the preview (`J`/`K`, `Shift+↓`/`Shift+↑`) past a line that
wraps onto two rows of the pane moves the view two rows at once. The scroll offset
(`PreviewSlot::scroll`) counts logical lines, not rows: `scroll_preview_lines(1)` makes the
next line the top one, so a line wrapped over two or three rows leaves the screen in one
step. `preview_panel` was built that way on purpose, slicing the content from the top line
so each frame's work stays proportional to the pane, and the page and limit arithmetic
(`lines_visible_from`, `max_scroll`) already count rows through
`PreviewContent::display_rows`.

**Fix.** Keep the top line and add the row within it: `scroll` stays the top logical line,
and a new `scroll_row` says how many of its wrapped rows are scrolled off. A one-step scroll
moves one row, which moves to the next line only past the line's last row; the panel still
slices from the top line and skips `scroll_row` rows of it with `Paragraph::scroll`. Pages,
`max_scroll` and the footer count the same rows they do today. The line-number gutter shows
the number only on a line's first row, so a line scrolled half off keeps no number at the top.

**Fixed 2026-12-23**, as planned: `PreviewSlot::scroll_row`, `PreviewSlot::step_rows`. A
one-step scroll moves one row, and stops once the content's end is on the pane's last row.
Pages and jumps to an edge still land on a line's first row. The line number is part of the
line's first row, so a line scrolled half off shows none at the top, as specified. Tested
against `TestBackend`, not by hand.

### 2.37 The status bar message disappears at the next key (as designed, to change)

Reported 2026-12-23: a message in the status bar (`yanked: …`, an error, a finished copy) is
gone as soon as any key is pressed, even `j`, so it is easy to lose one before reading it.
That is deliberate today: `handle_key` in `main.rs` calls `state.clear_notice()` on every key
press, before the key's own action, so a notice never follows the user into places it has
nothing to do with.

**Proposed, to settle with the status bar layout:**
- **Errors stay** until `Esc` or the next message, whatever keys are pressed.
- **Other messages stay a minimum time,** about 3 seconds, before a key can clear them, then
  go at the next key as now. Moving does not dismiss a message younger than that.
- **`:messages`** lists the last 20 messages of the session with their time, so one cleared
  too soon can be read again.

**Built 2026-12-23** (`app/messages.rs`, `ui/messages_panel.rs`), as proposed; the maintainer
added it to the list. `Esc` spent dismissing an error does nothing else, so it does not also
clear the marks. The list is drawn over the file list, not the preview, where an inline image
would cover it; any key closes it. Actions that report their own outcome still replace the
message at once, as before.

### 2.38 `:cd` goes to a typed or pasted path

Proposed by the maintainer 2026-12-23, for when the path is already somewhere else, in the
clipboard for instance (`Ctrl+V` pastes into the command line).

- `:cd <path>` takes an absolute path, one relative to the current folder, `~`, `..`, and
  `@name` for a bookmark, the same as other commands that take a destination.
- **A file's path** goes to its folder and selects the file, so a copied file path works
  as is.
- **Quotes around it are dropped,** since Windows' "Copy as path" adds them, and so is
  surrounding white space. Both `/` and `\` work on Windows.
- `:cd -` goes back to the previous folder, as in a shell. `:cd` alone goes to the folder
  Trail started in (or the anchor, §2.35, once it exists).
- It counts as a jump, like `:jump`, so `U` returns to where `:cd` was typed and `u` steps
  back through the history.
- A path that does not exist leaves Trail where it is, with `no such folder: <path>` in the
  status bar.

Approved by the maintainer as written, 2026-12-23.

**Built 2026-12-23** (`actions/cd.rs`). `:cd -` goes to the folder this one was entered from,
so repeating it toggles between two, as in a shell. `Tab` completes the path, `@name`
included, as for `:mv` and `:cp`.

### 2.39 Find a file anywhere below the current folder

Raised by the maintainer 2026-12-23. Today `/` filters only the current folder. To reach a
file deep in a tree they walk a few folders up and run `!fzf`, which shows the pick and
exits, and Trail does nothing with it, so the last step is still by hand.

Finding a file is navigation, so it belongs in Trail itself rather than a plugin. Proposal,
to settle:

- In search mode, a prefix (the maintainer suggested `@`) switches from "this folder" to
  "everything below this folder". `@` already names bookmarks in destinations, so the
  prefix may need to be another character; to decide.
- The walk runs in a worker and results stream in as they are found (invariant 1), ranked
  by a fuzzy matcher (`nucleo`, the one Helix uses) and walked with `ignore` (ripgrep's
  walker), which skips what `.gitignore` and hidden-file settings exclude, so
  `node_modules` and `.git` do not drown the list. A cap on entries keeps a search from
  `C:\` bounded.
- `Enter` goes to the pick's folder and selects it, counted as a jump, so `U` returns.
- Two new dependencies, to justify in the commit as `CLAUDE.md` §5 asks.

**Built 2026-12-23** (`app/deep_search.rs`), as proposed, with the open point settled by the
implementer since the maintainer asked for the plan to be finished without them: the prefix
is `@`, the maintainer's suggestion. In search mode it cannot be confused with a bookmark,
which only destinations take. A query that really starts with `@` in the current folder is
the one thing given up. Details:

- `ignore` (0.4.32, the newest that builds with the crate's minimum Rust) walks on the
  blocking pool, honouring `.gitignore` even outside a repository, and skipping hidden
  entries unless hidden files are shown. `nucleo`'s threaded matcher (two threads) ranks
  the paths as they arrive; the event loop takes its progress on `WorkerMsg::DeepSearchTick`.
- The list shows the best 500; the status bar counts all matches and paths walked.
- `Enter` on a match always goes to its folder and selects it, a folder match included,
  rather than opening a file in the editor as `/` does.

**The maintainer's test, 2026-12-23.** In a large folder typing froze, and even `Esc` took
4–5 seconds, until the walk reached 200 000 paths. Cause: nucleo calls its notify function
for every path pushed, each queued a `DeepSearchTick`, and the event loop drains the
worker queue before it reads a key, so the keyboard waited for the walk. Fixed before
release: wake-ups are limited to one queued at a time and one per 50 ms while walking, the
loop's own look at the matcher no longer waits, and a stopped search is dropped on the
blocking pool (dropping nucleo can wait up to a second for its threads).

The alternative, an fzf plugin, needs the plugin API (`feat/plugins`, not yet on `main`) to
gain a way to run a command, read what it prints and navigate there. It would serve people
who already have fzf, but not anyone else, and on Windows it runs through ConPTY.

**Git.** The maintainer's view, 2026-12-23: git actions (staging, committing) are outside
"navigation first" and suit a plugin, or `!git` and tools such as lazygit. What stays in
Trail is information that helps choosing where to go: the status marks in the list and the
`gi` view (§2.32).

### 2.40 Programs stop taking `Enter` in a tab where Trail has run

Reported by the maintainer 2026-12-23, in WezTerm and in Windows Terminal, on Windows.

**What happens.** Opening three files from Trail at once left `nvim` unusable: no command,
no mode change. Afterwards `nvim` failed the same way when started from the shell in that
tab. Later, `:!python` would not take input either (it did see `Ctrl+C`), and neither would
`:!nvim`. In Windows Terminal `nvim` opened from Trail mostly worked, but `Enter` did
nothing, so `:q!` could not be run; `python` failed there too. The deciding observation:
`nvim` and `python` work normally in any tab, WezTerm or Windows Terminal, **where Trail has
not been run**.

**Suspected cause, not confirmed.** Since v1.15.2 (§2.28.1) Trail writes
`shell_exec::RECLAIM_KEY_REPORTING`, `CSI = 0 ; 1 u` (kitty keyboard flags off) and
`CSI ? 9001 h` (win32-input-mode on), at startup and after every external command, and never
writes `CSI ? 9001 l`, not even on exit. The mode belongs to the terminal tab, so it outlives
Trail. In win32-input-mode the terminal sends every key as `CSI Vk ; Sc ; Uc ; Kd ; Cs ; Rc _`,
which only a console layer that asked for that mode can turn back into keys. Since the
maintainer renamed WezTerm's bundled `conpty.dll` and `OpenConsole.exe` (§2.28.1), WezTerm
uses the console layer built into Windows; if that one does not expect the mode, a program
gets the sequences as text, and `Enter` is the first key anyone notices missing. `Ctrl+C`
still works because it reaches the program as a signal, not a key. It fits every
observation, including a shell started after Trail exits. It does not yet explain why
opening three files was the moment it began, nor exactly why Windows Terminal, whose console
layer does ask for the mode, also lost `Enter`.

**Test for the maintainer**, in a tab where the problem shows: run
`Write-Host -NoNewline "`e[?9001l"` (switches the mode off), then `python`. If `Enter` works
again, this is the cause. Then try `Write-Host -NoNewline "`e[?9001h"` in a fresh tab and
`python` again: if that breaks `Enter`, it is confirmed both ways.

**Confirmed 2026-12-23:** in an affected tab, `CSI ? 9001 l` brought `Enter` back, in
`nvim` and in Windows Terminal too.

**Fix, shipped in v1.19.4 after the maintainer's test passed:**
`shell_exec::release_key_reporting` writes `CSI ? 9001 l` before `run_external` hands the
terminal to a program (`!`, `o`, the editor), at Trail's exit and in the panic hook. The mode
goes back on only when Trail takes the terminal back (`reclaim_key_reporting`, unchanged), so
Trail's own `Ctrl+.` keeps working.

### 2.41 Trail flashes on every `o`

Reported by the maintainer 2026-12-31. **Cause, found by reading the code, not fixed yet.**
`Action::OpenWithOs` (`actions/mod.rs`) queues a `RunExternal`, the same path as `!`. So
`shell_exec::run_external` leaves the alternate screen, which shows the shell's screen, and
leaves raw mode. It then runs `cmd /C start "" <path>` (`open` on macOS, `xdg-open` on
Linux), which returns at once because the handler opens its own window. Trail then re-enters
the alternate screen, and `main.rs` calls `terminal.clear()` and redraws everything. Two
flashes, each a few milliseconds: the shell's screen, then a blank one before the redraw.
None of it is needed: the handler draws nothing in the terminal.

**Fixed 2026-12-31, not yet released** (`actions/os_open.rs`, `decisions.md` D-605), as
proposed below, except on a Unix without a desktop session, where `xdg-open` may run a
terminal program and still gets the terminal.

**Fix, proposed.** Start the handler without handing over the terminal: stdin, stdout and
stderr set to null, on Windows with `CREATE_NO_WINDOW` (`CommandExt::creation_flags`,
which is safe code), and waited for on the blocking pool so a failure still reaches the
status bar and the exit summary's open count. `xdg-open` can print errors, which then go to
the log instead of the screen.

### 2.42 A folder's date is not its newest file's

Reported by the maintainer 2026-12-31: the details column (`m`) and the `modified` sort show
a folder date that matches no file inside it, or not the newest.

**Cause, confirmed on this machine.** Trail shows the folder's own modified time, as the
filesystem records it (`Entry::metadata` from `DirEntry::metadata`, `app/state.rs`), and the
sort reads the same value (`sort::modified_of`). Explorer and `ls -l` show the same date. On
NTFS, measured 2026-12-31, it changes **only** when an entry directly inside the folder is
created, deleted or renamed:

| Done inside `sub` | `sub`'s date |
|---|---|
| edit `sub\file.txt` in place | unchanged |
| create a file in `sub\deep` | unchanged |
| create `sub\new.txt` | changed |

So the date is the last time the folder's own list of names changed. A file created there
can match it (the "date from an item inside" the maintainer saw), but editing a file, or
anything one level deeper, never moves it. Editors that save through a temporary file and a
rename do move it, so whether an edit counts depends on the editor.

**Decided 2026-12-31 by the maintainer: kept.** Trail agreeing with Explorer and `ls` is the
expected behaviour; the user guide now explains the date, and `decisions.md` D-401 gives the
reasons the operating system works this way. The option turned down was to show the newest
date found inside. The second means reading every folder
below each listed folder: a worker job, with a limit for very large trees, the date filled
in when it arrives, and the `modified` sort re-ordered as dates come in.

### 2.43 `gi` shows a different commit than `git log`

Reported by the maintainer 2026-12-31 (found by comparing with another tool; git itself is
the reference, `decisions.md` D-101).

**Cause, confirmed.** `git_log::walk` follows only first parents
(`ancestors().first_parent_only()`). A change made on a branch and merged reaches the
trunk's first-parent line in the merge commit, so `gi` names the merge. `git log -- <path>`
follows the parent the file came from and names the commit that really made the change. Measured on one of the maintainer's repositories (69 merges in 250
commits): 53 of 60 sampled files get a different commit from `gi` than from `git log`.

**Fixed 2026-12-31, not yet released** (`git_log::unchanged_parent`), as proposed below; a
test builds a repository with a merge and checks each answer against `git log` itself.

**Fix, proposed.** Walk the way `git log` simplifies history for a path. At each commit,
if any parent holds the same object at the path, move to that parent: the commit did not
change it. A commit that differs from every parent made the change. That is a single path
through the history, no more work than today's walk. A merge that differs from all of its
parents (a conflict resolved by hand) is named, as `git log` names it.

---

### 2.44 What navigation means in Trail, and what is outside it (items 58, 59)

Raised by the maintainer on 2026-12-31. Their words, condensed:

- Trail's principal task is to navigate the filesystem; every other feature should support
  it. Some today do not strictly: the terminal panel, `gi`, file and image preview.
- Tool integrations started as an idea of using **fzf** and **git** inside Trail when they
  are installed. fzf became `/@` (through a dependency in Trail's code); git became `gi`.
  (Checked 2027-01-01: `/@` never runs fzf; it uses the `nucleo` and `ignore` libraries, so
  it is not an integration.)
  The git idea was a direct integration so git could be used inside Trail, and it spread
  gradually into several features. Integrations need not stop at fzf and git, but the
  primary task limits them.
- Git is the source of truth only in git-related features, not across Trail (D-101).
- Without a clear line, new features can pull Trail away from navigation. Features outside
  it might move to plugins, which would need a much larger plugin API.

The agreed order:

1. **Define navigation in Trail.** Only `h` `j` `k` `l`, or also bookmarks, tabs, `:cd`,
   the anchor, search, history?
2. **Sort every feature** against that definition: navigation, supports navigation, or
   unrelated.
3. **Decide what happens to the unrelated ones:** kept in the core, moved to plugins, or
   removed. This step decides whether moving them to plugins is feasible, and how much the
   plugin API must grow.
4. **A rule for integrations** (fzf, git, others): when a tool earns a place in the core.

**Outcome, 2026-12-31.**

1. **Defined** (D-104): navigation is changing where you are or what you are pointing at.
   What makes it easier without being part of it (details, git marks, search, the folder
   preview) is what navigation *draws on*.
2. **Sorted** by a ranking rather than feature by feature (D-105): moving; what informs
   moving; file management; workspace features. The rule: navigation has the highest
   priority, and no feature may make anything ranked above it slower or harder. It replaces
   "every other feature exists to support navigation", which a workspace cannot honour.
3. **Nothing moves to plugins** (D-107): the rule asks features not to get in the way, not
   to be navigation. Effort goes to navigation before new features (D-106).
4. **Integrations** (settled 2027-01-01, D-108): an integration earns its place when it
   serves navigating, inspecting or acting (the maintainer's criterion), uses what Trail
   knows in a way `!tool` cannot, is optional, and obeys D-105's rule. Features built on
   libraries compiled into Trail (`/@`, git marks) are not integrations.

## 3. Sequencing

This was the order used, and it held up: 1 and 2 first, both small, and 1 a prerequisite
for reporting anything else sensibly. Then 4, 5, 6 and 8 — independent UI work. Then the
control-character fix, which is what made it safe to drop the per-frame clear, and only
then the rest of 3. Finally 7, 9 and 10, each of which adds a config key or a dependency.

Every config key added here touches all six places in `CLAUDE.md` §5, and every new
binding or command touches `keymap.rs`, `docs/user_guide.md` and the `README.md` key
table.

---

## 4. Version impact

New config keys with behaviour-preserving defaults are MINOR under `docs/release_process.md`
§7. Two of these defaults do **not** preserve behaviour — `delete_mode = "trash"` and a
non-`never` `shell_pause` — so the release that carries them is a MINOR at least, and the
notes have to say that `dd` now goes to the recycle bin.

The second round is MINOR throughout. v1.8.0's four `[navigation]` keys all default to
what v1.7.2 did (`sort_by = "name"`, not reversed, directories first, no details column),
and its seven new bindings are additions rather than changes — `s` was unbound, and so was
`m`. The one thing worth a line in the release notes is that `s` is now a **prefix**: a
user who had bound `s` to something of their own in `[keymap.navigation]` keeps it, since
a configured single-key binding is resolved before the prefix check, but a binding that
*starts* with `s` and is longer now shares the prefix and should be checked.

Of the two planned items, the scroll margin is MINOR (`scroll_margin` defaults to a value
that changes the current behaviour, so it leads the notes, with `0` documented as the way
back). The plugin API is MINOR as long as it only adds functions; letting hooks run off
the UI thread would change what the API promises about ordering and is the part that could
turn it MAJOR, which is why §2.14 keeps it as a separate decision. Decided 2026-11-03: hooks
stay on the UI thread, so it is MINOR.

The third round is MINOR too, and one of the two is a PATCH under a strict reading.
§2.16's `show_version` is a new key defaulting to `false`, so it adds a capability and
changes nothing — MINOR. §2.17 adds no key, binding, command or flag and restores
something the frame used to show; by the §8 test of whether a user's configuration changes
meaning, that is a PATCH, the same reading that made the v1.8.1 sort badge one. If the two
ship together the release is MINOR, and the notes should say that the path has moved
surface rather than merely reappeared — anyone who had learned where to look will find it
somewhere else.

The fourth round's §2.19 is MINOR: `[[preview.tool]]` defaults to an empty list and
`external_timeout_ms` only matters once a rule exists, so a v1.9.2 config behaves exactly
as before, and `P` was unbound. The `can_handle` signature change is internal — the
plugin API does not expose providers yet — so it does not count. Planned as v1.10.0.

The fifth round is MINOR as long as `Shift`-arrows keep scrolling the preview: `Space`, `v`,
`@` and the `p` prefix are all unbound today, and `:mv @name` gives a meaning to a spelling
that resolved to nonexistent folders before. Two things belong in the notes even then: `p` is
now a prefix, and `:mv`/`:cp`/`dd` act on the marks whenever any exist. Taking
`Shift-↓`/`Shift-↑` for selection (§2.20) changes a default binding, which makes that release
**MAJOR** — v2.0.0.

The sixth round's §2.24 is MINOR, and shipped as v1.14.0: `t` is unbound today, no existing key changes meaning, and
nothing on screen changes until `t` is pressed.

The seventh round's §2.25 is MINOR, and shipped as v1.13.0: `r` exists only on the result block, no Navigation Mode key
or config key changes, and `shell_pause` keeps its meaning.

The eighth round is MINOR, and shipped as v1.15.0. §2.26's `exit_summary` defaults to `off`, so nothing prints
unless it is turned on, except the line that explains a wait for an unfinished copy. The
release notes should mention that line. §2.27 changes only what an existing counter says.

---

## 5. Deferred, and why

### 5.1 `:set` persistence

`set_value` only mutates the in-memory config; nothing writes `trail.toml`, and
`configuration_guide.md` already documents that. Auto-writing on every `:set` would
serialize the config back and erase the comments in it, which here are the documentation
of each trade-off. If persistence is wanted, it should be an explicit `:set!` or
`:config write` built on `toml_edit` so comments survive. **Answered 2026-10-19: `:config write`**, which
writes the session's `:set` changes into `trail.toml` and keeps its comments.

### 5.2 A second window for commands

> **Decided 2026-10-08:** the third option, an embedded terminal, as a VS Code-style
> panel at the bottom holding several interactive shells. The product spec is
> [`terminal_panel.md`](terminal_panel.md); the text below is the original triage.

> **Resurfaced 2026-09-29**, in the same words: *"could it be possible to start a new
> window where to input commands instead of exiting trail? just as vscode"*. Re-checked
> against the code and nothing below has changed — the three options are still the three
> options, and the decision the second one needs has still not been made. The `vscode`
> comparison does sharpen it: what VS Code has is a **dockable panel**, which is the
> second option, not a detached window. If this is wanted, the thing to settle is where
> that panel lives — a third pane splitting the preview, or a mode that takes the whole
> screen below the nav panel — and everything after that is ordinary work.


Trail does not exit to run `!` — it suspends, swapping out of the alternate screen and
back. Three ways to get the effect asked for:

- Spawn a detached terminal window (`wt.exe`, `start`, `open -a Terminal`): platform
  specific, loses stdin, and Trail can never learn that the command finished.
- Capture stdout/stderr in a worker and show it in a pane: works within the current
  architecture and keeps the UI thread free, but only for non-interactive commands, and
  it needs a home in the UI that the preview pane cannot provide (the next selection
  change would overwrite it).
- Embed a PTY pane (`portable-pty` plus a VT parser): this is writing a terminal emulator
  inside Trail.

The second is the realistic one, and it needs a decision about a new pane or mode before
it can be built. §2.7's pause covers the immediate need for interactive commands.

### 5.3 Marking entries for bulk operations

> **Promoted 2026-10-18** to planned work as [§2.20](#220-marks-visual-mode-and-copy--move-here),
> which answers the questions below. The text is the original triage.

`:mv *.md notes` now covers the common case, but the general feature is a mark set:
`Space` to mark, marks shown in the listing, and `:mv`/`:cp`/`dd` acting on them. That
makes globs optional sugar and covers the cases a pattern cannot express — "these four,
not those two". It needs decisions about the marking key, how marks survive navigation and
whether a marked delete confirms once or per entry, so it is a feature rather than a fix.

### 5.4 Stray characters on `.png` and `.bbmodel`

Reported as characters appearing outside the preview, cleared by any redraw, reproducing
on `.png` and `.bbmodel` but not `.jpg`. One cause was provable and is fixed: preview text
was rendered without stripping control characters, and `preview::provider::sanitize` now
replaces them. That covers `.bbmodel`, which is text. The `.png` half is not covered,
because it depends on which terminal was in use — inline-image protocol detection
floors at Halfblocks in Windows Terminal, which is safe, but resolves to iTerm2 in the
VS Code terminal, whose base64 payload prints as garbage where it is unsupported. Settling
it needs the terminal the artifacts were seen in; the image matrix is listed as
untestable in `CLAUDE.md` §9 for exactly this reason.

### 5.5 `Tab` may leave the preview blank between tabs on the same place

Found while building the tab panel (§2.24), by reading the code; it has not been reproduced by
running Trail. Switching tabs empties the preview (`restore_from_active_tab`), and `handle_key_event`
in `src/main.rs` asks for a new one only if the directory or the selection changed. So with two tabs
on the same directory and selection, `Tab` and `Shift-Tab` should leave the preview blank until the
selection moves.

**Answered 2026-11-03: left as it is.** The maintainer considers it no big deal. The panel's `Enter`
does not have the problem: it is in `forces_preview_refresh`, and adding the two switch actions there
is the whole fix if this is ever wanted.

---

## 6. Already resolved

Kept so a resurfacing note can be checked rather than re-triaged.

| Note | Resolution |
|---|---|
| `j`/`k` moved the selection instead of typing into a search | Search mode types every bare character; arrows and `Ctrl-n`/`Ctrl-p` move (`14b4658`) |
| `Shift-Tab` did nothing | Windows reports it as `BackTab`, which matched no binding; both spellings now resolve to `shift-tab` (`2875c74`). Invisible until §2.6 lands |
| `yr` and `yn` copied the same string | `yr` is relative to the launch directory, not the browsed one (`e399247`) |
| No way to yank a file's content | `yc`, natively — no plugin needed (`e399247`) |
| Windows paths carried `\\?\` | `src/pathfmt.rs` decides the spelling once; `cwd` holds the plain form |
| Syntax highlighting held the selection back; large HTML loaded while large Markdown froze | Every text preview is deferred to the worker with a `Loading` placeholder and a generation guard |
| Does `:set` rewrite the config file? | No. It is session-only, and documented as such |
| Trail panicked at start on Hostinger shared hosting: `failed to spawn tracing-appender non-blocking worker thread`, `Os { code: 11, kind: WouldBlock }` (found 2026-11-22) | The account (EL9, CloudLinux-style limits) could start about 80 threads, measured with Python; `ulimit -u`, `/proc/self/limits` and cgroups all said "unlimited", because that cap lives outside them. The server had 48 cores, and `#[tokio::main]` started a worker per core, so the next thread, the log writer's, was refused, and `tracing_appender::non_blocking` panics on a refused thread. Fixed in v1.15.0 (`1e3caff`): `src/runtime.rs` caps Tokio at 4 workers and 32 blocking threads, and `src/logging.rs` replaces tracing-appender with a writer that returns the error, so Trail runs without a log instead. Tokio itself survives a refused thread once it has one running. Not reproduced locally; confirmed only by the arithmetic and the user's report |
| The x86_64 Linux build warned ``weak version `GLIBC_2.39' not found`` on the same host (glibc 2.34) | Built natively on `ubuntu-latest` (26.04), it asked for the runner's glibc; the loader only warns about a weak version, which is why Trail got as far as the panic above. Fixed in v1.15.0 (`c16ad3e`): both Linux targets build in `cross`'s container (now 2.18), and `.github/scripts/check-glibc-ceiling.sh` fails the release, and the `linux-glibc` CI job any push, above 2.28 |
| A second account on an Arch machine crashed at start: `initializing rolling file appender failed: ... failed to create log file ... PermissionDenied` (found 2026-12-12, users `weedon` and `l`) | Every account logged to the same `/tmp/trail.log`. The first to run Trail after a boot created it (`weedon`, mode 644), and `fs.protected_regular=1` refused it to `l`, whose v1.14.1 panicked in tracing-appender; v1.15.0 ran without a log instead. Seen as "worked many times, then broke" because whoever runs first after a boot is unaffected. The owner's log was readable by every account. Fixed in v1.15.1 (`d4fbbea`): `paths::log_dir` is the user's own state directory (`~/.local/state/trail` on Linux), the file is created 0600 on Unix and emptied at launch past 1 MB. Confirmed on the machine with `stat` and `touch -a` as `l` |
| After upgrading, a wrapper renamed to `tt` by hand turned back into `trail`, yet `tt` kept working until the next login | Not a Trail bug: the install script overwrites the wrapper file, and a shell that already sourced it keeps the old function in memory until it exits. Documented in v1.15.1: rename with `alias tt=trail` after the `source` line, never by editing the wrapper (`docs/installation.md`, "Using another name than `trail`") |
