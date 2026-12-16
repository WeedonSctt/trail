# Trail — Plugin API Plan

The design of Trail's Lua plugin API: what a plugin can read, what it can ask for, what it
is told about, and the rules that keep it from getting in the user's way.

It has two layers. The **first layer** is built on the `feat/plugins` branch. It was designed
against v1.9.1 and replayed onto v1.15.1 with only the changes needed to compile, so it knows
nothing about marks, background transfers, command results, the terminal panel or anything
else Trail gained in between. The **second layer**, designed here on 2026-12-15 and not built
yet, brings the API up to v1.15.1. Anything marked **planned** belongs to it; everything else
exists on the branch. §10 gives the build order and says which steps are done.

User-facing reference: [`plugin_guide.md`](plugin_guide.md). Triage entry:
[`upcoming_features.md`](upcoming_features.md) §2.14.

---

## 1. Where it started

Four functions: `trail.on_select(fn)`, `trail.on_enter_dir(fn)`,
`trail.register_action(name, fn)` and `trail.log(msg)`. Hooks received a path string
and returned nothing; an action's return value was discarded; errors went to a `debug`
log line below the default filter. A plugin could be told where the user went and do
nothing about it.

### What v1.10 to v1.15 added, and where each lands

| Trail feature | Since | In the API |
|---|---|---|
| Terminal panel | 1.10.0 | §4.13 |
| Marks, visual mode | 1.11.0 | §4.9 |
| Background `:cp` / `:mv`, progress bar | 1.11.0, 1.15.0 | §4.10, and §4.7 for a plugin's own jobs |
| `@` repeats the last operation | 1.11.0 | §4.5 |
| `U` returns from a jump | 1.11.0 | §4.12 |
| Bookmarks as destinations | 1.11.0 | §4.12 |
| `:config write` | 1.11.0 | §4.15 |
| Half-typed keys shown in the status bar | 1.11.0 | works already: a plugin's prefix is shown like Trail's |
| Truncation and empty-file notes, non-UTF-8 text | 1.11.3 | §4.6 |
| Window title | 1.12.0 | §4.16 |
| Result block, `r`, run report | 1.13.0 | §4.11 |
| Tab panel | 1.14.0 | §4.14 |
| Exit summary | 1.15.0 | §4.16 |

---

## 2. Principles

Every decision below follows from these, so they come first.

1. **A plugin can do what the user can do, through the paths the user's keys take.**
   Writes become `Action`s (or Trail commands) applied by `actions::apply`, so the
   notice channel, the dirty flag, the selection anchoring and the per-tab bookkeeping
   happen for free, and there is no second code path to keep correct.
2. **Invariant 1 holds for plugins too.** The UI thread never blocks. Lua runs on it —
   that is unavoidable while hooks can read `&AppState` — so Lua runs under a
   **budget**, and anything slow has a way off the thread that is *easier* than doing it
   inline.
3. **Nothing a plugin does is invisible.** A failed load, a runtime error, a blown
   budget and a returned failure all reach the status bar and the log, attributed to the
   plugin.
4. **Additive only.** Every existing plugin keeps working unchanged. Hooks gain a second
   argument rather than changing the first.
5. **Honest about trust.** See §6.1.
6. **A plugin names what it acts on** (planned). "The selection" can change between a plugin
   asking and Trail acting. Every function that changes files takes paths.
7. **The user's hands come first.** Nothing a plugin asks for may change the
   meaning of the key the user is about to press. See §3.5.

---

## 3. The mechanism

### 3.1 Reads: scoped functions over `&AppState`

A plugin cannot be handed `&mut AppState` — the engine lives inside it. It *can* be
handed `&AppState`: firing a hook borrows the engine immutably from the state, and a
second immutable borrow of the same state is legal.

`mlua::Lua::scope` makes that borrow available to Lua without copying anything. For the
duration of one hook call, `trail.selection`, `trail.cwd`, `trail.entries`,
`trail.config`, `trail.tabs` and `trail.mode` are scoped functions that close over
`&AppState`; when the hook returns, the scope ends and they are replaced by stubs that
raise a clear error ("only available inside a hook, action or job callback"). A plugin
that stashes one in a global and calls it later gets that error rather than a dangling
reference — which is what `scope` guarantees.

This is lazy: `on_select` fires on every keystroke, and a hook that never calls
`trail.entries()` never pays for a table per entry.

### 3.2 Writes: a request queue on the engine

Write functions push a `PluginRequest` onto a queue in the Lua state's app data. After
the hook returns and the borrow ends, the host drains the queue and applies each request
in order:

```
Lua calls trail.navigate("/tmp")
    → PluginRequest::Action(Action::Navigate("/tmp")) is queued
    → the hook returns; the &AppState borrow ends
    → plugin::host::drain applies it through actions::apply
```

Requests that fire more hooks (`navigate` → `on_enter_dir`, a selection change →
`on_select`) queue more requests, which the event loop drains in further rounds —
**at most four per input event**. A plugin that navigates on every `on_enter_dir` stops
after four hops with an error naming the loop, instead of freezing Trail.

### 3.3 The budget

