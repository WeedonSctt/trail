<div align="center">

# Trail

**A terminal-first workspace for navigating, inspecting and acting on the filesystem — without leaving your shell.**

[![CI](https://github.com/WeedonSctt/trail/actions/workflows/ci.yml/badge.svg)](https://github.com/WeedonSctt/trail/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/WeedonSctt/trail?label=release)](https://github.com/WeedonSctt/trail/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-orange.svg)](https://www.rust-lang.org)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20macos%20%7C%20windows-lightgrey.svg)](#platform-support)

</div>

<p align="center"><img src="docs/assets/demo.gif" alt="Trail browsing a project: previews follow the selection, a search jumps into a directory, a command runs in place, and quitting leaves the shell in that directory" width="800"></p>

Trail is a keyboard-driven file manager for the terminal. It gives you a directory listing,
a live preview of whatever is selected, and a command line for filesystem work — then leaves
your shell in the directory you finished in.

It is not a fuzzy finder and not a file picker. Trail is built around one principle:

> **Navigation is the primary task. Every other feature exists to support it without interrupting the flow.**

### Why Trail?

There are good terminal file managers already. Trail is for you if these matter:

- **It replaces `cd` and `ls`, not your shell.** Quit with `q` and your shell is in the
  directory you were looking at. `Ctrl-c` and it stays where it was. Wrappers ship for Bash,
  Zsh, Fish and PowerShell in every package.
- **Windows is a first-class platform, not a port.** Native `x86_64-pc-windows-msvc` builds,
  PowerShell integration, the recycle bin for deletes, and keys that work on layouts where
  `@` and `\` need AltGr.
- **It never stutters.** Git status, syntax highlighting, image decoding and filesystem
  watching all run off the UI thread, so holding `j` through a large repository stays smooth.
- **A real shell is one key away.** The built-in terminal panel runs interactive shells under
  the file list, so you can browse and run commands side by side without leaving.
- **Strict, predictable config.** One TOML file, validated on load: a typo is an error you see,
  not a setting that silently does nothing.

**Contents** — [Features](#features) · [Installation](#installation) · [Shell integration](#shell-integration) ·
[Usage](#usage) · [Configuration](#configuration) · [Plugins](#plugins) · [Documentation](#documentation) ·
[Development](#development)

---

## Features

- **Three-panel interface** — directory listing on the left, type-aware preview on the right,
  and a status bar reflecting mode, active filter, entry count and git branch. The panel
  borders carry the rest: the directory you are in and the sort order above the listing, the
  full path below it, so none of it can be covered by the command line.
- **Sort the way you are looking** — by name, size, modification time or extension, reversed
  or not, directories grouped or mixed in. Per tab, so a downloads tab can sit in
  most-recent-first while the tab beside it keeps a source tree alphabetical, and the order in
  use is always shown on the panel border.
- **Details in the listing** — optional size and modification time beside each name
  (`[navigation] entry_details`), budgeted so a narrow panel keeps readable names instead.
- **Type-aware previews** — syntax-highlighted text (via `syntect`), directory summaries with
  file and directory counts, image metadata and dimensions, and binary metadata. Images render
  inline when the terminal speaks Kitty, iTerm2 or Sixel.
- **Git aware** — current branch in the status bar and per-entry status badges
  (`M` modified, `A` added, `D` deleted, `?` untracked, `R` renamed), computed off the UI thread.
- **Never blocks** — git status, filesystem watching, syntax highlighting and image decoding all
  run on a `tokio` worker pool. The UI thread only renders, so navigation never stutters.
- **Live refresh** — the current directory is watched with `notify` and refreshed automatically,
  debounced so that a `git checkout` triggers one repaint instead of a hundred.
- **Fuzzy search** — incremental filtering of the current directory with `nucleo`, results
  reordered by match score as you type.
- **Command mode** — `mkdir`, `touch`, `rename`, `mv`, `cp`, `git`, `set`, `sort`, `bookmark`,
  `jump`, plus arbitrary shell commands with `!`. Includes history and Tab completion for
  command verbs and destination paths, and the current directory stays visible while you type.
- **Tabs** — several directories open at once, each with its own selection and history.
- **cd-on-exit** — quit with `q` and your shell follows you to the directory you were browsing;
  cancel with `Ctrl-c` and it stays put. Optionally, a summary of what the session did is
  printed to the shell as you leave (`[general] exit_summary`).
- **Copies and moves with progress** — a bar with the percentage by bytes, the size done and
  the files left, so a large copy never looks frozen.
- **Strictly validated config** — TOML for theme, keybindings and editor, type-checked at load,
  with the same validation applied to runtime `:set` changes.
- **Lua plugins** — an embedded Lua 5.4 runtime (`mlua`). Plugins react to navigation, read
  the listing, navigate and run commands, bind keys, set a status-bar segment, run background
  jobs and add command-backed previewers. Each call runs under a time budget, so a slow plugin
  is stopped instead of freezing the UI, and its errors are shown rather than swallowed.

### Platform support

Prebuilt binaries are published for every release:

| Platform | Targets |
|---|---|
| Linux | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` |
| macOS | `x86_64-apple-darwin`, `aarch64-apple-darwin` (Apple Silicon) |
| Windows | `x86_64-pc-windows-msvc` |

The Linux builds need glibc 2.28 or newer (Red Hat 8, Debian 10, Ubuntu 18.10 and later), and
no root access: they run on shared hosting too.

---

## Installation

Full guide: [docs/installation.md](docs/installation.md). Quick paths:

| Method | Platform | Command |
|---|---|---|
| [Install script](#install-script) | Linux / macOS | `curl -fsSL … \| sh` |
| [Install script](#install-script) | Windows | `irm … \| iex` |
| [crates.io](#cratesio) | any | `cargo install trail-fm --locked` |
| [From source](#from-source) | any | `cargo install --git …` |
| [Homebrew](#homebrew) | macOS | not published yet |
| [AUR](#aur) | Arch Linux | not published yet |
| [Scoop](#scoop) | Windows | not published yet |

The install scripts ship the shell wrappers needed for [cd-on-exit](#shell-integration);
crates.io and from-source do not.

> **Homebrew, AUR and Scoop are not available yet.** Their manifests are kept up to date in
> `pkg/`, but the tap, AUR package and bucket that the commands below install from have not
> been created, so the commands fail today. Use the install script or crates.io.

### Homebrew

```sh
brew tap WeedonSctt/trail
brew install trail
```

### AUR

```sh
paru -S trail
# or: yay -S trail
```

### Scoop

```pwsh
scoop bucket add trail https://github.com/WeedonSctt/trail-scoop-bucket
scoop install trail
```

### Install script

Linux and macOS:

```sh
curl -fsSL https://github.com/WeedonSctt/trail/releases/latest/download/install.sh | sh
```

Windows:

```pwsh
irm https://github.com/WeedonSctt/trail/releases/latest/download/install.ps1 | iex
```

Both scripts verify the downloaded archive against its published SHA-256 digest before installing.

### crates.io

Requires Rust 1.80 or newer. The crate is `trail-fm` — `trail` on crates.io is an unrelated
library — and the command it installs is `trail`:

```sh
cargo install trail-fm --locked
```

`--locked` builds against the exact dependency versions each release was tested with.

> **Note:** like every source install, this installs only the binary. Take the shell wrappers
> for [cd-on-exit](#shell-integration) from the
> [Releases page](https://github.com/WeedonSctt/trail/releases/latest) or from [`shell/`](shell/).

### From source

Requires Rust 1.80 or newer:

```sh
cargo install --git https://github.com/WeedonSctt/trail
```

> **Note:** this installs only the binary. The shell wrappers that provide cd-on-exit are not
> included — take them from the [Releases page](https://github.com/WeedonSctt/trail/releases/latest)
> or from [`shell/`](shell/) in this repository.

---

## Shell integration

Trail's **cd-on-exit** behaviour — your shell moving to the last directory Trail was browsing —
requires a shell wrapper function. A child process cannot change its parent shell's working
directory, so the wrapper is what actually calls `cd`; the binary alone cannot do it.

The wrapper ships in every release archive and in every package manager formula. Source it once
per shell:

**Bash** — add to `~/.bashrc`:

```bash
source /path/to/trail/shell/trail.bash
```

**Zsh** — add to `~/.zshrc`:

```zsh
source /path/to/trail/shell/trail.zsh
```

**Fish** — copy into fish's functions directory, which autoloads it:

```fish
cp /path/to/trail/shell/trail.fish ~/.config/fish/functions/trail.fish
```

**PowerShell** — add to your `$PROFILE`:

```pwsh
. "/path/to/trail/shell/trail.ps1"
```

Reload your shell afterwards (`source ~/.bashrc`, `. $PROFILE`, and so on).

To call it something else, add an alias after that line (`alias tt=trail`) rather than editing
the wrapper, which an upgrade overwrites. See
[docs/installation.md](docs/installation.md#using-another-name-than-trail).

### How it works

The wrapper creates a temporary file and passes it to the binary via `--cwd-file`.
On a **normal exit** (`q`), Trail writes its current directory to that file and the wrapper
`cd`s into it. On **cancellation** (`Ctrl-c`, or `Esc`-quit), Trail writes nothing, so your
shell stays exactly where it started.

---

## Usage

```
trail [<start-path>]
```

| Flag | Description |
|---|---|
| `<start-path>` | Directory to open. Defaults to the current directory. |
| `--config <path>` | Load a TOML config file. The path is remembered for later runs. |
| `--no-config` | Ignore the remembered config for this run only. |
| `--cwd-file <path>` | Write the final directory here on normal exit (used by the shell wrappers). |
| `--paths` | Print every file and directory Trail uses (binary, config, data, log, shell wrappers), then exit. |
| `--version`, `--help` | Version and usage information. |

### Navigation mode

The default mode. Vim-style bindings, with arrow keys and standard keys as fallbacks.

| Key | Action |
|---|---|
| `j` / `↓` | Move selection down |
| `k` / `↑` | Move selection up |
| `l` / `Enter` / `→` | Enter directory, or open file in your configured editor |
| `h` / `Backspace` / `←` | Go to parent directory |
| `gg` | Jump to top |
| `G` | Jump to bottom |
| `u` | Back in navigation history |
| `Ctrl-r` | Forward in navigation history |
| `U` | Return from the last `:jump`, skipping every directory visited since |
| `R` | Refresh the current directory |
| `.` | Toggle hidden files |
| `m` | Cycle the details column: none → size → modified → both |

**Sorting**

`s` is a prefix; the second key picks the order. Size and time run largest-first and
newest-first, the way `ls -S` and `ls -t` do, and `sr` flips whichever is active.

| Key | Action |
|---|---|
| `sn` | Sort by name (A–Z) |
| `ss` | Sort by size, largest first |
| `st` | Sort by modification time, most recent first |
| `se` | Sort by extension, then name |
| `sr` | Flip the current order |
| `sd` | Toggle grouping directories ahead of files |

The order in use is shown on the right of the panel's top border, so it is never a guess,
and the full path sits on the bottom border where the command line cannot cover it:

```
╭ my-project ─────────── size↓ ╮
│>  src/                      —│
│   README.md          17.06 kB│
│   Cargo.toml          3.22 kB│
╰ …\proj\it\util\trail ────────╯
```

The arrow is the direction values run as you read down the list, and `mixed` appears when
directories are not grouped first. A path too deep for the panel is cut from the *front* —
the end is the part that answers "where am I".

Sorting is **per tab** — a downloads tab can sit in `st` while the tab beside it keeps a
source tree in `sn` — and a new tab inherits the order it was opened from. Set
`[navigation] sort_by` in `trail.toml` for the order every session starts in, and
`[navigation] entry_details` to show size or modification time in the listing. The details
column stands down on a narrow panel rather than crushing names. `[navigation] scroll_margin`
keeps a few rows between the selection and the panel's edges while you move, like vim's
`scrolloff` (default `3`; `0` for none).

**Preview pane**

The preview scrolls without moving the selection, so you can read down a file and
keep browsing from where you were. Moving to another entry starts its preview at
the top again.

| Key | Action |
|---|---|
| `J` / `Shift-↓` | Scroll preview down one line |
| `K` / `Shift-↑` | Scroll preview up one line |
| `Ctrl-f` | Scroll preview down one page |
| `Ctrl-b` | Scroll preview up one page |
| `Shift-Home` | Jump to the start of the preview |
| `Shift-End` | Jump to the end of the loaded preview |

When the content is longer than the pane, the pane's bottom-right corner shows
the visible range — `41–61/200`. A trailing `+` means the file continues past
what was loaded, and the bottom-left corner names the limit that stopped it —
`preview limit: first 2000 lines · max_lines`. Raise that key to load more. An empty
file shows `(empty file)`.

**File operations**

| Key | Action |
|---|---|
| `o` | Open selection with the OS default application |
| `ya` | Copy absolute path to clipboard |
| `yr` | Copy path relative to the anchor (the launch directory, unless `ga` moved it) to clipboard |
| `ga` | Make the current directory the anchor for `yr`; `:anchor reset` undoes it. Per tab by default |
| `yn` | Copy filename to clipboard |
| `yc` | Copy content to clipboard — file text, or directory listing. With no system clipboard, yanks go to the terminal's clipboard (OSC 52) and Trail's own; `Ctrl-v` pastes Trail's copy on the `:` line, in search, and in the terminal panel |
| `dd` | Delete selection to the recycle bin — confirm with `y`/`Enter`, cancel with `n`/`Esc`. The prompt counts the items that go, and the delete runs in the background with progress in the status bar. `[general] delete_mode = "permanent"` unlinks instead |
| `Space` | Mark / unmark the selection (it stays put). Marks survive navigation and are shared by every tab |
| `Esc` | Clear every mark (`:unmark`) |
| `pp` | Copy the marked entries here — the marks stay |
| `pm` | Move the marked entries here |
| `gi` | Git view in the status bar: the entry's state, the branch, and the last commit that changed it (hash, age, author, message), following the selection until `gi` or `Esc` |
| `v` | Visual mode: extend a range with `j`/`k`/`G`/`gg`, then `Space` or `v` to mark it, `h`/`l` to mark it and go, `dd` to delete it, `Esc` to abandon it |

While anything is marked, `:mv`, `:cp` and `dd` act on the marks instead of the selection.

**Tabs**

| Key | Action |
|---|---|
| `Ctrl-t` | New tab |
| `Ctrl-w` | Close current tab |
| `Tab` | Next tab |
| `Shift-Tab` | Previous tab |
| `t` | Open the tab panel: pick a tab from a list of the directories they are in |

**Modes and exit**

| Key | Action |
|---|---|
| `/` | Enter Search mode; start the query with `@` (`/@name`) to find a file anywhere below the current directory |
| `:` | Enter Command mode |
| `@` | Repeat the last file operation — a `:`/`!` command, `dd`, `pp` or `pm` — on the current selection or marks |
| `q` | Quit — your shell cd's here if the wrapper is sourced |
| `Ctrl-c` | Quit without changing directory |

### Search mode

Press `/` and type to fuzzy-filter the current directory. Results reorder by match score as you type.

| Key | Action |
|---|---|
| *any character* | Typed into the query - every letter is text here, including `j` and `k` |
| `↓` / `Ctrl-n`, `↑` / `Ctrl-p` | Move through results |
| `Enter` | Open the match — enter a directory, or open a file in your editor |
| `←` / `→`, `Home` / `End` | Move the cursor in the query; `→` at its end opens the match, as `Enter` does |
| `Esc` | Restore the full listing, keeping the cursor on the selected match |
| `Backspace` / `Ctrl-h`, `Delete` | Delete the character before / after the cursor |

### Command mode

Press `:` for operations that take arguments.

| Command | Description |
|---|---|
| `:mkdir <name>` | Create a directory in the current directory |
| `:touch <name>` | Create an empty file |
| `:rename <new-name>` / `:ren` | Rename the selected entry; a file keeps its extension unless you type a new one (`foo.` drops it, `\.` is a plain dot) |
| `:mv <dest>` | Move the selection (relative or absolute destination) |
| `:cp <dest>` | Copy the selection |
| `:mv <pattern> <dir>` | Move everything matching `*`/`?` into a directory, e.g. `:mv *.md notes` |
| `:cp <pattern> <dir>` | Copy everything matching `*`/`?` into a directory |
| `:mv @name\route\` | A destination starting with `@` is a bookmark, e.g. `:mv @docs\next\`; `Tab` completes the names |
| `:unmark` | Clear every mark |
| `:sort <key> [reverse]` | Sort by `name`, `size`, `modified` or `extension`; `:sort reverse` flips the order |
| `:git <subcommand>` | Run a git subcommand, e.g. `:git status --short` |
| `:set <key> <value>` | Change a setting at runtime — see [Configuration](#configuration) |
| `:config write` | Save this session's `:set` changes into `trail.toml`, comments intact |
| `:bookmark [name]` / `:bm` | Bookmark the current directory (defaults to its base name) |
| `:jump <name>` / `:j` | Jump to a saved bookmark |
| `:cd <path>` | Go to a typed or pasted path (a file's path selects the file); `:cd -` goes back, `:cd` alone to the anchor; `U` returns |
| `:messages` | List the session's last 20 status-bar messages |
| `:anchor` / `:anchor reset` | Make the current directory the base for `yr`, or go back to the launch directory |
| `:plugin <name> [arg]` | Invoke an action registered by a Lua plugin |
| `:term` / `:term new [profile]` | Show or hide the terminal panel / start another shell in it |
| `:term close` / `:term <n>` / `:term max` | End the current shell / switch to shell *n* / fill the screen |
| `!<command>` | Run any shell command in the current directory, e.g. `!ls -la`. A result block follows its output: `r` runs it again, `Enter` goes back to Trail |

Command mode keeps a **history** (`↑` / `↓`) and offers **Tab completion** for command verbs and
for destination paths in `:mv` and `:cp`.

Shell commands and your editor take over the terminal while they run; Trail restores the interface
and your full navigation state when they exit.

### Terminal panel

Real, interactive shells in a panel under the file list, like VS Code's terminal — browse and
use a shell at the same time. Each shell starts in the folder Trail is showing; after that,
neither moves the other.

| Key | Action |
|---|---|
| `Ctrl-.` | Show / hide the panel (starts a shell the first time) |
| `F12` | Move the keyboard between the file list and the shell |
| `Alt-Shift-PageDown` / `Alt-Shift-PageUp` | Next / previous shell |
| `Alt-PageUp` / `Alt-PageDown` | Scroll back through the shell's output |

While the shell has the keyboard, every other key goes to it. Shells come from
`[[terminal.profile]]` entries (PowerShell by default on Windows); quitting Trail asks first if
one is still running a command. See the [user guide](docs/user_guide.md#5-terminal-panel).

---

## Configuration

Trail runs on built-in defaults and does **not** scan `~/.config/trail/` on its own. You point it
at a config file once, and it remembers:

```sh
trail --config ~/dotfiles/trail.toml   # loads it — and remembers the path
trail                                  # reloads ~/dotfiles/trail.toml
trail --no-config                      # built-in defaults, this run only
```

```toml
[general]
editor = "nvim"                # command used to open files
delete_mode = "trash"          # `dd` goes to the recycle bin; "permanent" to unlink
show_version = false           # show Trail's version on the preview border
terminal_title = "dir"         # tab title: "trail <dir>"; "path" for the full path, "off"
git_status_enabled = true
text_sync_threshold_kb = 256   # larger text files are highlighted off-thread
fs_watch_debounce_ms = 200

[navigation]
sort_by = "name"               # name | size | modified | extension — seeds the first tab
sort_reverse = false
dirs_first = true              # group directories ahead of files
entry_details = "none"         # none | size | modified | both
scroll_margin = 3              # rows kept between the selection and the panel edge

[theme]
background   = "#1a1b26"
directory    = "blue"
selection_bg = "dark_gray"

[keymap.navigation]
move_down = "n"                # rebind anything
quit = "ctrl-q"

[plugins]
enabled = ["bookmarks"]
```

The schema is strictly validated — an unknown key or a malformed colour is an error, not a warning.
Settings can also be changed live with `:set editor nvim`, `:set theme.directory blue` or
`:set keymap.navigation.move_down n`, using the same validation. Runtime changes apply immediately
but are not written back to your file.

Full schema and config-resolution rules: **[docs/configuration_guide.md](docs/configuration_guide.md)**.

---

## Plugins

Trail embeds a Lua 5.4 runtime. Plugins are loaded from your OS config directory
(`~/.config/trail/<name>.lua`, or `%APPDATA%\trail\config\<name>.lua` on Windows) and enabled by
name in `trail.toml`.

```lua
-- dir_summary.lua: `gs` counts the files on screen and adds up their sizes
trail.register_action("dir_summary", function()
  local files, bytes = 0, 0
  for _, e in ipairs(trail.entries()) do
    if e.kind == "file" then files, bytes = files + 1, bytes + (e.size or 0) end
  end
  return files .. " files, " .. bytes .. " bytes"   -- shown in the status bar
end)
trail.bind("gs", "dir_summary")
```

```lua
-- json_preview.lua: pretty-printed JSON, run off the UI thread
trail.register_previewer{ extensions = { "json" }, command = { "jq", ".", "{path}" } }
```

A plugin can read the selection, the marks, the listing and the config; navigate, rename, copy
and run Trail commands; claim keys Trail does not use; put standing text in the status bar; run
commands in the background with a progress bar, or in a new terminal panel shell; hear how
copies and commands ended; keep its own config file; and register previewers. Every call runs
under `[plugins] budget_ms`, and anything slow goes through `trail.spawn`, off the UI thread.
Plugins are trusted code — Trail does not sandbox them.

Working examples are in [`examples/plugins/`](examples/plugins). Full API reference:
**[docs/plugin_guide.md](docs/plugin_guide.md)**.

---

## Documentation

| Document | Contents |
|---|---|
| [User guide](docs/user_guide.md) | Every mode, key and command in detail |
| [Installation](docs/installation.md) | All install methods, per-platform shell wrapper setup |
| [Configuration guide](docs/configuration_guide.md) | Full TOML schema, `:set` keys, config resolution |
| [Plugin guide](docs/plugin_guide.md) | The Lua API: events, reads, writes, keys, jobs, previewers |
| [Product spec](docs/trail.md) | What Trail is, and the design philosophy behind it |
| [Architecture](docs/trail_architecture.md) | Tech stack, UI thread / worker pool split, program logic |
| [Coding standard](docs/coding_standard.md) | Conventions every PR is held to |
| [Terminal panel](docs/terminal_panel.md) | The built-in terminal: how it behaves, and the decisions behind it |
| [Changelog](CHANGELOG.md) | What each release changed, for someone upgrading |
| [Upcoming features](docs/upcoming_features.md) | Improvements assessed, built and still open, and why |
| [Project status](docs/status.md) | Where the repository stands: work in progress and what it waits on |
| [Release process](docs/release_process.md) · [checklist](docs/release_checklist.md) | How a release is cut and verified |

---

## Development

```sh
git clone https://github.com/WeedonSctt/trail
cd trail
cargo run                       # opens Trail in the current directory
cargo run -- ~/some/path        # or somewhere else
```

Environment setup, including optional tooling:
[docs/trail_development_environment_setup_guide.md](docs/trail_development_environment_setup_guide.md).

### Architecture at a glance

Trail is a single process split into two concurrency domains. The **UI thread** owns the terminal
exclusively and must never block. An **async worker pool** handles everything with variable
latency — git status, filesystem watching, syntax highlighting, image decoding — and reports back
over an `mpsc` channel drained once per tick. Each preview result carries the generation number
of the request it answers, and is dropped if the selection has moved on since, so navigating
quickly past several entries never renders a stale preview.

Preview types are pluggable through the `PreviewProvider` trait: a new type (PDF, archive, …) is a
new implementation registered at startup, not a change to the core loop. See
[docs/trail_architecture.md](docs/trail_architecture.md).

### Contributing

The project follows the [coding standard](docs/coding_standard.md). Every PR must pass:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --all-features
cargo test --workspace --all-features
cargo doc --workspace --no-deps --all-features
```

CI runs the same five gates on every push and pull request, plus a check that the Linux
binaries need nothing newer than glibc 2.28.

---

## License

MIT — see [LICENSE](LICENSE).
