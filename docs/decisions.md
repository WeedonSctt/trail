# Trail — Decisions, and why they were made

Every decision that shapes how Trail behaves, how it is built, or how the project is run, with
the reasons behind it. Other documents say *what* Trail does; this one says *why*, so a choice
can be questioned on its merits rather than guessed at, and so a choice made without the
maintainer is visible as such.

Started 2026-12-31, at the maintainer's request, after `gi` was found naming merge commits: a
choice the agent had made while building it, recorded in passing and never put to the
maintainer (D-501).

## How to use this document

- **Every new decision gets an entry here, in the same change that acts on it**: a design
  question settled, a behaviour kept on purpose, a dependency chosen, a rule adopted.
  Decisions recorded elsewhere before this document existed are gathered below, briefly, with
  a link to the full discussion.
- **Who decided** is always stated: *the maintainer*, or *the agent* (the AI assistant doing the
  work). A decision the agent made alone is marked **not reviewed** until the maintainer
  confirms it, and the agent mentions it in its report so it can be.
- **Decisions are not deleted.** One that is replaced is marked *superseded*, with a link to
  the entry that replaces it, so the history of a choice stays readable.
- Entries are numbered by area (D-1xx, D-2xx, …), and numbers are never reused.

Entry format:

> **D-NNN Title** — *date, who decided, status*
> **Decision.** What was chosen.
> **Why.** The reasons.
> **Cost / rejected.** What it gives up, and the alternatives turned down.
> **Details.** Where the full discussion lives.

---

## 1. Principles

**D-101 Git is the source of truth for anything git-related** — *2026-12-31, the maintainer*
**Decision.** Where Trail shows what git knows (the `gi` view, the status marks), it shows
what git itself would answer. If Trail and git disagree, Trail is wrong.
**Why.** `gi` is a git integration inside Trail, not a history tool of its own. What it
shows is what git knows, so the reference is git itself (`git log`, `git status`), not any
other tool built on it. An answer that differs from git's is a bug, however defensible.
**Scope.** Only git-related features. It is not a global statement: most of Trail has
nothing to do with git (the maintainer, 2026-12-31).
**Details.** D-501, D-502; `upcoming_features.md` §2.43. Where git integration fits in Trail
as a whole is part of the open question of what counts as navigation (item 59).

**D-102 Trail is navigation first; git actions stay outside it** — *2026-12-23, the maintainer*
**Decision.** Staging, committing and other git actions are not built into Trail. They suit a
plugin, `!git`, or tools such as lazygit. What stays in Trail is git information that helps
choosing where to go: the status marks in the list and the `gi` view.
**Why.** Trail replaces `cd`/`ls` in a hot path. Each feature outside navigation is weight
on that path, and good tools for git actions already exist.
**Details.** `upcoming_features.md` §2.39 (*Git*).

**D-103 Where Trail meets the operating system, it behaves like the operating system's own
tools** — *2026-12-31, the maintainer (stated for folder dates, D-401)*
**Decision.** Where the operating system already defines something (a folder's date, what
`o` opens), Trail shows it as Explorer, Finder or `ls` would, rather than reinterpreting it.
**Why.** Users compare Trail with those tools, and a Trail that disagrees with all of them
looks wrong even when its own answer is defensible.
**Details.** D-401.

**D-104 What navigation is** — *2026-12-31, the maintainer and the agent*
**Decision.** Navigation is changing where you are (the directory) or what you are pointing
at (the entry). Both files and folders are part of the filesystem, but you can only be *in*
a folder; a file can only be pointed at. So there are two kinds of movement, both
navigation: changing location (entering and leaving folders, `:cd`, bookmarks, history
jumps, switching tabs) and changing position (moving the selector within a folder).
**What navigation draws on.** Features that make navigating easier without being part of
it: details (sizes, dates), git marks, search, the folder preview. The test is *could you
still navigate without it?* Without moving, no; without these, yes, only less easily. For
priorities they count with navigation, below moving itself (D-105).
**Why.** A definition is needed to apply the rule of D-105. A broader one (navigation as
the whole act: looking, deciding, moving) was considered and liked, but it stretches: almost
everything on screen helps decide, so most inspecting features could claim to be
navigation, and the rule would stop deciding anything. What the broad view gets right,
that looking and deciding are tied to moving, is kept by "what navigation draws on".
**Rejected.** Navigation as only `h` `j` `k` `l`; navigation as the whole act.
**Details.** `upcoming_features.md` §2.44.

