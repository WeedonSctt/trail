# Trail Plugin Guide

A Trail plugin is a Lua file. It can react to what you do, read what Trail is showing,
change it, bind keys, run commands in the background and add previewers.

```lua
-- hello.lua, in the config directory (§1)
trail.register_action("hello", function()
    local s = trail.selection()
    return "hello from " .. (s and s.name or "nowhere")
end)
trail.bind("gh", "hello")
```

```toml
# trail.toml
[plugins]
enabled = ["hello"]
```

Press `gh` and the status bar says `hello from README.md`.

---

## 1. Loading

`[plugins] enabled` lists plugin names, in order. Each is looked for as a built-in
plugin (only `"bookmarks"` today), then as `<name>.lua` in Trail's config directory:

| Platform | Directory |
|---|---|
| Windows | `%APPDATA%\trail\config\` |
| Linux | `~/.config/trail/` (or `$XDG_CONFIG_HOME/trail/`) |
| macOS | `~/Library/Application Support/trail/` |

If the platform names no home directory, `<name>.lua` is looked for in the directory
Trail was started from. Plugins load in the order listed, and their hooks run in that
order.

A plugin that fails to load is named in the status bar at startup, with the error. It
keeps nothing it registered before failing: a broken plugin is absent, not half there.

### Plugins are trusted code

Trail does not sandbox plugins. Lua's `io` and `os` libraries are available, so a
plugin can read and write any file you can. Enable only plugins you have read or whose
author you trust, as you would for a vim plugin or a line in your shell's rc file.

### The budget

Plugin code runs on the same thread that draws the screen, so a slow hook would freeze
Trail. Every call into a plugin is therefore given `[plugins] budget_ms` (default 50 ms)
and stopped with an error if it runs longer. Loading a plugin gets ten times that.

The budget can stop a Lua loop, but not a single blocking call — `os.execute("sleep
5")` or `io.popen(...)` blocks until it returns. **Use `trail.spawn` for anything that
waits on a process or the disk**: it runs off the UI thread and is not budgeted.

---

## 2. Events

```lua
trail.on_select(function(path, entry) ... end)     -- the selection changed
trail.on_enter_dir(function(path, dir) ... end)    -- the current directory changed
trail.on_fs_change(function(path) ... end)         -- files changed in the current directory
trail.on_marks_change(function(change) ... end)    -- entries were marked or unmarked
trail.on_transfer(function(result) ... end)        -- a copy or move ended
trail.on_run(function(result) ... end)             -- a terminal command ended
trail.on_tab_change(function(tabs) ... end)        -- another tab, or another number of them
trail.on_terminal(function(terminal) ... end)      -- the terminal panel opened, closed or changed
trail.on_quit(function(quit) ... end)              -- Trail is closing
trail.on("select", fn)                             -- the same, by name
```

- `on_select` gets the selected path as a string and its [entry table](#entry-tables).
- `on_select` fires when a different entry becomes selected, not when the selected file
  changes on disk; `on_fs_change` is for that.
- `on_enter_dir` fires once for every change of directory, however it happened — `l`,
  `h`, `u`, `:jump`, a tab switch, a plugin's `navigate` — and once for the directory
  Trail starts in. `dir` is the [`trail.cwd()`](#reads) table.
- `on_fs_change` fires after Trail re-reads the listing because something on disk
  changed.

- `on_marks_change` fires however the marks changed, by the user or a plugin. `change` is
  `{ count, added, removed }`: how many are marked now, and the paths that were added and
  removed.

- `on_transfer` hears every copy and move, yours and the user's. See
  [Copies and moves](#copies-and-moves) for `result`.
- `on_run` hears the `!` and `:git` commands and any `trail.run` with a `label`, not the
  editor or files opened with `o`. See [Commands in the terminal](#commands-in-the-terminal).

- `on_terminal` fires when the panel is shown, hidden, or gets or loses the keyboard, and when
  a shell starts or ends. `terminal` is the [`trail.terminal()`](#the-terminal-panel) table.

- `on_quit` runs once the quit can no longer be stopped. `quit.cancelled` is true for `Ctrl-c`.
  The reads work, `trail.set_summary`, `trail.save_options` and `trail.log` do too, and
  everything else it asks for is ignored: there is no session left to change.

An error in a hook is shown in the status bar as `plugin <name>: <event>: <error>`.

---

## 3. Actions

```lua
trail.register_action("name", function(arg) ... end)
```

Runs on `:plugin name [arg]`, or from a key bound with `trail.bind`. What it returns is
the outcome:

| Return | Status bar |
|---|---|
| nothing, `nil`, `true` | nothing |
| `"text"` | `text` |
| `false` / `false, "why"` | `plugin name: why` (error) |
| an error | `plugin name: <error>` (error) |

`:plugin ` followed by Tab completes action names.

```lua
trail.register_action("zip", fn, { repeatable = true })
```

`repeatable` lets `@` repeat the action after a key ran it. Use it for actions that do something
to files. Leave it out for those that only move around or show something, or they would replace
the `dd` the user meant to repeat. An action typed as `:plugin name` is repeated either way,
like any typed command.

---

## 4. Keys

```lua
trail.bind("gv", "open_in_editor")          -- a two-key sequence
trail.bind("ctrl-g", "git_log", "--oneline") -- a named key, with an argument for the action
```

Keys use the `[keymap]` spelling: one or two characters, or a key name (`enter`,
`ctrl-x`, `shift-end`, …).

A key works in Navigation Mode. To have it work while the user is selecting a range too:

```lua
trail.bind("gz", "zip", nil, { modes = { "navigation", "visual" } })
```

In visual mode the action gets the range from [`trail.targets()`](#marks-and-targets), and
visual mode ends when it returns, without marking the range, as it does after `dd`.

**A plugin can claim keys Trail does not use; it cannot take one over.** Trail's own
keymap is consulted first, so `trail.bind("j", …)` never fires. A two-key binding joins
Trail's prefixes: `gv` works alongside `gg`. A binding that can never fire — because
Trail uses the key, or because the action does not exist — is reported at startup.

Free in the default keymap: `a`, `b`, `c`, `e`, `f`, `i`, `n`, `r`, `w`, `x`, `z`, every
capital except `G`, `J`, `K`, `R` and `U`, and any `g` sequence other than `gg`.
(The built-in `bookmarks` plugin takes `b`; the examples take `gs`, `gv`, `gV`, `gz`, `gn`, `gb`, `gu`, `gU`, `gt`, `gr`, `gR` and `g-`.)

### Plugins written for Trail before 1.10

Keep working unchanged. Hooks still receive the path string first — the entry table is a
new second argument — and an action that returns nothing still succeeds silently. What
changes is that their errors, which used to go only to a debug log, now appear in the
status bar.

---

## 5. Reads

Available inside a hook, an action or a job callback — not at the top level of the
file, where there is nothing to read yet.

| Call | Returns |
|---|---|
| `trail.selection()` | the selected [entry](#entry-tables), or `nil` in an empty directory |
| `trail.entries()` | every entry on screen, in display order — hidden files only while shown, only the matches during a search |
| `trail.cwd()` | `{ path, entry_count, show_hidden, sort = { by, reverse, dirs_first }, git_branch, git_dirty }` — the `git_` fields are `nil` outside a repository |
| `trail.config(key)` | any key `:set` accepts, as `"editor"` or `"general.editor"`; `nil` if there is no such key |
| `trail.tabs()` | `{ count, active, list }`, 1-based; `list` is `{ { n, path, active }, … }` in order |
| `trail.mode()` | `"navigation"`, `"search"`, `"command"`, `"visual"` (selecting a range with `v`) or `"tabs"` (the tab panel has the keyboard) |
| `trail.version()` | Trail's version, e.g. `"1.10.0"` — available everywhere |
| `trail.transfers()` | the copies and moves running now: `{ id, kind, source, counting, entries_done, entries_total, bytes_done, bytes_total, percent, into }`. `percent` is `nil` until something has been measured, and for a move that copies nothing |
| `trail.last_run()` | how the newest command ended, the [same table](#commands-in-the-terminal) `on_run` gets, or `nil` |
| `trail.bookmarks()` | `{ { name, path }, … }`, by name |
| `trail.resolve(path)` | `path` made absolute, with `@name` or `@name/sub` expanded; `nil` and the reason for an unknown bookmark |
| `trail.history()` | `{ can_back, can_forward, jump_from }`; `jump_from` is where `U` would return to, or `nil` |

### Marks and targets

| Call | Returns |
|---|---|
| `trail.targets()` | `{ source, paths }`: what an operation should act on now |
| `trail.marks()` | the marked paths, in path order |

**Use `targets()` for any action that works on files.** It follows the rule `dd` follows: the
range in visual mode, else the marks, else the selection. `source` says which: `"visual"`,
`"marks"`, `"selection"`, or `"none"` in an empty directory. Marks are shared by every tab and
outlive navigation, so the paths may be in other directories, and a marked file may have been
deleted since.

### Entry tables

| Field | |
|---|---|
| `path` | absolute path |
| `name` | file name |
| `kind` | `"file"`, `"dir"` or `"symlink"` |
| `hidden` | boolean |
| `size` | bytes; `nil` for a directory, whose size on disk says nothing about its contents |
| `modified` | Unix seconds, for `os.date` |
| `git` | `"modified"`, `"added"`, `"deleted"`, `"renamed"`, `"untracked"`, or `nil` for clean or not yet known |
| `is_text` | `true`/`false` once Trail has previewed the file, `nil` before |
| `marked` | boolean |

---

## 6. Writes

Writes are **requests**: they take effect after your function returns, in the order you
made them. Reading after writing in the same call sees the old state.

| Call | Does |
|---|---|
| `trail.navigate(path)` | go to a directory; relative paths resolve against the current one, and `@name` is a bookmark |
| `trail.navigate(path, { jump = true })` | the same, and `U` returns from it, as after `:jump`. Use it when the user asked to go there, not from a hook |
| `trail.return_from_jump()` | as `U` |
| `trail.add_bookmark(name, path)`, `trail.remove_bookmark(name)` | `path` is optional; the current directory by default |
| `trail.select(name_or_path)` | select an entry in the current listing |
| `trail.move(n)` | move the selection `n` rows; negative is up |
| `trail.go_parent()`, `trail.back()`, `trail.forward()` | as `h`, `u`, `Ctrl-r` |
| `trail.refresh()` | re-read the listing |
| `trail.mark(paths)`, `trail.unmark(paths)` | mark or unmark one path or a table of them. A path that does not exist is not marked, and is reported |
| `trail.clear_marks()` | unmark everything |
| `trail.marks_used(paths)` | say your plugin did something with these, so the exit summary does not list them as marks never used |
| `trail.rename(path, new_name)` | rename one entry. Never overwrites: a name already taken is reported. A mark on it follows to the new name |
| `trail.set_sort{ by = "size", reverse = true, dirs_first = false }` | the current tab's order; leave out what should not change |
| `trail.set_hidden(true)` | show or hide hidden files |
| `trail.yank(text)` | copy to the clipboard |
| `trail.set_config(key, value)` | change a setting for this session. The user's `:config write` does not save it |
| `trail.set_config(key, value, { save = true })` | the same, and write that one setting to the user's config file. Trail says so in the status bar |
| `trail.transfer{ … }` | copy or move files in the background; see below |
| `trail.command("mkdir build")` | run a Trail command, as if typed after `:`. `"!make"` runs a shell command |
| `trail.open_tab(path)` | as `Ctrl-t`; `path` is optional, and may be `@name` |
| `trail.switch_tab(n)`, `trail.close_tab(n)` | go to or close tab `n`; without `n`, `close_tab` closes the active one. The last tab stays. A tab's number shifts when another opens or closes, so remember its path instead |
| `trail.run(cmd, { … })` | leave the screen and run a command in the terminal, as `!` does; see below |
| `trail.notify(text)`, `trail.error(text)` | a message in the status bar |
| `trail.set_status(text)` | your plugin's lasting segment in the middle of the status bar; `nil` clears it |
| `trail.set_title(text)` | adds to the terminal's title: `trail src · 2 uploads`. `nil` removes it. Not shown when `[general] terminal_title` is `"off"` |
| `trail.set_summary(text, { warning = true })` | your plugin's one line in the summary Trail prints when it closes: `backup: 3 files uploaded`. `nil` removes it. An ordinary line shows when `[general] exit_summary` is `"full"`, a warning at every level but `"off"`. The second argument is optional |
| `trail.log(text)`, `print(…)` | a line in Trail's log file |

A command (`cmd` in `run` and `spawn`) is either a **string**, run through
`[general] shell` like `!`, or a **table** `{ "program", "arg", … }`, run directly —
safer whenever an argument is a path that may contain spaces.

`trail.command` is how a plugin changes files through Trail: `mkdir`, `touch`,
`rename`, `mv`, `cp` behave exactly as typed, report the same way, and refresh the
listing. As typed, `rename` acts on the selection, and `mv` and `cp` on the marks when there
are any. To rename a file you name, use `trail.rename`. There is no `trail.delete` — deleting through Trail means its confirmation
prompt, and a plugin cannot raise that on your behalf.

A plugin cannot change the mode, the search query or the preview contents, and cannot
press keys for you.

### Copies and moves

```lua
trail.transfer{
    kind = "copy",                     -- or "move"
    from = trail.targets().paths,      -- a path or a table of them
    to = "@backup",                    -- an existing directory; @name is a bookmark
    on_done = function(result) ... end,  -- optional
}
```

It runs like `:cp` and `:mv`: in the background, with the progress bar, and **never over an
existing file**. To choose the new names, give
`items = { { from = "a.txt", to = "docs/b.txt" }, … }` in place of `from` and `to`.

`result` is `{ id, kind, source, ok, done, skipped, vanished, failed }`:

| Field | |
|---|---|
| `source` | `"user"`, or the name of the plugin that asked |
| `ok` | nothing failed, and at least one entry was transferred |
| `done` | `{ { from, to }, … }` |
| `skipped` | paths left alone because the name was taken |
| `vanished` | paths that were gone when their turn came |
| `failed` | `{ { path, reason }, … }` |

If the copy cannot start, because `to` is not a directory for example, `on_done` is still
called, with every entry in `failed`. A copy cannot be cancelled.

### Commands in the terminal

```lua
trail.run("cargo test", {
    label = "cargo test",              -- optional; see below
    cwd = "@project",                  -- optional; the current directory by default
    pause = "never",                   -- optional; overrides [general] shell_pause
    on_exit = function(result) ... end,  -- optional
})
```

With a `label` the command is shown as one of the user's: the result block under its output,
with `r` to run it again, and a line in the status bar. Without one only a failure is
reported, as for the editor.

`result` is `{ label, program, source, ok, code, reason, elapsed, cwd }`. `code` is `nil` for a
command that was killed or never started; `reason` says why it could not start; `elapsed` is in
seconds. The command's output went to the terminal, so it is not in `result`. Use
[`trail.spawn`](#7-background-jobs) when you need the output.

### When a write waits

If the user is in the middle of something — answering a delete prompt, typing a search or a
`:` command, selecting a range, or using the tab panel — a write waits until they are done.
Otherwise a background job that moved the selection could change what their `y` deletes.
Messages, `set_status`, `set_title`, `set_summary`, `yank`, `marks_used`, `spawn`, `cancel` and `progress` never wait.

A waiting write that depends on where the user is (`select`, `move`, `go_parent`, `back`,
`forward`, `command`, `run` without a `cwd`, `close_tab`) is dropped if they have moved to another entry or
directory by then, and so is any write given a relative path.

### What needs a key press

Some commands work only in an action the user ran, with a key or `:plugin`, and not from a
hook or a job callback: `trail.command("config write")`, `trail.set_config` with `save`, `trail.command("term close")`, and any
`term` command while the user is typing in a terminal panel shell. A hook can still open the
panel with `trail.command("term")`, but the keyboard stays with the file list.

### Several `trail.run` calls

They run one after another, in the order asked. Trail stops after four in a row and says so.

If hooks keep triggering each other — `on_enter_dir` navigating, which fires
`on_enter_dir` — Trail stops after four rounds and says so.

### The terminal panel

```lua
local id = trail.term_open{
    command = "npm run dev",   -- optional; one line, run in the new shell
    cwd = "@project",          -- optional; the current directory by default
    profile = "pwsh",          -- optional; a [[terminal.profile]] name
    focus = true,              -- optional; move the keyboard to it
}
```

| Call | Does |
|---|---|
| `trail.term_open{ … }` | starts a **new** shell and returns its id. The user can go on using it when the command is done |
| `trail.term_show{ focus = true }`, `trail.term_hide()` | show the panel, starting a shell if there is none, or hide it. `focus` is optional |
| `trail.term_close(id)` | close a shell your plugin opened, asking the user first as `[terminal] confirm_close` says |
| `trail.terminal()` | `{ visible, focused, maximized, active, shells = { { id, n, profile, plugin }, … } }`. `n` is the number on the tab, which shifts; `id` does not. `plugin` is the plugin that opened it, or `nil` |

**A plugin cannot type into a shell that is already open**, not even one it opened: the user may
be typing there. `trail.term_open` and `term_show` work in an action, a hook or a callback, but
`focus` does something only in an action the user ran, and while the user is typing in a shell
a hook or a callback can neither open another nor hide the panel. What a shell prints is not
available; use [`trail.spawn`](#7-background-jobs) for that.

### Your plugin's own settings

Each plugin has a config file of its own, `plugins/<name>.toml` in Trail's config directory.

```lua
local options = trail.options{ remote = "drive:", level = 5 }   -- the defaults
...
trail.save_options{ level = 9 }
```

`trail.options(defaults)` returns the file's values over `defaults`, and works at the top level
of the file. There need not be a file: without one you get the defaults. If the user wrote a key
that is not among the defaults, or a value of another type, Trail says so in the status bar and
the default is used. A file that is not valid TOML is an error, so a plugin that reads it while
loading fails to load, with the line named. An empty table as a default accepts any list or
table.

`trail.save_options(values)` writes the keys you give, at once, and leaves the rest of the
file as it is, comments included. Values can be strings, numbers, booleans, lists and tables.

---

## 7. Background jobs

```lua
local id = trail.spawn{
    cmd = { "git", "log", "-1", "--format=%s" },
    cwd = trail.cwd().path,          -- optional; the current directory by default
    title = "reading the log",       -- optional; shows the job in the status bar
    stdin = "text",                  -- optional; fed to the command
    timeout_ms = 10000,              -- optional; stops it after that long
    wait_on_exit = false,            -- optional; see below
    on_output = function(lines) end, -- optional; see "Long jobs"
    on_exit = function(result)       -- optional
        -- result = { id, ok, code, stdout, stderr, truncated,
        --            cancelled, timed_out, dropped_lines }
        trail.set_status(result.stdout)
    end,
}
```

The command runs off the UI thread; `on_exit` runs back on it when the command finishes,
with the reads and writes available. By then the user may have moved on — if the result
is about the selection, check the selection is still the one you asked about. See
`examples/plugins/git_line.lua`.

Eight jobs run at once; more wait their turn. Each keeps the first 1 MiB of `stdout` and of
`stderr`, and `truncated` says whether there was more.

### Long jobs

A job with a `title` is shown in the status bar, beside Trail's own copies. Without one it is
silent.

| Call | Does |
|---|---|
| `trail.progress(id, { done, total, text })` | moves the job's bar: `uploading ▕████░░░░░░▏ 42% · photo.jpg`. Without a `total` there is no bar, only `text` |
| `trail.cancel(id)` | stops the job. Its `on_exit` is called with `cancelled = true` and what it had printed |
| `trail.jobs()` | your plugin's running jobs, oldest first: `{ id, title, elapsed }`, `elapsed` in seconds |

`on_output` gets the lines of `stdout` as they arrive, in batches, at most ten times a second.
A carriage return ends a line too, so a tool that redraws its own percentage works. If your
plugin falls far behind, the oldest lines are dropped and `dropped_lines` says how many. A
plugin can cancel and move only its own jobs. See `examples/plugins/upload.lua`.

**Closing Trail stops running jobs.** Set `wait_on_exit = true` for one that has to finish,
such as an upload: Trail then waits for it and says so in the shell. Its `on_exit` is not
called, since the plugin has gone by then. Prefer the table form of `cmd` for a job that runs
long: on Windows, stopping a string command stops the shell but can leave the program it
started running.

---

## 8. Previewers

```lua
trail.register_previewer{
    name = "jq",                          -- optional; shown in errors
    extensions = { "json" },              -- and/or
    names = { "Pipfile.lock" },           -- exact file names, case-insensitive
    command = { "jq", ".", "{path}" },    -- {path} is the selected file
    timeout_ms = 3000,                    -- optional; default 5000
}
```

A previewer is a *description*: Trail runs the command itself, off the UI thread, and
shows its output in the preview pane, numbered like any text file. `Loading…` shows
while it runs; if you move on first, its result is thrown away. Colour escape codes are
stripped, and output in UTF-16 or Windows-1252 is read as such. If the command fails, times out
or prints nothing, the pane says so.

Plugin previewers take precedence over Trail's own, in load order.

---

## 9. Examples

In [`examples/plugins/`](../examples/plugins). Copy one into your config directory and
add its name to `[plugins] enabled`.

| Plugin | Shows |
|---|---|
| `dir_summary.lua` | `gs` counts files and adds up sizes — an action that returns its message |
| `git_line.lua` | the last commit for the selected file in the status bar — `spawn` with a stale-result check |
| `open_in_editor.lua` | `gv` / `gV` open the selection or directory in VS Code — binding keys, background launch |
| `json_preview.lua` | pretty-printed JSON — a previewer |
| `zip_targets.lua` | `gz` archives the range, the marks or the selection — `targets`, a visual mode key, `@` |
| `number_files.lua` | `gn` renames them `001-…`, `002-…` — `trail.rename` |
| `backup.lua` | `gb` copies them to the directory bookmarked as `backup` — `transfer`, `on_done` |
| `test_status.lua` | the last `!cargo test` result stays in the status bar — `on_run` |
| `upload.lua` | `gu` uploads with rclone, `gU` stops it — a progress bar, `on_output`, `cancel` |
| `project_tabs.lua` | `gt` opens a tab for each bookmark — `bookmarks`, `tabs`, `options` |
| `run_here.lua` | `gr` runs the selected script in a new panel shell — `term_open` |
| `jump_back.lua` | `g-` toggles between the last two directories — plugin state across events |

The built-in `bookmarks` plugin binds `b` to bookmark the current directory.
