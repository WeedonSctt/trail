# Trail — Architecture & Tech Stack

This document translates `trail.md` (the product spec) into a concrete tech stack, process architecture, and program logic, so it can be used as the basis for an implementation plan.

---

## 1. Tech stack

**Language: Rust.** Same lineage as `yazi` and `broot`. Rationale: Trail replaces `cd`/`ls` in a hot path, so startup latency matters; navigation must never stutter, so no GC pauses; filesystem mutation (rename/move/delete) benefits from Rust's safety guarantees.

| Concern | Crate | Purpose |
|---|---|---|
| Terminal UI | `ratatui` | Widget rendering, layout, the three-panel interface |
| Terminal backend | `crossterm` | Raw mode, alternate screen, cross-platform input events |
| Async runtime | `tokio` | Runs the background worker pool without blocking the UI |
| Fuzzy filtering | `nucleo` | Incremental fuzzy filter in Search Mode |
| Syntax highlighting | `syntect` | Text file preview |
| Git status/branch | `gix` (pure Rust) | Repo indicators, branch name, optional status |
| Filesystem watching | `notify` | "Automatic refresh after filesystem changes" |
| Image handling | `image` + `ratatui-image` | Inline pixel preview via Kitty/iTerm2/Sixel, with a Unicode half-block fallback that works everywhere; protocol resolved once at startup from `[preview] image_protocol` |
| Plugin scripting | `mlua` (Lua 5.4, vendored) | User-defined commands and hooks |
| Config | `serde` + `toml` | Keybindings, theme, extension points |
| CLI parsing | `clap` | Initial invocation flags (e.g. `--cwd-file`) |
| Terminal panel | `portable-pty` + `vt100` | Runs each panel shell in a pseudo-terminal (ConPTY on Windows) and keeps its screen; Trail draws the grid itself rather than through a widget crate, so ratatui stays a single version |
| Process table | `sysinfo` | Answers "is this panel shell running a command?" from its child processes, for the quit/close confirmations |

Where the original plan named two candidates (`syntect` or `tree-sitter-highlight`, `gix` or `git2`, `mlua` or `extism`, and Go + `bubbletea` as an alternative to Rust), the table shows the one chosen; the reasoning is in the Decision Log of [`trail_implementation_plan.md`](trail_implementation_plan.md).

---

## 2. Process architecture

Trail runs as a **single OS process** split into two concurrency domains:

- **UI thread** — owns the terminal exclusively (ratatui/crossterm). Nothing else is allowed to write to it. Must never block.
- **Async worker pool** (tokio tasks) — does anything that could be slow: git status, filesystem watching, syntax highlighting, image decoding. Reports results back to the UI thread over `mpsc` channels.

This split exists because the spec requires the interface to stay responsive ("Large files may display only an initial portion... to maintain responsiveness", "Automatic refresh after filesystem changes", optional git status) while also doing work that is inherently variable-latency (git, disk I/O, image decode). Mixing the two on one thread would make navigation stutter every time a git status or a large file preview runs.

---

## 3. UI thread

### Responsibilities
Everything in the spec's "Interface," "Navigation," "Filtering," and "Modes" sections lives here.