**D-105 The ranking of Trail's features, and the rule over it** — *2026-12-31, the
maintainer and the agent*
**Decision.** Trail is a workspace (navigating, inspecting and acting on the filesystem),
and its features rank:
1. **Moving**: changing where you are or what you are pointing at. It never waits on
   anything.
2. **What informs moving** (what navigation draws on, D-104): details, git marks, search,
   the folder preview. It may arrive late, but never holds a move.
3. **File management**: acting on what you have navigated to (copy, move, delete, rename,
   marks, yanks).
4. **Workspace features**: the terminal panel, the editor, `gi`, file and image preview,
   commands.

Tiers 1 and 2 together are "navigation" for priorities. The rule:

> **Navigation has the highest priority. No feature may make anything ranked above it
> slower or harder.**

**Why.** The old principle, "every other feature exists to support navigation", is false for
a workspace: copying a file or the terminal panel does not help anyone move. Asking every
feature not to get in the way of those above it is true, and can be checked feature by
feature. "Moving never waits" is what `CLAUDE.md` §4's first invariant (the UI thread never
blocks) already enforces: git, previews and images arrive from the background.
**Replaces.** The principle line in `README.md` and `trail.md`, which now state this rule.
**Details.** `upcoming_features.md` §2.44.

**D-106 Work on navigation comes before new features** — *2026-12-31, the maintainer*
**Decision.** Since navigation is the primary task, effort goes first to navigating well
(speed, correctness, reach), not to adding features.
**Why.** New features, each reasonable on its own, are how Trail would drift from its
primary task.

**D-107 Features are not moved out of Trail to satisfy the principle** — *2026-12-31, the
maintainer*
**Decision.** Features outside navigation (the terminal panel, `gi`, previews) stay in
Trail; none is moved into a plugin to keep the core navigation-only.
**Why.** With the ranking of D-105, the principle no longer requires every feature to be
navigation, only that none gets in its way. Moving the terminal panel or image preview to a
plugin would also need a plugin API nearly as large as Trail itself.
**Cost.** The core stays larger than a navigation-only tool would be. D-105's rule is what
keeps that weight off navigation.
**Details.** `upcoming_features.md` §2.44.