Every call into Lua runs under an instruction-count hook that checks a deadline every
1 000 instructions and aborts past `[plugins] budget_ms` (default 50 ms; loading a
plugin gets ten times that). The abort is an ordinary Lua error, so it is caught and
reported like any other.

What the budget **cannot** bound is a single blocking C call — `os.execute("sleep 10")`
or `io.popen(...)` blocks inside one instruction. That is documented rather than
prevented, and it is why `trail.spawn` exists: the non-blocking way is also the easier
one.

### 3.4 Every request knows who asked

The queue holds `{ plugin, cause, request }`, where `cause` is:

| Cause | Meaning |
|---|---|
| `Action` | the user pressed a plugin's key or typed `:plugin name` |
| `Event` | a hook fired |
| `Callback` | a job, transfer or command the plugin started has finished |
| `Load` | the file's top level, at startup |

Three things need it: errors can name the plugin, `set_status` and the other one-per-plugin
slots can be kept apart (§7), and the functions that take the keyboard can insist on
`Action`. A request made while applying another request inherits its cause, so a hook cannot
launder itself into an action through `trail.command("plugin x")`.

### 3.5 Requests wait while the user is in the middle of something

A job callback can arrive at any moment, and applying its requests at once would be
dangerous. `dd` puts up `Recycle 'a.txt'? [y/Enter=yes]`, and the confirm deletes **whatever
is selected or marked when `y` arrives**. A callback that calls `trail.select("b.txt")` in
between makes `y` delete `b.txt`. The same applies to `:rename new-name`, half typed.

So the host applies requests that change the view, the marks, the settings or files only when
Trail is **settled**: in Navigation Mode, with no delete prompt and no terminal panel question
on screen. Otherwise they are **held**, in order, and applied when Trail next settles.

- **Never held:** `notify`, `error`, `set_status`, `log`, `yank`, `marks_used`,
  `spawn`, `cancel` and `progress`, and of the
  planned ones `set_title` and `set_summary`. None
  changes what a key will do.
- **Dropped instead of applied late:** a held request that means "here" (`select`, `move`,
  `go_parent`, `back`, `forward`, `command`, `run`, `close_tab` without a number) if the directory or
  the selected entry changed while it waited. The log says so.
- **Bounded:** 64 held requests; past that the newest are refused with an error.

An action bound in visual mode is not an exception: Trail leaves visual mode before applying
what the action asked for (§4.9).

### 3.6 Commands take turns

`AppState::pending_external` holds one command. Further ones a plugin asks for wait behind it,
first in, first out (`host::next_command`). The event loop runs one, settles, then takes the
next, after delivering the result of the first (§4.11). A command's return can make a plugin ask
for another, so a chain is cut at **four commands per event**, with an error, for the same
reason as the four rounds in §3.2.

### 3.7 How events reach plugins

Two ways, both inside `plugin::host::settle`, so a hook never runs in the middle of another
piece of Trail's work:

- **State that can be compared** (directory, selection, marks, tabs, terminal panel): `settle`
  compares it with what plugins were last told. `announce::changes` does this for the directory,
  selection, marks, tabs and the terminal panel. One rule covers every way the state can change,
  including ones added later. Marks are compared only when a plugin listens, and copied only
  when they differ.
- **Things that happen once** (a command ended, a transfer ended): `actions::report_run` and
  `transfer::finish` note it in a small queue in `AppState`, which `announce::deliver` empties
  at the start of each round. Nothing is noted when no plugin listens. One that ends after the
  last round waits for the next event, so that its answer is not dropped with the rest.

---

## 4. The API

### 4.1 Events

| Call | Fires | Arguments |
|---|---|---|
| `trail.on_select(fn)` | the selection changes | `path` (string), `entry` (table, §4.2) |
| `trail.on_enter_dir(fn)` | a directory is entered | `path`, `dir` (the `trail.cwd()` table) |
| `trail.on_fs_change(fn)` **(new)** | the watcher reports a change in the current directory | `path` |
| `trail.on(event, fn)` **(new)** | alias: `"select"`, `"enter_dir"`, `"fs_change"` | as above |
| `trail.on_marks_change(fn)` | entries are marked or unmarked, however it happened | `{ count, added, removed }`, the last two as path arrays |
| `trail.on_transfer(fn)` | a copy or move ends, the user's or a plugin's | the transfer result (§4.10) |
| `trail.on_run(fn)` | a `!`, `:git` or labelled `trail.run` command ends | the run result (§4.11) |
| `trail.on_tab_change(fn)` | the active tab, or the number of tabs, changes | the `trail.tabs()` table |
| `trail.on_terminal(fn)` | the panel opens, closes or changes focus; a shell starts or ends | the `trail.terminal()` table |
| `trail.on_quit(fn)` **planned** | Trail is closing | `{ cancelled }` (§4.16) |

Hooks run in load order (`[plugins] enabled` order), which is a promise.

Each also has its name in `trail.on`: `"marks_change"`, `"transfer"`, `"run"`,
`"tab_change"`, `"terminal"`, and for the planned one `"quit"`.