| Component | Responsibility |
|---|---|
| State manager | Current directory, selection, mode, navigation history stack, tabs |
| Navigation panel | Reads directory entries, renders the list, merges in git badges once workers report them, and draws the optional right-flushed details column (`[navigation] entry_details`), which stands down rather than crush names on a narrow panel. Its **borders carry the standing information**: the directory name and the active sort order on top, the full `cwd` below. A border is drawn either way, so none of it costs a screen row, and unlike the status bar none of it is covered by Command Mode |
| Listing scroll (`src/app/scroll.rs`) | Keeps the navigation panel's scroll offset across frames and applies the scroll margin (`[navigation] scroll_margin`), so the selection floats inside the pane rather than being pinned to an edge. The renderer updates it once per frame, because only the renderer knows the pane height; it is keyed by directory, so entering a directory or switching tabs re-centres the selection without any of those paths having to reset it |
| Listing order (`src/app/sort.rs`) | Orders the listing by name, size, modification time or extension, with directory grouping and reversal as separate axes. Held **per tab** on `TabState`, so each tab keeps the order it was left in. Every key comes from the `Entry::metadata` the listing already collected, so a re-sort performs no I/O |
| Config writer (`src/config/persist.rs`) | `:config write`: records each successful `:set` under its full `section.key` name and writes them into the loaded `trail.toml` with `toml_edit`, so only those keys change and every comment survives. Values take the TOML type the shipped default gives the key. With no file loaded it creates one in the config directory and remembers it through `last_used` |
| Mark set (`src/app/marks.rs`) | The entries picked with `Space` for a later paste, move, copy or delete. Held as **paths**, not indices, on `AppState` rather than `TabState` — one set for every tab, surviving navigation, re-sorts and refreshes. Not persisted. A finished move drops the moved entries from it, and any transfer drops entries it found gone |
| Plugin engine (`src/plugin/`) | Runs Lua plugins on the UI thread under a per-call time budget. Reads are `mlua` scoped functions lent `&AppState` for one call; writes are queued as `PluginRequest`s and applied after the call through `actions::apply`, in at most four rounds per event, and held while a prompt or a half-typed command is on screen. Slow work leaves the thread through `trail.spawn` (`jobs`: async child processes, stopped at exit, output and result over the worker channel) and command previewers (`CommandPreviewProvider`, results through the generation guard). Design: `docs/plugin_api_plan.md` |
| Metadata formatter (`src/metafmt.rs`) | Single place that decides how a size and a timestamp are spelled for a person, shared by the details column and the binary/image previews so they cannot disagree about the same file |
| Preview panel | Dispatches by entry type to a `PreviewProvider` trait implementation; owns the pane's scroll offset — it records the pane height and clamps the offset each frame, because nothing else knows the pane's size. Its top border carries the entry's name and, when `[general] show_version` asks for it, Trail's version |
| Status bar | Pure reflection of current state — mode badge, tab indicator, filter, mark count and transfer progress, branch, entry count. **Not** the path: Command Mode takes the whole row, so anything that must stay visible while a command is typed cannot live here (see the navigation panel's borders) |
| Mode/input handler | Routes keystrokes differently depending on Navigation / Search / Command mode |
| Command mode parser | History, completion, validation for parameterized actions (rename, create, shell exec) |
| Build label (`src/version.rs`) | What this binary was built as. `build.rs` asks git whether the commit is the one tagged `v<version>` with a clean tree (or the release workflow says so through `TRAIL_RELEASE`) and bakes in either the bare version or a dev label such as `1.10.1-dev.3+f7863b6`. `--version`, `--paths` and the preview's version badge all read it, so they cannot disagree; nothing is computed at run time |
| Window title (`src/window_title.rs`) | Sets the terminal's window or tab title to `trail <directory>` after each frame, as `[general] terminal_title` asks, writing only when it changes. Saves the shell's title on the terminal's title stack first and restores it on exit and from the panic hook; the PowerShell wrapper restores it on Windows, where ConPTY keeps no stack |
| Exit summary (`src/summary.rs`) | The summary printed to the shell when Trail exits: how long the session ran, where it ended, what it changed, and what it left behind. `SessionStats` is counted on the UI thread as the session goes, read into a plain `SessionReport` at exit, and turned into lines by a pure `summary()`, as `[general] exit_summary` asks. Only what Trail did itself is counted |
| Path formatter | Single place that decides how a path is spelled for a person versus for the OS (`src/pathfmt.rs`) |

#### Module map

The rows above describe what each component is for. This table names the files that make up the rest of the UI-thread side, so every module has a row to match its `//!` summary against.

| Module | Owns |
|---|---|
| `src/main.rs` | Startup, terminal setup, the panic hook, the `PreviewRegistry`, the event loop; the only place `anyhow` is allowed |
| `src/lib.rs` | The library surface, so the integration tests can reach internals |
| `src/cli.rs` | The `clap` flags: `--config`, `--no-config`, `--cwd-file`, `--paths`, the start path |
| `src/paths.rs` | Every location Trail owns (config, bookmarks, log); the only `ProjectDirs` caller |
| `src/session.rs` | Writing `--cwd-file` on a normal exit, for the shell wrappers |
| `src/app/state.rs` | `AppState`, `Entry`, `EntryKind`: the data model everything else reads or mutates |
| `src/app/mode.rs` | `Mode`: Navigation, Visual, Search, Command, Tabs |
| `src/app/anchor.rs` | The anchor `yr` measures from: per tab or shared (`[navigation] anchor_scope`), set by `ga` / `:anchor`, and its status-bar label |
| `src/app/messages.rs` | How long a status-bar message lasts (errors until `Esc`, others at least 3 s) and the log `:messages` lists |
| `src/app/deep_search.rs` | Deep search (`/@…`): walks below the current folder with `ignore` on the blocking pool, matches with `nucleo`'s threaded matcher, streams the best 500 into the list |
| `src/app/git_view.rs` | The git view (`gi`): its switch, the per-path cache of last commits, and the status-bar line that drops parts as the width shrinks |
| `src/app/history.rs` | The back/forward directory stack behind `u` / `Ctrl-r` |
| `src/app/tabs.rs` | `TabState`: each tab's own directory, entries, selection, history and sort |
| `src/input/keymap.rs` | Default and configured key bindings resolved to `Action`s, per mode |
| `src/input/command_parser.rs` | The `:` and `!` grammar: parsing, history, completion, validation |
| `src/actions/mod.rs` | The `Action` enum and its dispatch: every user-initiated mutation goes through it |
| `src/actions/fs_ops.rs` | Rename, move, copy, delete, create; destructive operations always confirm first |
| `src/actions/deletion.rs` | Deletes on the blocking pool: counts the items that go (for the confirmation and the bar), deletes, reports progress and a `DeleteReport` over the worker channel, and words the status bar's `deleting ▕██░░▏ 1 200 / 3 000` line |
| `src/actions/rename_name.rs` | What `:rename` turns the typed text into: the old extension kept unless a new one is given, `\.` and `\\` as escapes |
| `src/actions/shell_exec.rs` | The suspend/resume sequence for the editor, `!` and `:git` (see below) |
| `src/actions/os_open.rs` | `o`: the OS handler run on the blocking pool with no terminal attached, so Trail keeps the screen; a Unix without a desktop hands the terminal over instead |
| `src/actions/cd.rs` | `:cd`: reads a typed or pasted path (quotes, `~`, `-`, `@name`), lands in its folder selecting a file, as a jump |
| `src/actions/clipboard.rs` | `ya`, `yr`, `yn`, `yc`: copying paths, names and content |
| `src/actions/clipboard_route.rs` | Where a yank goes without a system clipboard: OSC 52 to the terminal, and Trail's own copy that `Ctrl-v` pastes; `[general] clipboard` |
| `src/config/schema.rs`, `src/config/terminal.rs` | The `serde` structs for every section, their validation, and `:set` |
| `src/config/mod.rs` | Loading, the `*Overrides` structs, and merging them over the defaults in `default.toml` |
| `src/config/last_used.rs` | Remembering the file last passed to `--config` |
| `src/plugin/` | The Lua engine (`mlua`): hooks, `:plugin` actions, requests and their host, background jobs, plugins' own config files, and the bookmark store |
| `src/preview/` | The `PreviewProvider` trait and `PreviewRegistry`, the text, directory, binary and image providers, and `graphics.rs`, the inline-image protocol detected from environment variables |
| `src/terminal/` | The terminal panel ([`terminal_panel.md`](terminal_panel.md)): its keys (matched before Trail's keymap), `:term`, shell profiles, and the busy-shell check |
| `src/ui/` | Drawing: the navigation, preview, tab and terminal panels, the status bar, and the theme |

### Path rendering

`std::fs::canonicalize` returns absolute Windows paths in extended-length form — `\\?\C:\Users\me`, not `C:\Users\me`. Trail canonicalizes `cwd` at startup, so every path derived from it (entry paths, the nav panel's borders, `ya`, the `--cwd-file` handoff, `trail --paths`) inherits that spelling unless something removes it.

`src/pathfmt.rs` is the one place that does, and it draws a line the call sites used to blur:

- **`display`** renders for a human and always drops the prefix. The result is text and is never reopened, so it cannot break a path.
- **`simplified`** rewrites a path Trail keeps using, and drops the prefix only when the plain spelling names the same file. Paths past `MAX_PATH`, reserved DOS device names, and components Win32 would reinterpret keep the prefix and stay correct. It is the identity off Windows, where a backslash is an ordinary character in a file name.

`AppState::cwd` holds the `simplified` form, so the prefix is gone before it can spread rather than being stripped again at each display site.

### Program logic — main loop

```
loop:
    event = poll_next(terminal_input | worker_channel | fs_watch_signal)

    match event:
        KeyPress          -> mode_handler.dispatch(key, state)   # may enter/exit modes, move selection, trigger action
        WorkerResult(msg) -> state.merge(msg)                     # git status, highlighted text, image ready, etc.
        FsChangeDebounced -> state.refresh_current_dir()

    if state.dirty:
        render(nav_panel, preview_panel, status_bar)
        state.dirty = false
```

Key properties:
- **Directory-first sort** and **incremental fuzzy filter** happen synchronously in this thread — they're fast enough not to need offloading.
- **Selection change → preview update** is immediate for small/known-safe content (text under a size threshold, directory listing) and asynchronous (dispatched to the worker pool) for anything that could be slow (git-aware directory metadata, large text files, images).
- **The `PreviewProvider` trait** is what lets "additional preview providers be added without changing the navigation workflow" — a new type (PDF, archive) is a new trait implementation registered at startup, not a change to the core loop.

### Shell command execution (owned by UI thread, but leaves the terminal)

"Once execution finishes, the interface is restored and the current navigation state remains intact" implies a suspend/resume sequence:

```
1. Leave alternate screen, restore cooked terminal mode
2. Spawn subprocess (editor or shell command) with inherited stdio, relative to current dir
3. Wait for subprocess to exit
4. Re-enter raw mode + alternate screen
5. Force a full redraw (subprocess may have overwritten the terminal)
```

Same mechanism serves "Open in configured editor" and Command Mode's "Execute shell command."

The two differ in how the argv is built. The editor is spawned directly — `[general] editor`
becomes `argv[0]` and the file path follows. `!<command>` and `:git` instead prepend an
interpreter, because the command string has to keep its pipelines, quoting and builtins:
`shell_exec::shell_argv` turns `[general] shell` into that prefix and appends the command
as one final argument. A blank `shell` selects `shell_exec::DEFAULT_SHELL_ARGV`
(`cmd.exe /C` on Windows, `sh -c` elsewhere), which is what makes the key additive rather
than a behaviour change. `open_with_os` stays outside both paths: it invokes the
platform's own handler and ignores the configured shell.

### Session exit (shell integration)

A subprocess cannot change its parent shell's working directory. Trail's "shell continues in the directory currently displayed" behavior requires a shell-side wrapper function:

```bash
trail() {
  local tmp; tmp="$(mktemp)"
  command trail --cwd-file "$tmp" "$@"
  if [ -f "$tmp" ]; then
    local dir; dir="$(cat "$tmp")"; rm -f "$tmp"
    [ -d "$dir" ] && cd -- "$dir"
  fi
}
```

On normal exit, Trail writes its current directory to `--cwd-file` before terminating. On cancellation, it writes nothing, so the shell falls back to its original directory — matching the spec's distinction between the two exit paths.

---

## 4. Async worker pool

### Responsibilities
Everything that is optional, variable-latency, or explicitly deferred in the spec: "Optional Git status indicators," "Additional metadata," large-file previews, "Automatic refresh after filesystem changes."

| Component | Responsibility |
|---|---|
| Runtime (`src/runtime.rs`) | Builds the Tokio runtime with at most four async workers and a 32-thread blocking pool, instead of `#[tokio::main]`'s one worker per core and 512 blocking threads. The workers only hand work to the blocking pool, so more would not be faster, and on a host that caps threads per account (shared hosting) one per core kept Trail from starting |
| Log writer (`src/logging.rs`) | A thread of its own that appends `tracing` output to the log file, fed over a bounded queue that drops lines rather than block. Replaces `tracing_appender::non_blocking`, which panics when the OS refuses its thread; a refused thread here means Trail runs without a log file. The file is the user's own (`paths::log_dir`: `~/.local/state/trail` on Linux), created owner-only on Unix and emptied at launch past 1 MB; in the shared `/tmp` it belonged to whichever account ran Trail first after a boot |
| Git status worker | Computes repo indicator, branch, optional per-file status; cached, invalidated on fs events |
| Git history lookup (`src/workers/git_log.rs`) | For the git view: the last commit that changed one entry, the one `git log -1 -- <path>` names: from `HEAD`, through a parent that holds the same object at the path, to the first commit that differs from every parent, on the blocking pool, at most 20 000 commits |
| Filesystem watcher | Watches the current directory via `notify`; debounces bursts of events (e.g. a `git checkout`) into a single refresh signal |
| Preview worker | Reads a file off-thread, classifies it as text or binary, decodes it (UTF-8, UTF-16 by byte-order mark, otherwise Windows-1252, so a non-UTF-8 file is never shown blank), and highlights the text with `syntect`. The classification travels back with the preview and is cached on the entry, so the directory listing never has to read a file to decide what it is |
| Image worker | Decodes the image off-thread and builds the encoder state for the active graphics protocol; resize and re-encode happen on the UI thread only when the preview pane changes size |
| Terminal session threads (`src/terminal/session.rs`) | Three OS threads per panel shell — not pool tasks, since every call they make blocks: a reader that feeds output to the shell's `vt100` screen and sends `WorkerMsg::TerminalOutput` (at most one in flight per frame), a writer that delivers keystrokes so a shell that stops reading cannot stall the UI, and a waiter that sends `WorkerMsg::TerminalExited`. The UI thread draws output at most every 16 ms, so a flood of output cannot delay keystrokes |
| Tab panel (`src/ui/tab_panel.rs`) | Not a worker: the open tabs, labelled with the directory each is in, and the selector that picks one. Open only in `Mode::Tabs`; it takes rows from the file area rather than drawing over it, because a real image preview is drawn by the terminal and would sit on top. |
| Result block (`src/actions/run_report.rs`) | Not a worker: what became of an external command. The block printed under a `!` or `:git` command's output, the key that answers it (`r`, `Enter`, `Esc`, presses only), and the status bar's report. Pure, so testable without a terminal; `shell_exec::run_external` does the printing and the waiting, on the UI thread with the terminal handed over, and is the one place that reads keys outside `EventStream` |
| Transfer progress (`src/actions/progress.rs`) | Not a worker: how far a copy or move has got. Entries are what the user picked, files what is inside them, bytes what takes the time, so the percentage and the bar go by bytes. Measures the sources and tells a same-drive move (a rename) from one that copies, throttles progress messages, and words the status bar's line, dropping parts as the width shrinks. Files of 4 MB or more are copied in 1 MB chunks by `fs_ops` so a single large file reports as it goes |
| Transfer worker (`src/actions/transfer.rs`) | Every `:cp`, `:mv` and paste runs on the blocking pool as one job: destinations are resolved on the UI thread (a `stat`), the copying happens here. Measures the sources first, then reports `WorkerMsg::TransferProgress` (entries, files and bytes, at most about ten times a second) and finally a `TransferReport` in `WorkerMsg::TransferDone`, which says what was done, skipped because the name was taken (never overwritten), gone, or failed. A move falls back to copy-then-delete across drives, deleting the source only after the copy succeeded |

### Program logic

```
on directory_change or fs_event:
    spawn_task: git_status(path)        -> send WorkerResult::Git(...)
    spawn_task: watch(path)             -> on burst, send FsChangeDebounced (after debounce window)

on selection_change(entry):
    match entry.kind:
        Directory      -> synchronous (cheap: read_dir + counts)
        Image          -> spawn_task: decode_image(path) -> send WorkerResult::ImageMeta(...)
        known Binary   -> synchronous (metadata the listing already read)
        anything else  -> spawn_task: preview(path) -> classify, highlight if text
                          -> send WorkerResult::Preview(content, is_text)
```

Key properties:
- Every task communicates back via a single `mpsc` channel carrying one enum, `WorkerMsg` (`src/workers/mod.rs`: `Git`, `FsChanged`, `Preview`, `ImageMeta`, `TerminalOutput`, `TerminalExited`, `TransferProgress`, `TransferDone`), drained once per UI tick — no worker ever touches ratatui/crossterm state directly. The pseudocode above calls these `WorkerResult::*`, the name used when it was written.
- **The generation guard.** Every `WorkerMsg::Preview` and `WorkerMsg::ImageMeta` carries the `generation` it answers, and `workers::merge` applies it only if that still equals `state.preview.generation`. So a fast navigation past several entries never renders a stale preview arriving late from an earlier selection.
- Git and fs-watch state is cached per directory and invalidated rather than recomputed on every render.

---

## 5. Extensibility (mapped to the spec's list)

| Spec item | Mechanism |
|---|---|
| Custom preview providers (archive, PDF, etc.) | New `PreviewProvider` trait implementation, registered at startup — built-in, or a plugin's declarative `trail.register_previewer`, which Rust runs as a command on the worker pool |
| Plugin system, user-defined commands | Lua (`mlua`) scripting API: events (`on_select`, `on_enter_dir`, `on_transfer`, `on_run`, …), reads over `&AppState`, queued writes, key bindings, background jobs and previewers — see `docs/plugin_guide.md`. WASM stays deferred |
| Configurable themes, custom key bindings | TOML config loaded once at startup, resolved by the mode/input handler |
| Bookmarks, recent directories, tabs, split navigation | Additional fields on the existing state manager — no architectural change required |

---

## 6. Packaging & distribution

- Build via Cargo; cross-compile for Linux/macOS/Windows with `cross` or `cargo-zigbuild`. Both Linux releases are built with `cross`, whose container's old glibc keeps the binary running on older distributions and shared hosting; `.github/scripts/check-glibc-ceiling.sh` fails the build if a binary needs anything newer than glibc 2.28.
- Publish binaries via GitHub Releases (CI-built on tag push).
- Distribute through `cargo install` (crate `trail-fm`) and the install scripts attached to each release. Manifests for Homebrew, AUR and Scoop are kept current in `pkg/`, but the tap, package and bucket they would be published to do not exist yet (`CLAUDE.md` §9).

---

## 7. Questions the implementation plan answered

The original version of this document left four questions open. All are settled:

- **Channel shape:** one enum, `WorkerMsg`, on one channel (§4).
- **Filesystem-watch debounce:** 200 ms by default, configurable as `[general] fs_watch_debounce_ms`.
- **Plugin language:** Lua through `mlua`, synchronous on the UI thread.
- **Image protocol detection:** from environment variables (`#![forbid(unsafe_code)]` rules out querying the tty), flooring at Unicode half-blocks so an image always renders something; `[preview] image_protocol` overrides it.