**D-108 When a tool integration earns a place in Trail** — *2027-01-01, the maintainer and
the agent*
**Decision.** An integration is a Trail feature built on an outside program the user
installs (git, today, for `gi`'s history). It earns its place only if it passes all four:
1. **It serves one of Trail's three capabilities**: navigating, inspecting or acting on the
   filesystem. This is the maintainer's criterion, and the first test.
2. **It uses what Trail knows, in a way `!tool` cannot**: the current folder, the entry
   pointed at, the marks, the list. `gi` shows the history of the entry pointed at, in the
   status bar. A feature that would only run the tool on the selected file and show its
   output is already `!tool`, and gets no place.
3. **It is optional.** Trail works fully without the tool installed; its absence costs no
   error at startup and no delay.
4. **It obeys D-105's rule.** The tool never makes anything ranked above the feature slower
   or harder: it runs in the background, and moving never waits for it.
**Why.** The first test alone lets almost anything in: nearly every command-line tool helps
*acting* on files (a video converter, an image resizer). Tests 2 to 4 are what git already
meets, and what separates an integration from running a command.
**Not integrations.** A feature built on a library compiled into Trail needs nothing
installed, so it is ordinary code, judged by D-105 alone. `/@` is one: it ranks with
`nucleo` and walks with `ignore`, both dependencies, and never runs fzf (D-205). Git marks
are another: they come from `gix`, built in, not from the git program.
**Details.** `upcoming_features.md` §2.44, step 4.

---

## 2. Navigation and listing

**D-201 Sort order: largest and newest first; reverse does not move the folders** — *v1.8.0,
the agent, in the implementation plan*
**Decision.** `size` and `modified` sort largest and newest first, as `ls -S` and `ls -t` do.
`sort_reverse` flips the order but leaves `dirs_first` alone. Name order, case-insensitive,
breaks every tie. There is no `created` sort.
**Why.** Grouping and ordering are separate questions. `Metadata::created` fails on many Unix
filesystems, so a `created` sort would work on Windows and silently tie everything on Linux.
**Details.** `trail_implementation_plan.md`, Decision Log, "Directory-first sort tie-break".

**D-202 `U` returns from jumps, through a jump list separate from the history** — *2026-10-19,
the maintainer (the key chosen by the agent)*
**Decision.** Long moves (`:jump`, `:cd`, a search pick) are recorded in a jump list, and `U`
walks back through it. `u` keeps stepping through every folder entered.
**Why.** The maintainer's example: jump to a bookmark, wander three folders on, and one key
should return to where the jump started. `U` was free, and it is a plain letter on every
keyboard layout.
**Details.** `upcoming_features.md` §2.23.

**D-203 `:cd -` toggles between two folders** — *2026-12-23, the maintainer kept it*
**Decision.** `:cd -` goes to the folder the current one was entered from, so repeating it
toggles between the two.
**Why.** It is what `cd -` does in a shell, and `u` already steps back through the history.
**Details.** `upcoming_features.md` §2.38.

**D-204 A search pick selects a folder; `:cd` enters it** — *2026-12-23, the maintainer kept it*
**Decision.** `Enter` on a `/@` match goes to the match's parent and selects it, even when it
is a folder. `:cd <folder>` enters the folder.
**Why.** A search result is "find this thing", so Trail goes to where it is. A typed path is
"take me there".
**Details.** `upcoming_features.md` §2.39.

**D-205 The `/@` search prefix is `@`** — *2026-12-23, the agent (the maintainer's suggestion),
not reviewed*
**Decision.** In search mode, a query starting with `@` searches everything below the current
folder. It walks with `ignore` (honouring `.gitignore`) and ranks with `nucleo`.
**Why.** It was the maintainer's suggestion. In search mode it cannot be confused with a
bookmark, which only destinations take.
**Cost / rejected.** A query that really starts with `@` in the current folder is given up.
An fzf plugin was rejected: it needs plugin API features that do not exist yet, and it serves
only people who have fzf.
**Details.** `upcoming_features.md` §2.39.

**D-206 `:anchor` is per tab, and does not change where `Ctrl+C` leaves the shell** —
*2026-12-22, the maintainer (key and config name chosen by the agent)*
**Decision.** Each tab has its own anchor by default (`[navigation] anchor_scope`). `Ctrl+C`
still leaves the shell where it was. The key is `ga`.
**Why.** The maintainer keeps one tab per project, and each wants its own base. `Ctrl+C`
means "leave without moving the shell", and `q` already leaves it wherever Trail is.
**Details.** `upcoming_features.md` §2.35.

---

## 3. Status bar and messages

**D-301 Errors stay; other messages stay at least 3 seconds; `:messages` keeps the last 20** —
*2026-12-23, the maintainer*
**Decision.** An error stays until `Esc` or the next message. Other messages survive keys for
about 3 seconds, then go at the next key. `:messages` lists the session's last 20.
**Why.** A message cleared by the very next key, even `j`, was easy to lose before reading it.
**Details.** `upcoming_features.md` §2.37.

**D-302 The status bar shows one thing at a time, until its redesign** — *2026-12-23, the
maintainer*
**Decision.** With `gi` on, or a message showing, the search text and the mark count are
hidden. This is left as it is until the status bar is redesigned.
**Why.** Fixing each case alone would be redone by the redesign.
**Details.** `upcoming_features.md` item 49.

---

## 4. Files and folders

**D-401 A folder's date is the one the filesystem records** — *2026-12-31, the maintainer*
**Decision.** The details column (`m`) and the `modified` sort use the folder's own modified
time, exactly as Explorer and `ls -l` show it. Trail does not replace it with the newest date
found inside.
**Why the operating system works this way.** A folder is stored as a list of names, each
pointing to a file or folder. Its modified time records when *that list* last changed, the
same way a file's time records when its own contents last changed. So the folder's time moves
when an entry directly inside it is created, deleted or renamed, and not when a file inside
is edited or a subfolder's contents change (measured on NTFS, `upcoming_features.md` §2.42).
Every major filesystem does this, and POSIX requires it, for four reasons:
1. **Cost.** If an edit also updated the folder, it would have to update every folder above
   it, up to the root: each write to a file would become a write to every ancestor, and every
   program writing anywhere on the disk would contend for the same root folder.
2. **A file can live in several folders.** With hard links (on NTFS too), one file has more
   than one parent, and on Unix a file does not even record which folders hold it. "The
   folder that contains this file" is not a single thing the system could update.
3. **Tools rely on it.** Backup and sync tools, `make`, and mail programs check a folder's time
   to learn cheaply whether names were added, removed or renamed in it, without reading it.
4. **Compatibility.** Programs written for one system expect the same meaning on the others.
**Why Trail keeps it.** The maintainer's call: after years of Windows they had not noticed the
behaviour, and Trail agreeing with Explorer and `ls` is the expected behaviour, not a bug
(D-103).
**Cost / rejected.** Showing the newest date inside was rejected. It would mean reading every
folder below each listed folder, in the background and with a limit for large trees. Dates
would arrive late, the sort would re-order as they came in, and Trail would disagree with
every other tool. The user guide explains the date instead.
**Details.** `upcoming_features.md` §2.42; `user_guide.md`, Display Options.

**D-402 Delete goes to the recycle bin by default** — *after v1, the agent, in the
implementation plan*
**Decision.** `[general] delete_mode = "trash"` uses the platform's recycle bin through the
`trash` crate; `permanent` keeps the old behaviour.
**Why.** A Trail-owned trash folder would have to solve name collisions, moves across drives,
unbounded growth and a purge policy. The desktop's own bin has solved all of them, with a UI
the user already knows for restoring.
**Cost / rejected.** A new dependency. Space is not freed until the bin is emptied. A path the
bin refuses (network shares) is reported as an error, never deleted permanently instead.
**Details.** `trail_implementation_plan.md`, Decision Log.

**D-403 `:rename` keeps the extension unless a new one is given** — *2026-12-21, the maintainer*
**Decision.** `:rename foo` on `notes.txt` gives `foo.txt`. The last unescaped dot starts a new
extension, and `\.` is a plain dot.
**Why.** Renaming should not mean retyping the extension.
**Details.** `upcoming_features.md` §2.29.

**D-404 Delete runs in the background with progress; an item is every file, folder and link** —
*2026-12-21, the maintainer; details by the agent, confirmed in the maintainer's test*
**Decision.** Delete runs on the worker pool and reports progress. The prompt does not wait for
the count. A permanent delete walks the tree itself so it can report as it goes.
**Why.** A large delete froze Trail, against invariant 1.
**Details.** `upcoming_features.md` §2.30.

**D-405 Copies: `Ctrl-c` while waiting at exit is left to the OS; only moves to another drive
are measured** — *2026-11, the agent, not reviewed*
**Decision.** Quitting during a copy waits, and `Ctrl-c` then ends the process, possibly
leaving one file half-written at the destination. The progress bar measures bytes only for
entries going to another drive. Files of 4 MB or more are copied in chunks.
**Why.** A clean stop needs a handler and a copy that checks for it, which belongs with a
later feature. A same-drive move is a rename, with no bytes to count.
**Cost / rejected.** A chunked copy keeps contents, modification time and the read-only flag,
but on Windows not the hidden, system and archive attributes or alternate data streams.
**Details.** `upcoming_features.md` §2.26, §2.27.

**D-406 A clipboard inside Trail where there is no system clipboard** — *2026-12-21, the
maintainer; details by the agent*
**Decision.** Yanks try the system clipboard, then the terminal's (OSC 52), then a clipboard
inside Trail, which `Ctrl-v` pastes. `[general] clipboard` chooses the route.
**Why.** `ya`/`yn`/`yc` failed over SSH and without a desktop.
**Details.** `upcoming_features.md` §2.31.

---

## 5. Git

**D-501 `gi` walked first parents only** — *2026-12-23, the agent while building, never
reviewed; superseded by D-502 on 2026-12-31*
**Decision.** To find the last commit that changed an entry, `gi` walked back from `HEAD`
through first parents only, comparing the entry's object with the parent's. A change made on
a branch therefore showed as the merge commit that brought it onto the current branch.
**Why it was chosen.** It is the simplest walk: a single line back through history with one
comparison per commit, bounded by the 20 000-commit limit. It answers "when did this reach
my branch", which is how `git log --first-parent` reads a history. The choice was written into
`upcoming_features.md` §2.32 as "a merge counts as the change it brought onto the branch",
but never put to the maintainer as a question.
**Why it was wrong.** Plain `git log -- <path>` names the commit that made the change, so
`gi` disagreed with git on most files in a repository that merges branches (53 of 60 sampled
in one of the maintainer's). That breaks D-101.

**D-502 `gi` names the commit git names** — *2026-12-31, the maintainer; shipped in v1.19.8*
**Decision.** The last commit that changed an entry is the one `git log -1 -- <path>` reports.
**Why.** D-101: git is the source of truth for `gi`.
**How.** Follow history the way `git log` does for a path. At each commit, if any parent holds
the same object at the path, the commit did not change it: move to that parent. A commit
that differs from every parent made the change, including a merge whose conflict was resolved
by hand, which `git log` names too. This is still one path through the history.
A test builds a repository with a merge and checks every answer against `git log` itself.
**Details.** `upcoming_features.md` §2.43; `src/workers/git_log.rs`.

---

## 6. Running programs and the terminal

**D-601 The terminal panel: an embedded terminal, separate from Trail** — *2026-10-08, the
maintainer*
**Decision.** Commands that should not suspend Trail run in a VS Code-style panel of real
shells. The panel and Trail never change each other's folder. The shell gets every key except
a short reserved list. Nothing is started until the panel is first opened.
**Why.** Of the three options (a detached window, captured output, an embedded terminal),
only the embedded terminal keeps interactive programs working and leaves Trail in control.
Starting nothing until it is used keeps Trail's startup cost unchanged for anyone who never
opens it.
**Details.** `terminal_panel.md` §2 and §12; `upcoming_features.md` §5.2.

**D-602 Terminal panel libraries: `portable-pty` and `vt100`, drawn by Trail** — *2026-10, the
agent, recorded in the implementation plan*
**Why.** `portable-pty` is the only maintained crate wrapping ConPTY and openpty behind one
API. `vt100` turns output into a grid, the part of a terminal emulator not worth writing
again. `tui-term` was rejected because its later releases need a second ratatui (`CLAUDE.md`
§9). `sysinfo` answers "is the shell busy?" without `unsafe`.
**Details.** `trail_implementation_plan.md`, Decision Log.

**D-603 Trail hands the terminal's keyboard mode back whenever it hands over the terminal** —
*2026-12-23, the agent, confirmed by the maintainer's test (v1.19.4)*
**Decision.** Trail turns win32-input-mode on only while it has the screen, and off before
running a program, at exit and on a crash.
**Why.** The mode belongs to the terminal tab, so left on it broke `Enter` for every later
program in that tab.
**Details.** `upcoming_features.md` §2.40.

**D-605 `o` runs the OS handler in the background, except on a Unix without a desktop** —
*2026-12-31, the maintainer (the background run); the exception by the agent, confirmed by
the maintainer on 2026-12-31*
**Decision.** `o` starts the system's handler on the worker pool with no terminal attached,
and Trail keeps the screen. A failure still shows in the status bar and the exit summary
still counts the open. On Linux and the other Unixes, when neither `DISPLAY` nor
`WAYLAND_DISPLAY` is set, `o` hands the terminal over as `!` does.
**Why.** The handler opens its own window and draws nothing in the terminal, so handing the
terminal over only flashed the shell's screen. Without a desktop session (over SSH, say),
`xdg-open` may fall back to a program that runs in the terminal, which then needs it.
**Cost / rejected.** Run in the background, the handler cannot ask anything in the terminal;
none of the three does. Running in the background everywhere was rejected for that SSH case.
**Details.** `upcoming_features.md` §2.41; `src/actions/os_open.rs`.

**D-604 On Windows, the cursor is shown for the instant an image is sent** — *2026-12-23, the
agent, confirmed by the maintainer's test (v1.19.5)*
**Why.** ConPTY passes the terminal a cursor position only while the cursor is visible, so an
image sent with Trail's hidden cursor landed wherever the last character had been drawn.
**Details.** `upcoming_features.md` §2.28.6, §2.34.

---

## 7. Plugins

**D-701 Lua through `mlua`, synchronous on the UI thread** — *original design*
**Decision.** Plugins are Lua. WASM (`extism`) is deferred until untrusted third-party plugins
become a real need.
**Details.** `trail_implementation_plan.md`, Decision Log.

**D-702 A plugin may change files, and there is no permission switch** — *2026-11-03, the agent
(the maintainer left it to the agent)*
**Why.** Plugins run in a full Lua with `io` and `os`, so a switch would limit only Trail's
own helpers while leaving the direct route open. Plugins are trusted code, loaded only when
named, the same model as Vim and Neovim.
**Cost / rejected.** A plugin calling `os.remove` skips the recycle bin.
**Details.** `upcoming_features.md` §2.14; `plugin_api_plan.md` §6.1.

**D-703 Hooks stay on the UI thread, stopped past a time budget** — *2026-11-03, the agent (the
maintainer left it to the agent)*
**Why.** Hooks keep their ordering and their read access to the session, and the release
stays MINOR. Slow work goes off the thread through `trail.spawn`.
**Cost / rejected.** The budget cannot interrupt a single blocking call, which still freezes
the frame: an exception to invariant 1 that a plugin author has to choose, documented rather
than prevented.
**Details.** `upcoming_features.md` §2.14; `plugin_api_plan.md` §6.2.

---

## 8. Architecture and dependencies

**D-801 One `WorkerMsg` enum on one channel; workers never draw** — *original design*
**Why.** Every worker reports through one receiver, so the generation guard (invariant 2)
is checked in one place, `workers::merge`, and only the UI thread touches the screen
(invariant 3).
**Details.** `trail_architecture.md` §4; `trail_implementation_plan.md`, Decision Log.

**D-802 Terminal features are detected from environment variables** — *original design*
**Why.** `#![forbid(unsafe_code)]` (invariant 4) rules out querying the tty. Image detection
floors at half-blocks, so an image always shows something.
**Details.** `trail_architecture.md` §7.

**D-803 `gix` for git, `syntect` for highlighting** — *original design*
**Why.** Pure Rust, with no C library to build. `git2` and `tree-sitter-highlight` stay
documented fallbacks if a needed feature is missing.
**Details.** `trail_implementation_plan.md`, Decision Log.

**D-804 The preview scrolls within one capped load; the scroll unit is a logical line** —
*after v1, the agent*
**Why.** `syntect` must parse from the start of the file, so re-reading at an offset would
re-highlight on every scroll. Wrapped lines are measured with ratatui's own wrapper, so the
scroll limit matches what is drawn.
**Details.** `trail_implementation_plan.md`, Decision Log.

**D-805 Tokio capped at 4 workers and 32 blocking threads; logging survives a refused thread**
— *v1.15.0, the agent*
**Why.** Shared hosts cap threads per account (one gave about 80 on a 48-core machine), and
Trail panicked at start there.
**Details.** `CLAUDE.md` §9; `upcoming_features.md` §6.

**D-806 `ratatui` and `ratatui-image` are bumped together or not at all** — *v1.11.1, the agent*
**Why.** `cargo install` ignores the lock file, so a `ratatui-image` that accepts a newer
`ratatui` broke installing from crates.io.
**Details.** `CLAUDE.md` §9.

---

## 9. Releases and the repository

**D-901 Release from `main`, and tag `main`** — *the maintainer and the agent, after v1.7*
**Why.** Releasing from feature and release branches left `main` stranded at v1.2.0 while
v1.7.2 shipped.
**Details.** `CLAUDE.md` §6 and §8.

**D-902 Branches take `main` by merge, never rebase; history is never rewritten** — *the
maintainer and the agent*
**Why.** The maintainer does not use git, so nothing may depend on a force-push being
undone.
**Details.** `CLAUDE.md` §6.

**D-903 Fixes the maintainer must see work go to a test build first** — *2026-12-23, the
maintainer*
**Decision.** A fix that only a real terminal can confirm (images, keyboard modes) is built
on a branch and handed over as a test copy, and released only after the maintainer's test.
**Why.** Those paths cannot be tested automatically (`CLAUDE.md` §5), and one such attempt
(issue 35, first try) made things worse.

**D-904 Linux releases are built in `cross`; macOS on the Intel runner** — *v1.15.0 and
2026-12, the agent*
**Why.** A native build asked for the runner's glibc, too new for Red Hat 9. GitHub's Apple
Silicon runners ran short and cancelled builds.
**Details.** `CLAUDE.md` §9.

**D-905 The crate is `trail-fm` on crates.io** — *the agent*
**Why.** `trail` belongs to an unrelated library.

**D-906 Open branches are not brought up to date after every push** — *2026-12-31, the
maintainer; supersedes the rule in D-902's details*
**Decision.** After a push to `main`, no other branch is merged up to it: not the branches
open today, and not branches made later. A branch catches up only when it is about to land,
or when the maintainer asks. Confirmed by the maintainer for future branches on 2027-01-01.
**Why.** The maintainer's call. Each catch-up cost a merge, conflict resolution and a full
set of checks on a branch that was not landing yet (the last one, into `feat/plugins` at
`ba2bbbd`, needed the background `o` reworked for plugin announcements).
**Cost.** A branch that waits long falls behind and its eventual catch-up is larger, which
is what the old rule was made to prevent: `feat/external-previewers` is already 185
commits behind.
**Details.** `CLAUDE.md` §6.