### 4.2 Reads — inside a hook, action, or job callback

| Call | Returns |
|---|---|
| `trail.selection()` | entry table or `nil` |
| `trail.entries()` | array of entry tables — the visible listing, in display order, respecting hidden files and an active search |
| `trail.cwd()` | `{ path, entry_count, show_hidden, sort = {by, reverse, dirs_first}, git_branch, git_dirty }` |
| `trail.config(key)` | the value of any key `:set` accepts (`"editor"` or `"general.editor"`), or `nil` |
| `trail.tabs()` | `{ count, active, list }` (1-based, §4.14) |
| `trail.mode()` | `"navigation"`, `"search"`, `"command"`, `"visual"` or `"tabs"` |
| `trail.version()` | Trail's version — available everywhere, including at load time |
| `trail.marks()`, `trail.targets()` | §4.9 |
| `trail.transfers()` | §4.10 |
| `trail.last_run()` | §4.11 |
| `trail.bookmarks()`, `trail.resolve(path)`, `trail.history()` | §4.12 |
| `trail.terminal()` | §4.13 |
| `trail.jobs()` | §4.7 |

A plugin that wants to run on an older Trail checks for the function itself:
`if trail.marks then … end`. There is no separate API version number to keep in step.

An **entry table** is `{ path, name, kind, hidden, size, modified, git, is_text, marked }`:
`kind` is `"file"`, `"dir"` or `"symlink"`; `size` is `nil` for a directory (its byte
length describes its record, not its contents — the same rule as the details column);
`modified` is Unix seconds, for `os.date`; `git` is `nil` until the git worker reports;
`is_text` is `nil` until something has previewed the file. Paths are spelled through
`pathfmt::display`, so no `\\?\` reaches a plugin on Windows.

### 4.3 Writes — queued, applied after the call returns

| Call | Effect |
|---|---|
| `trail.navigate(path)` | enter a directory (a relative path resolves against the current one) |
| `trail.select(path_or_name)` | move the selection to an entry in the current listing |
| `trail.move(n)` | move the selection `n` rows (negative is up) |
| `trail.go_parent()`, `trail.back()`, `trail.forward()` | as `h`, `u`, `Ctrl-r` |
| `trail.refresh()` | re-read the listing, keeping the selection |
| `trail.set_sort{by=, reverse=, dirs_first=}` | the active tab's order; omitted fields are kept |
| `trail.set_hidden(bool)` | show or hide hidden files |
| `trail.yank(text)` | put text on the clipboard |
| `trail.set_config(key, value)` | as `:set key value`, for this session |
| `trail.command(line)` | run a Trail command line, as if typed after `:` — `mkdir`, `mv`, `bookmark`, `jump`, `git`, `sort`, … |
| `trail.open_tab(path?)`, `trail.close_tab()` | as `Ctrl-t`, `Ctrl-w` |
| `trail.run(cmd, opts?)` | suspend Trail and run a command in the terminal, as `!`; `cmd` is a string (through `[general] shell`) or an argv table; `opts.pause` overrides `shell_pause` |
| `trail.notify(msg)`, `trail.error(msg)` | the status bar and the log |
| `trail.set_status(text)` **(new)** | a persistent segment in the status bar; `nil` clears it. Each plugin has its own, shown in load order |
| `trail.rename(path, new_name)` | rename a named entry, which `:rename` cannot: it takes only the selection. Never overwrites. A mark on the entry follows it to the new name |

"As if typed" includes `!`: `trail.command("!cargo test")` runs a shell command.

`trail.command("mv docs")` has a trap worth stating in the guide: typed or not, `:mv` and
`:cp` act on the **marks** when there are any, and on the selection otherwise. A plugin that
knows which files it means uses `trail.transfer` (§4.10).

### 4.4 Returning from an action

`trail.register_action(name, fn)` handlers receive the argument string. What they return
is the outcome:

| Return | Result |
|---|---|
| nothing, `nil`, `true` | success, silent |
| a string | success, shown as a notice |
| `false` or `false, "reason"` | failure, shown as `plugin <name>: reason` |
| a Lua error | failure, shown the same way |

### 4.5 Keys — `trail.bind(keys, action, arg?)` **(new)**

Binds a Navigation Mode key or sequence to a registered action: `trail.bind("gv",
"open_in_code")`, `trail.bind("ctrl-g", "git_log")`. Keys use the `[keymap]` spelling.

**A plugin can claim keys Trail does not use; it cannot take one over.** The configured
keymap (defaults included) is consulted first, so `trail.bind("j", …)` never fires.
Multi-character bindings join the prefix machinery, so `gv` makes `g` wait for a second
key exactly as `gg` does. A binding that can never fire is reported at startup.

- **Visual mode.** `trail.bind("gz", "zip", nil, { modes = { "navigation", "visual" } })`.
  Navigation only remains the default. See §4.9 for what the action acts on.
- **`@`.** `trail.register_action("zip", fn, { repeatable = true })` lets `@` repeat the
  action when it was run from a key. Typed as `:plugin zip` it is repeated already, because
  `@` repeats any typed command. It is off by default: `@` is for operations on files, and a
  plugin key that only moves around must not replace the `dd` the user wants to repeat. What
  a plugin does in a hook never changes what `@` repeats.

### 4.6 Previewers — `trail.register_previewer{...}` **(new)**

```lua
trail.register_previewer{
  name = "json",
  extensions = { "json" },
  command = { "jq", "-C", ".", "{path}" },
}
```

A previewer is **declarative**: a match (`extensions`, and/or exact `names`) and a
command, where `{path}` is replaced by the selected file's path. It never runs Lua on the
preview path. Trail runs the command on the worker pool, captures stdout, strips ANSI
colour, bounds it by `[preview] max_lines`, and delivers it through the generation guard
like every other preview — so a slow command shows `Loading…` and a stale result is
dropped, and invariant 1 and invariant 2 both hold by construction. A command that fails
or times out (`timeout_ms`, default 5 000) shows its error in the pane instead.

Plugin previewers are consulted before the built-in ones, in load order.

Output cut at `max_lines` already shows Trail's "stops early" note. **Planned**, so a plugin
preview follows the other rules built-in previews gained in v1.11.3:

- output is decoded with `preview::text::decode_text`, so a tool that writes Windows-1252 or
  UTF-16 is readable, where today it is decoded as UTF-8 with replacement characters;
- a command that succeeds and prints nothing shows `(no output)`. Today it shows
  `(empty file)`, which is wrong about the file.

The earlier draft deferred Lua previewers because a provider must answer synchronously
or defer to a worker, and Lua can do neither safely. A declarative previewer sidesteps
the question: Lua runs once, at load time, to *describe* the previewer, and Rust runs it.

### 4.7 Jobs — `trail.spawn{...}` **(new)**

```lua
trail.spawn{
  cmd = { "git", "log", "-1", "--format=%s", "--", path },
  cwd = trail.cwd().path,        -- optional
  on_exit = function(result)     -- { ok, code, stdout, stderr }
    trail.set_status(result.stdout)
  end,
}
```

Runs a command on the worker pool and calls `on_exit` back on the UI thread, with the
read and write surface available, when it finishes. This is the non-blocking way to do
anything slow, and the answer to "may hooks leave the UI thread?" (§6.2): the hook
doesn't — the *work* does. `trail.spawn` returns a job id. A result for a selection the
user has already left is the plugin's to check (`trail.selection()` is right there),
and the shipped examples show how.

#### Long jobs

```lua
local id
id = trail.spawn{
  cmd = { "rclone", "copy", src, "drive:" },
  title = "uploading",                      -- shows the job in the status bar
  on_output = function(lines)               -- stdout, as it arrives
    local done, total = parse(lines[#lines])
    trail.progress(id, { done = done, total = total })
  end,
  on_exit = function(result) … end,
}
```

| Addition | Meaning |
|---|---|
| `title` | shows the job beside the transfers: `uploading 42%`. Without it the job is silent, as now |
| `on_output(lines)` | complete stdout lines in batches, at most ten times a second, the rate transfers use. Lines are dropped, oldest first, if a plugin falls behind, and `on_exit` says how many |
| `trail.progress(id, { done, total, text })` | moves the job's bar. With no `total` it shows `text` alone |
| `trail.cancel(id)` | stops a job. `on_exit` is called with `cancelled = true` |
| `timeout_ms` | stops it after that long. None by default |
| `stdin` | text to feed it, for tools that read a file list |
| `wait_on_exit` | see §6.6 |
| `trail.jobs()` | the calling plugin's running jobs: `{ id, title, elapsed }` |

`result` gains `cancelled`, `timed_out` and `truncated`. Stdout and stderr are each kept up to
1 MiB.

The bar is the one transfers draw: `progress::lay_out` takes a word, a percentage and details
and fits them in a width, and `progress::describe` fills them in for a transfer.

A carriage return ends a line as well as a line feed, because that is how a tool redraws its own
progress. A job that cannot start, for an unknown bookmark in `cwd`, still has its `on_exit`
called.

Jobs run through `tokio::process` with `kill_on_drop`, as previewers do. That is
what makes cancelling, streaming and timeouts possible, and a running job does not hold one of
the 32 blocking threads that previews, git status and copies share. At most eight jobs run at
once; the rest queue.

### 4.8 Utilities

`trail.log(msg)` (now at `info`, attributed), `trail.version()`.

`print` writes to Trail's log. Lua's own goes to stdout, which is the screen Trail is drawing
on (invariant 7).

### 4.9 Marks and targets

| Call | Does |
|---|---|
| `trail.marks()` | the marked paths, in path order |
| `trail.mark(paths)`, `trail.unmark(paths)` | `paths` is one path or an array; relative ones resolve against the current directory |
| `trail.clear_marks()` | unmark everything |
| `trail.targets()` | **what an operation should act on now** |

`trail.targets()` is the important one. It returns `{ source, paths }` and follows the rule
`dd` follows: the range in visual mode, else the marks, else the selection. `source` is
`"visual"`, `"marks"`, `"selection"` or `"none"`. A plugin that uses it behaves like the rest
of Trail without its author having to know the rule:

```lua
trail.register_action("zip", function()
  local t = trail.targets()
  if t.source == "none" then return false, "nothing to zip" end
  …
end, { repeatable = true })
```

Marks are shared by every tab, so `paths` can name files outside the current directory, and a
marked file may have been deleted since. `trail.mark` refuses a path that does not exist.

A rename is applied at once but the listing is read again only after the last of a run of
them (`files::relist`), so numbering a few hundred files does not read the directory a few
hundred times. The selection and any marks follow the renamed entry, including marks on
things inside a renamed folder.

**Visual mode.** An action bound there runs with the range available through `targets()`.
Trail then returns to Navigation Mode without marking the range, as it does after `dd`.

**The exit summary** warns about marks that were never used. Marks on a renamed entry count
as used, and so do those passed to `trail.transfer`. For anything else the plugin does with them, such as zipping,
`trail.marks_used(paths)` says so.

### 4.10 Copies and moves

```lua
trail.transfer{
  kind = "copy",                  -- or "move"
  from = trail.targets().paths,   -- a path or an array
  to = "@backup",                 -- an existing folder; @name is a bookmark
  on_done = function(result) … end,
}
```

It runs through `transfer::start`, so it has the background worker, the progress bar, the
"still copying" line at exit and the refresh that `:cp` has. Like `:cp` it **never
overwrites**: a taken name is reported as skipped. To choose the new names, pass
`items = { { from = …, to = … }, … }` with full destination paths instead of `from` and `to`.

| | |
|---|---|
| the result | `{ id, kind, source, ok, done = { { from, to } }, skipped, vanished, failed = { { path, reason } } }` |
| `source` | `"user"`, or the name of the plugin that started it |
| `trail.transfers()` | those running: `{ id, kind, source, counting, entries_done, entries_total, bytes_done, bytes_total, percent, into }` |

`on_done` answers one transfer; `trail.on_transfer` (§4.1) hears all of them, which is what a
"tell me when a copy finishes" plugin wants. A plugin's failed transfer is not counted as a
failed *command* in the exit summary, since the user typed none. `TransferJob` and
`TransferReport` carry who asked as an `Origin`; a copy a plugin starts with `trail.command`
is the plugin's too. A transfer that cannot start, because `to` is no directory, still ends in
a result with every entry in `failed`, so `on_done` is always answered.

There is no cancel, because Trail has none for its own transfers.

### 4.11 Command results

`trail.run` takes three more options:

| Option | Effect |
|---|---|
| `label` | the run is shown as a command of the user's: a result block with `r` to run it again, and a report in the status bar. Without one it reports only a failure, as now |
| `cwd` | where to run; the current directory by default |
| `on_exit` | called with the result once Trail has the screen back |

```lua
trail.run("cargo test", {
  label = "cargo test",
  on_exit = function(r)
    if not r.ok then trail.set_status("tests failing") end
  end,
})
```

The **run result** is `{ label, program, source, ok, code, reason, elapsed, cwd }`. `reason`
is set when the command could not start, `code` is `nil` when it was killed, and `elapsed` is
in seconds. If the user pressed `r`, there is one result, for the last run.
`trail.last_run()` returns the newest for the session, or `nil`.

`trail.on_run` hears `!`, `:git` and labelled runs, not the editor or the OS file handler. A
run shows its output on the terminal and Trail never sees it, so there is no `stdout` here. A
plugin that wants the output uses `trail.spawn`.

### 4.12 Places: bookmarks and jumps

| Call | Does |
|---|---|
| `trail.bookmarks()` | `{ { name, path }, … }`, by name |
| `trail.add_bookmark(name, path?)` | the current directory by default; `:bookmark` can only do that one |
| `trail.remove_bookmark(name)` | there is no command for this |
| `trail.resolve(path)` | expands `@name/sub` and makes a relative path absolute; `nil, reason` for an unknown bookmark |
| `trail.navigate(path, { jump = true })` | records the jump, so `U` returns from it, as after `:jump` |
| `trail.return_from_jump()` | as `U` |
| `trail.history()` | `{ can_back, can_forward, jump_from }`, where `jump_from` is where `U` would go |

`navigate` accepts `@name` in every form. `jump` is off by default because a plugin that
follows the user around from a hook would otherwise bury the jump they want to return from.

The branch's `bookmarks` module is the same store `:bookmark`, `:jump` and `:mv @docs` use.
Nothing is duplicated; these functions expose it.

### 4.13 Terminal panel

| Call | Does |
|---|---|
| `trail.terminal()` | `{ visible, focused, maximized, active, shells = { { id, n, profile, plugin } } }` |
| `trail.term_open{ command, cwd, profile, focus }` | starts a **new** shell in the panel, runs `command` in it, and returns its id |
| `trail.term_show{ focus }`, `trail.term_hide()` | the panel |
| `trail.term_close(id)` | closes a shell the plugin opened, asking first as `[terminal] confirm_close` says |

`id` stays with a shell for its life; `n`, the number on its tab, shifts when another closes.
`plugin` names the plugin that opened it, or is `nil`.

- **A plugin never types into an existing shell** (§6.4). There is no function that sends text
  to one, whoever opened it: once a shell is on screen, the user may be typing in it.
  `command` is the only way in, and it may not contain control characters. It is sent as soon
  as the new shell has printed something, so before the user can have typed into it.
- **Focus needs an action.** `focus = true` works only when the user pressed a key for it
  (§3.4). From a hook or a callback the shell opens without the keyboard, and it is refused
  while the user is typing in another shell. `trail.command("term …")` already follows this
  rule, and refuses `term close` outside an action because closing can ask a question.

Not provided: reading what a shell printed, and whether it is busy. The first would hand every
plugin whatever the user's shell shows. The second reads the process table, tens of
milliseconds that a hook must not spend on the UI thread.

### 4.14 Tabs

`trail.tabs()` gains `list = { { n, path, active }, … }`, in the panel's order.

| Call | Does |
|---|---|
| `trail.switch_tab(n)` | go to tab `n` |
| `trail.close_tab(n?)` | close tab `n`, or the active one as now. The last tab stays |

Tabs have no identity beyond their number, and a number shifts when a tab opens or closes.
A plugin that remembers a tab remembers its path. A held `switch_tab(n)` or `close_tab(n)` is
dropped if the number of tabs changed while it waited.

### 4.15 Settings

`trail.set_config(key, value)` lasts for the session and is not recorded for `:config write`,
which saves what the *user* changed. `trail.command("set …")` is the same, and
`trail.command("config write")` needs an action (§3.4).

#### Saving one of Trail's settings

`trail.set_config(key, value, { save = true })` writes that one key to `trail.toml` at once,
through `persist::write_settings`, and leaves the user's own unsaved changes alone. It needs an
action, and it says what it did: `plugin zip saved navigation.sort_by to …`.

#### A plugin's own config file

Each plugin has `plugins/<name>.toml` in Trail's config directory. A folder of its own, because
`<name>.toml` beside `trail.toml` would let a plugin called `trail` collide with it.

```lua
local opts = trail.options{ remote = "drive:", level = 5 }   -- the defaults
…
trail.save_options{ level = 9 }
```

| Call | Does |
|---|---|
| `trail.options(defaults)` | the file's values over `defaults`. Works at load time, which is when a plugin wants it |
| `trail.save_options(table)` | writes the keys given and leaves the others, comments and layout as they are |

- The file is the plugin's, so saving needs no action and makes no announcement. The user can
  edit it by hand too.
- It is never created until something is saved. A missing file means the defaults.
- A file that is not valid TOML fails the plugin's load, with the line named in the status
  bar. Falling back to the defaults in silence would look like settings being ignored.
- With `defaults` given, a key in the file that is not among them is reported, the rule
  `trail.toml` follows (invariant 8), and so is a value of another type. The default is used in
  its place. An empty table as a default accepts any list or table.
- Both act at once instead of through the request queue. They touch nothing of Trail's, so there
  is nothing to wait for, and a mistake is an error at the call. Saving also works in `on_quit`.
- Only the calling plugin's own file. Values are strings, numbers, booleans, arrays and tables.

### 4.16 Leaving a trace: exit summary and window title **planned**

| Call | Does |
|---|---|
| `trail.set_summary(text, { warning = false })` | one line per plugin in the exit summary: `backup: 3 files uploaded`. `nil` removes it |
| `trail.set_title(text)` | adds to the terminal title: `trail src · 2 uploads`. `nil` removes it |
| `trail.on_quit(fn)` | a last chance to set the line above, or write a file |

- An ordinary summary line shows at `exit_summary = "full"`, a warning at every level but
  `"off"`, in the same place and colour as Trail's. One line per plugin, cut to the width.
- The title stays off when `[general] terminal_title` is `"off"`. Control characters are
  dropped from both, as they are from a directory name.
- `on_quit` runs once the user's quit has been accepted, under the ordinary budget, with the
  read functions available. It cannot stop the quit, and of the requests it makes only
  `set_summary` and `log` are honoured: there is no session left to change.

---

## 5. What a plugin may *not* change, and why

Unchanged from the first draft, and enforced by construction — there is no API that
reaches these:

| State | Why not |
|---|---|
| `entries` directly | A projection of the filesystem. Change the filesystem and `refresh()`. |
| `preview.*` | Owned by the generation guard (invariant 2). Previewers go through the guard. |
| `git` | Worker-owned; a write would be overwritten unpredictably. |
| `pending_delete` | A plugin that could raise the delete prompt could get `y` to confirm a delete the user never asked for. |
| `mode` | A hook that moved the user into Search or Command Mode would change where their next keystroke lands. |
| `pending_*`, `command_history`, `tab_state` | Input-layer mechanics; reaching them is injecting keystrokes. |
| `plugin_engine` | Re-entrancy. |
| `last_repeatable` | What `@` does belongs to the user. An action can opt in to being repeated (§4.5); nothing can be planted there. |
| The terminal panel's questions | As with `pending_delete`: a plugin must not be able to answer one, or put one up that `y` then answers. `term_close` from a hook or callback on a busy shell is refused rather than asked. |
| A transfer in progress | Trail has no way to stop its own. |

---

## 6. Decisions

§6.1 and §6.2 were approved on 2026-11-03, §6.3 to §6.7 on 2026-12-15.

### 6.1 May a plugin touch the filesystem? — **Yes, and it always could.**

The first draft proposed an `allow_fs` gate. It would have been theatre: plugins run in
a full Lua with `io` and `os`, so `os.remove` and `io.open(path, "w")` already exist.
Trail loads only plugins the user names in `[plugins] enabled`, from their own config
directory — the same trust model as vim, Neovim and every shell's rc file. A gate on
Trail's own helpers would restrict the polite path and leave the direct one open.

So: **plugins are trusted code**, and the documentation says so on its first page. What
Trail adds is the *integrated* path — `trail.command("mkdir build")`, `trail.command("mv
...")` — which goes through `fs_ops`, reports through the notice channel, and refreshes
the listing. There is deliberately no `trail.delete`: deleting through Trail means the
confirmation prompt, and a plugin must not be able to raise it (§5).

### 6.2 May hooks leave the UI thread? — **No. Work may.**

Of the three options — document a budget, a watchdog, move hooks to the worker pool —
this takes the second and adds the escape hatch the third was reaching for:

- **Hooks stay on the UI thread, under the budget** (§3.3). They keep their ordering
  guarantee and their read access to `&AppState`, which moving them off-thread would
  have cost (it would have needed an owned snapshot per call and `mlua`'s `send`
  feature, and turned this into a MAJOR release).
- **Slow work moves off-thread through `trail.spawn`** and declarative previewers, both
  of which run on the existing worker pool and come back over the existing channel.

### 6.3 May a plugin change things while the user is mid-command? — **No. It waits.**

§3.5. The alternative is to apply everything at once and let a plugin check `trail.mode()`
first. Every plugin would have to remember, and the price of forgetting is the wrong file
deleted.

### 6.4 May a plugin type into the user's shells? — **No. It may open a new one.**

§4.13. The proposal was to allow it when the user pressed the plugin's key. The maintainer
refused it altogether: a plugin runs its commands in a new panel shell. Trail cannot tell a
prompt from a running `vim`, so even a welcome command could be typed into the wrong thing.

### 6.5 May a plugin save settings? — **Yes, and each plugin has its own config file.**

§4.15. `trail.toml` is the user's file. A plugin could edit it with `io` anyway (§6.1), so
this is the polite path: one key at a time, from an action, keeping comments and layout, and
saying what it did. A plugin's own settings go in its own file, which the maintainer added to
the proposal.

### 6.6 What happens to a plugin's jobs when Trail closes? — **They are stopped.**

A running job used to hold Trail's process open after the user quit, with nothing on screen to
say why. A job that never ends meant a prompt that never came back.
Stopping them is the right default, since most jobs fetch something to show. A job that must
finish, such as an upload, passes `wait_on_exit = true`; Trail then waits for it and prints a
line saying so, as it does for a copy. On Windows, stopping a job started through a shell
string stops the shell and may leave its child running. The argv form does not have that
problem, and the guide recommends it.

### 6.7 Is there still no `trail.delete`? — **Still none.**

Marks make it tempting: "delete the marked files" is one line. But a plugin can already mark
files, and the user can press `dd`, see the count and confirm. That is better than any prompt
a plugin could raise.

---

## 7. Details that bite, and what was done

- **Hook arguments.** Hooks keep the path string as the first argument; the entry table
  is the second. Changing the first would have broken every `"x: " .. path` in the wild.
- **Stale queued actions.** `select(path)` on a listing that changed falls back through
  `restore_selection`, so it is benign. Documented.
- **Re-entrancy.** Four drain rounds per input event, then an error (§3.2).
- **Load errors.** Collected at startup and shown in the status bar, not just logged.
- **Key conflicts.** Reported at startup (§4.5).
- **`is_text` is usually `nil`.** Documented in the entry-table reference.

### Faults in the first layer, fixed on 2026-12-15

Found by reading it against v1.15.1.

| # | Fault | Fix |
|---|---|---|
| 1 | A callback can change the selection under a delete prompt or a half-typed command | hold requests, §3.5 |
| 2 | A running `trail.spawn` job keeps Trail's process open after quitting, without a word | §4.7, §6.6 |
| 3 | Two `trail.run` calls in one hook: the first is lost | queue, §3.6 |
| 4 | `trail.set_config` is saved by the user's next `:config write` | do not record it, §4.15 |
| 5 | `set_status` has one slot, so two plugins overwrite each other | one per plugin, joined with ` · ` in load order |
| 6 | `on_select` fires on every re-preview, so a file changing on disk looks like a new selection | compare the path, §3.7 |
| 7 | After a command, `on_select` runs but what it asks for waits for the next key press | settle after each command, `finish_event` in `main.rs` |
| 8 | A hook can take the keyboard with `trail.command("term")` | focus needs an action, §4.13 |
| 9 | `trail.version()` reads `CARGO_PKG_VERSION`, so a dev build claims to be the release | use `crate::version::VERSION` |
| 10 | `print` draws over the screen | send it to the log, §4.8 |
| 11 | A job's output is kept without limit | 1 MiB per stream, §4.7 |
| 12 | `trail.config` does not find bare `[terminal]` names | §4.15 |
| 13 | The guide's list of free keys is from v1.9.1. `p`, `t`, `v` and `U` are taken now | today's free keys: `a b c e f i n r w x z`, the capitals except `G J K R U`, and `g` sequences except `gg` |

---

## 8. What this does not do

- **Mode changes and search filters.** §5.
- **Persistent plugin storage.** A plugin can write its own file with `io`; a Trail-owned
  store is a product decision (where it lives, when it is written) for when two plugins
  need one.
- **Plugin actions in `[keymap]`.** `trail.bind` covers it from the plugin side. Letting
  the user rebind a plugin's action from `trail.toml` means teaching the keymap validator
  about names that only exist after plugins load.
- **A plugin manager.** `[plugins] enabled` and a `.lua` file remain the whole story.
- **Other scripting languages.** Lua only; WASM stays deferred in the Decision Log.
- **Timers.** Nothing in v1.10 to v1.15 needs one, and a plugin that polls is a plugin that
  costs something while the user is away. `on_fs_change` and jobs cover the known cases.
- **Panels and prompts drawn by plugins.** Asking the user a question, or showing a list to
  pick from, would be the largest gap left once this is built. It needs its own design: who has
  the keyboard, and how a plugin's question is told apart from Trail's.
- **Reading the preview.** `preview.*` belongs to the generation guard, and what is shown may
  be a truncated or decoded form. A plugin that wants the file reads the file.

---

## 9. Version impact

MINOR throughout. Every function is new, hook signatures only gain arguments, and the one
new config key (`[plugins] budget_ms`) defaults to a value no existing plugin plausibly
exceeds. The behaviour change worth a line in the notes: plugin errors that used to be
silent now reach the status bar.

The second layer is MINOR too. Most of it only adds functions, fields and optional arguments.
Where it changes behaviour (held requests, `set_config` not being recorded, `on_select` firing
less often, jobs stopped at exit), it changes what the branch does, which no release has
shipped. That is the reason to build step 0 below **before** the first release of the API:
afterwards each would be a change under somebody's plugin.

---

## 10. Build order

Each step leaves the branch working and tested, and the API could be released after any of
them from step 0 on.

| Step | What | Why here |
|---|---|---|
| 0, **done** | §3.4 to §3.6, and the faults in §7 | changes behaviour, so it comes before a release; everything after needs the cause and the holding rule |
| 1, **done** | Marks, `targets`, visual bindings, `@`, `rename` (§4.5, §4.9) | the most useful step: plugins that work on many files |
| 2, **done** | Transfers (§4.10), command results (§4.11) | the two one-off events share §3.7's queue |
| 3, **done** | Long jobs (§4.7) | splits the progress bar, which step 2 has just put in front of plugins |
| 4, **done** | Bookmarks and jumps, tabs, settings (§4.12, §4.14, §4.15) | small, and independent of each other |
| 5, **done** | Terminal panel (§4.13) | the most to test by hand |
| 6 | Exit summary, window title, `on_quit`, previewer rules (§4.6, §4.16) | finishing touches |

Write functions live in `src/plugin/writes.rs` and registration in `api.rs`. Both will pass the
500-line ceiling as steps land, and split by area when they do.

Every function gets a test in `tests/integration/plugin_api_tests.rs`, an entry in
`docs/plugin_guide.md` and a line in `CHANGELOG.md` in the same step. These need a test of
their own, because getting them wrong costs the user something:

- `trail.select` from a callback while the delete prompt is up, then `y`: the file named in
  the prompt is the one deleted.
- A held `trail.command("rename x")` after the selection moved: nothing is renamed.
- `trail.transfer` onto a taken name: skipped, and the existing file is unchanged.
- `trail.set_config` followed by the user's `:config write`: the plugin's key is not in the
  file.
- `focus = true` from a hook: the keyboard stays where it was.
- A plugin that calls `trail.run` from its own `on_exit`: stopped after four.

Checked by hand: the terminal panel functions in a real terminal, and quitting with a job
running.

---

## 11. Example plugins

Each is written with the step that makes it possible, and shows one idea.

| Plugin | Step | Shows |
|---|---|---|
| `zip_targets.lua` | 1 | `targets`, a visual mode binding, `@`, a job |
| `number_files.lua` | 1 | renaming the marked files `001-…`, `002-…` with `trail.rename` |
| `backup.lua` | 2 | copying the targets to `@backup`, and saying how it went |
| `test_status.lua` | 2 | `on_run` keeping the last test result in the status bar |
| `upload.lua` | 3 | a progress bar, cancelling, `wait_on_exit`, a summary line |
| `project_tabs.lua` | 4 | opening a tab for each of a set of bookmarks |
| `run_here.lua` | 5 | running the selected script in a panel shell |

`jump_back.lua` stays: `U` returns from a jump, which is not the same as toggling between the
last two directories.
