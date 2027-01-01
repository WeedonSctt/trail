# Changelog

All notable user-facing changes to Trail are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
Trail follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as
`docs/release_process.md` §7 defines it — judged from the **user's** point of
view, where the keybindings, the config file, the CLI flags and the shell
wrapper contract are the public API.

## How to use this file

- Add to `## [Unreleased]` as the work lands, not at release time. A change that
  is only described in a commit message is a change no user will ever read.
- Group entries under `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` or
  `Security`. Omit a heading rather than leaving it empty.
- Write the entry for someone upgrading, not for someone reviewing the diff:
  what they can now do, or what will behave differently, and the config key or
  binding that controls it.
- On release, rename `[Unreleased]` to `[X.Y.Z] - YYYY-MM-DD` and open a fresh
  `[Unreleased]` above it. This is step 2 of the release sequence in
  `CLAUDE.md` §8, alongside the version bump.

This file starts at v1.8.0. Earlier releases are described in their GitHub
release notes and in `docs/upcoming_features.md` §6, which records what each
assessed defect was and what was done about it; they are deliberately not
back-filled here, because a changelog reconstructed after the fact says what
the commits said rather than what the users saw.

## [Unreleased]

## [1.19.6] - 2026-12-31

### Fixed

- **`gi` names the commit git names.** For a file changed on a branch that was later
  merged, `gi` showed the merge commit; it now shows the commit that made the change, the
  one `git log -1 -- <file>` reports. Git is the reference for everything `gi` shows.
- **`o` no longer flashes the screen.** Opening a file or folder with the system's program
  used to hand the terminal over and take it back, as a `!` command does, so the shell's
  screen showed for an instant. The program now starts in the background, and an error, if
  any, still shows in the status bar. On Linux without a desktop session (over SSH, say),
  `o` hands the terminal over as before, since `xdg-open` may run a program there.

## [1.19.5] - 2026-12-23

### Fixed

- **Images land in the preview again in WezTerm on Windows,** instead of in the window's
  bottom-right corner. Windows' console layer only tells the terminal where the cursor is
  while the cursor is visible, and Trail keeps it hidden, so an image was drawn where the
  last character had been. Trail now shows the cursor for the instant an image is sent.

## [1.19.4] - 2026-12-23

### Fixed

- **Programs take `Enter` again in a terminal tab where Trail has run, on Windows.** Trail
  switches the terminal into a keyboard mode it needs for `Ctrl+.`, and left it on: `nvim`,
  `python` and the shell itself, run from Trail or after it in the same tab, then received
  keys they could not read. Trail now switches it off before running a program and when it
  exits, and back on only while it has the screen itself.

## [1.19.3] - 2026-12-23

### Fixed

- **The search box has a cursor.** `←`/`→` and `Home`/`End` move it, typing and `Ctrl-v`
  insert at it, `Backspace` deletes before it and `Delete` after it, so a typo in the middle
  of a search no longer means erasing back to it. `→` at the end of the query still opens
  the match, as it did before.

## [1.19.2] - 2026-12-23

### Fixed

- **`Tab` completes paths whatever their case on Windows.** `:cd doc` + `Tab` now finds
  `Documents`, as the path itself would. Also for `:mv` and `:cp` destinations. Elsewhere,
  where `doc` and `Doc` can be different folders, case still has to match.

### Known issues

- **On Windows, programs can stop taking `Enter` in a terminal tab where Trail has run**
  (issue 54): `nvim` and `python`, started from Trail or later from the shell in that tab.
  A new tab works. The suspected cause, a keyboard mode Trail switches on and never off, is
  being checked.

## [1.19.1] - 2026-12-23

### Fixed

- **`gi` no longer says `not a git repository` on a folder that is one.** When the current
  folder is outside any repository but the selected folder is a repository, the git view
  now shows `repository · <branch>` and that folder's last commit.

## [1.19.0] - 2026-12-23

### Added

- **A git view in the status bar, `gi`.** It shows the selected entry's state, the branch
  and whether the repository has changes, then the last commit that changed the entry: its
  hash, how long ago, the author, and the first line of its message. For a folder, the last
  commit that changed anything inside it. It follows the selection until `gi` again or
  `Esc`, and drops the message, author, age and hash in that order as the bar narrows. The
  history is read in the background, so moving never waits on git.
- **An anchor for relative paths, `ga` or `:anchor`.** `yr` copies paths relative to the
  folder Trail started in; the anchor makes it the current folder instead, until
  `:anchor reset`. Each tab has its own, or one for all with `[navigation] anchor_scope =
  "shared"`, and the status bar shows `anchor: <folder>` while one is set.
- **`:cd <path>` goes to a typed or pasted path.** A file's path goes to its folder and
  selects the file; quotes from Windows' "Copy as path" are dropped; `~`, `..` and `@name`
  work; `:cd -` goes back and `:cd` alone goes to the anchor. It counts as a jump, so `U`
  returns.
- **Find a file anywhere below the current folder: `/@name`.** A search starting with `@`
  matches every path below the current folder instead of the folder itself, skipping what
  `.gitignore` excludes. Matches fill in as the tree is walked, and `Enter` goes to the
  match's folder with it selected; `U` comes back.
- **`:messages` lists the session's last 20 messages** with their time.
- **A plugin API that can do things.** Plugins could only watch and log; they can
  now read the selection, the listing and the config (`trail.selection()`,
  `trail.entries()`, `trail.cwd()`, `trail.config()`), navigate, select, sort and
  run Trail commands (`trail.navigate`, `trail.select`, `trail.command`, …), put
  messages and a standing segment in the status bar (`trail.notify`,
  `trail.set_status`), and run commands in the terminal (`trail.run`). The full
  reference is `docs/plugin_guide.md`.
- `trail.bind(keys, action)` gives a plugin action a key. A plugin can claim keys
  Trail does not use but cannot take one over; a binding that can never fire is
  reported at startup.
- `trail.spawn{ cmd, on_exit }` runs a command in the background and calls back
  with its output, so a plugin can do slow work without freezing Trail. Closing Trail
  stops it, unless it was started with `wait_on_exit = true`.
- Plugins stay out of your way: what one asks for waits while you answer a prompt or type
  a command, so it cannot change which file your `y` deletes, and only a key you press lets
  one move the keyboard to the terminal panel.
- `trail.register_previewer{ extensions, command }` previews matching files with
  a command's output — `jq` for JSON, for example. It runs off the UI thread with
  a timeout, like Trail's own previews.
- `trail.on_fs_change` fires when files change in the current directory.
- `[plugins] budget_ms` (default `50`): how long one call into a plugin may run
  before Trail stops it and says which plugin it was.
- Plugins work with marks: `trail.targets()` gives what `dd` would act on (the visual
  range, else the marks, else the selection), `trail.mark` and `trail.unmark` change the
  marks, and `trail.on_marks_change` reports changes. `trail.rename(path, name)` renames
  any entry.
- A plugin's key can work in visual mode (`modes`), and `@` can repeat its action
  (`repeatable`).
- Plugins can copy and move files with `trail.transfer`, in the background with the progress
  bar and never over an existing file, and hear how every copy ended (`trail.on_transfer`).
- Plugins can hear how a terminal command ended: `on_exit` for their own `trail.run`,
  `trail.on_run` for the user's `!` and `:git` commands.
- A plugin's background job can show a progress bar, be cancelled, have a time limit, be fed
  input, and pass its output on line by line.
- Plugins work with bookmarks, jumps and tabs: `trail.bookmarks()`, `trail.add_bookmark`,
  `@name` wherever they give a path, jumps that `U` returns from, `trail.switch_tab` and
  `trail.on_tab_change`.
- Each plugin can have a config file, `plugins/<name>.toml`, read with `trail.options` and
  written with `trail.save_options`. With a key you press, a plugin can also save one of
  Trail's settings to your config file, and says so when it does.
- Plugins can run a command in a new terminal panel shell (`trail.term_open`), show and hide
  the panel, and hear when it changes (`trail.on_terminal`). They can never type into a shell
  that is already open.
- Plugins can add to the terminal's title (`trail.set_title`), leave a line in the exit summary
  (`trail.set_summary`) and act when Trail closes (`trail.on_quit`).
- Example plugins in `examples/plugins/`. Among them, `zip_targets` archives the marked files
  with `gz`, `number_files` numbers them with `gn`, `backup` copies them to a bookmarked
  directory with `gb`, and `test_status` keeps the last test result in the status bar.

### Changed

- **Messages last longer.** An error now stays in the status bar until `Esc` (which then
  does nothing else) or the next message; other messages stay at least 3 seconds before a
  key clears them, so moving right after a yank no longer wipes `yanked: …` unread.
- Plugin errors — a plugin that fails to load, a hook that raises, an action that
  fails — now appear in the status bar, named after the plugin. They used to go
  only to a debug-level log line, so a broken plugin looked like one that did
  nothing.
- `on_enter_dir` now fires for every change of directory — `h`, `u`, `Ctrl-r`,
  `:jump`, tab switches — and for the directory Trail starts in. It used to fire
  only for `l`/`Enter` into a directory.
- Hooks receive an entry table as a second argument; the first is still the path.
  Existing plugins keep working.
- The built-in `bookmarks` plugin's `bookmark_add` and `bookmark_jump` actions now
  add and jump rather than only logging, and `b` bookmarks the current directory
  when the plugin is enabled.

### Fixed

- `:set exit_summary` was left out of `:config write` without a word. Setting it as
  `general.exit_summary` was saved.
- `:term close` could close the wrong shell, if the one it asked about ended by itself before
  you answered.

### Fixed

- **The preview scrolls one row at a time past a wrapped line.** `J`/`K` and `Shift+↓`/`↑`
  moved a whole line, so a line wrapped over two or three rows left the pane in one jump.
- **Text after a combining accent stays in its columns.** A previewed line with a letter
  plus a combining mark, such as `моло́ко́`, pushed the rest of the line right and into the
  left panel on Windows. Accents are now joined to their letter where Unicode has a single
  character for it (`é`), and dropped where it has none (`о́` shows as `о`).
- **Moving through images no longer stalls the list for a moment** with
  `image_protocol = "sixel"` (and, less noticeably, the others). The image is now encoded for
  the pane in the background, not while the screen is being drawn.

### Known issues

- **The status bar shows one thing at a time.** While the git view is on, or a message or
  an error is showing, it covers the rest of the bar: the search text you are typing, the
  number of marked items, and the other status are hidden until the view is closed (`gi`,
  `Esc`) or the message goes. The git view does follow the selection during a search. A
  redesign of the status bar is planned to show them side by side.
- **Images can land in the bottom-right corner in WezTerm on Windows** (issue 35), outside
  the preview panel. The cause is still being looked for.

## [1.18.1] - 2026-12-23

v1.18.0 was tagged but never released: its release build stopped on a test that assumed
every machine has a system clipboard. v1.18.1 is the same release with that test fixed.

### Added

- **Yanks work without a system clipboard.** Over SSH, on a server or in a Linux console,
  `ya`, `yr`, `yn` and `yc` used to fail. They now go to the terminal's own clipboard (OSC
  52, which WezTerm, kitty, iTerm2, Windows Terminal, foot and Alacritty accept), and Trail
  keeps its own copy as well.
- **`Ctrl-v` pastes the last yank** into the `:` command line and into search, and into the
  terminal panel when there is no system clipboard.
- **`[general] clipboard`**: `auto` (the default) tries the system clipboard first,
  `terminal` always uses the terminal's (handy over SSH with X forwarding), and `trail`
  keeps yanks inside Trail.

### Changed

- A yank that could not reach the system clipboard is no longer reported as an error.

## [1.17.0] - 2026-12-22

### Changed

- **Deleting runs in the background, with progress.** A large `dd` used to freeze Trail
  until the last file was gone, with no sign it was working. Trail now stays usable, and the
  status bar shows `deleting ▕████░░░░░░▏ 1 200 / 3 000` (`recycling` for the recycle bin).
  Quitting during a delete waits for it to finish and says so.
- **The delete prompt says what to press and how much goes.** It reads
  `Recycle 'build' — 3 000 items? y / n`; the count of files and folders appears once it has
  been counted in the background, and you can answer before then. `Enter` and `Esc` still
  work as before.

## [1.16.0] - 2026-12-22

### Changed

- **`:rename` keeps a file's extension unless you type a new one.** On `notes.txt`,
  `:rename foo` now gives `foo.txt`, where it used to give `foo`. Type `foo.md` for a new
  extension, or `foo.` to drop it. `\.` is a plain dot that does not start an extension
  (`:rename v1\.2` gives `v1.2.txt`), and `\\` is one backslash. Folders are renamed
  exactly as typed. The status bar now says the name it chose.

## [1.15.2] - 2026-12-22

### Fixed

- **`Ctrl+F` and `Ctrl+B` keep working after a `!` command on Windows.** A program run with
  `!`, such as Claude Code, could leave the terminal's key reporting changed, so these keys
  stopped working in that terminal tab until it was closed, even in a newly started Trail.
  Trail now resets it when it starts and after every external command. In WezTerm on
  Windows, `Ctrl+.` can still arrive as a plain `.` after programs such as `fzf` or Claude
  Code. That comes from the older console layer WezTerm ships (`conpty.dll` and
  `OpenConsole.exe` in its install folder); renaming those two files makes WezTerm use the
  one built into Windows, which does not have the problem.
- **`Ctrl+C` in a `!` command no longer closes Trail too.** Stopping a server or a
  `ping` started with `!` ended Trail along with it. Now only the command stops. On Linux
  and macOS, Trail also no longer exits on `kill -INT`; `kill` (`SIGTERM`) still ends it.
- **Image previews no longer make the whole screen flash.** With an image showing, `.`, `R`,
  sorting, switching tabs and opening the terminal or tab panel blanked and repainted
  everything. Only the image itself is erased now; the file list, the status bar, and the
  preview's border, title, version badge and caption stay put.
- **A crash returning from a `!` command** (`index outside of buffer`), when the terminal's
  size changed while the command ran. The layout now always matches the frame it draws into.
- **`:rename` keeps the cursor on the renamed entry.** It stayed on the same row, so after a
  rename that sorted the entry elsewhere it pointed at another file.

## [1.15.1] - 2026-12-12

### Fixed

- **Several accounts on one Linux machine can each use Trail.** Every account wrote its log to
  the same `/tmp/trail.log`, so only the first to run Trail after a boot could open it. Up to
  v1.14.1 the others crashed at once (`initializing rolling file appender failed ... Permission
  denied`); v1.15.0 started but kept no log for them. That file, which names the folders you
  worked in, was also readable by every other account. The log is now your own:
  `~/.local/state/trail/trail.log` on Linux, `~/Library/Caches/trail/trail.log` on macOS,
  `%LOCALAPPDATA%\trail\cache\trail.log` on Windows. On Linux and macOS only you can read it.
  It is emptied when Trail starts once it passes 1 MB, and `trail --paths` shows where it is.
  The old `/tmp/trail.log` is left alone; it goes at the next reboot.

### Added

- **Documentation: calling Trail by another name**, such as `tt`, without editing the shell
  wrapper, which an upgrade overwrites: add `alias tt=trail` after the line that sources it.

## [1.15.0] - 2026-11-24

### Fixed

- **Trail starts on servers that limit threads per account**, such as shared hosting, where
  it crashed at once with `failed to spawn tracing-appender non-blocking worker thread`. It used
  to start one background thread per CPU core, 48 on such a server, and stopped when it could
  not have one more. It now uses at most four, plus up to 32 for file work, on every machine.
  If the log file's thread still cannot start, Trail runs without a log file.
- **The x86_64 Linux build runs on older distributions** without the warning
  ``weak version `GLIBC_2.39' not found``: it asked for the glibc of the machine it was built
  on, newer than Red Hat 9's and most shared hosting's. It now needs 2.28 or later, as the
  aarch64 build already did.

### Added

- **A summary when Trail exits**, set with `[general] exit_summary` (`off`, `warnings`, `brief`,
  `full`; `:set exit_summary` works too). It prints to the shell, after `q` or `Ctrl-c`, how
  long the session ran, where it ended, what it changed, and warnings for what it left behind:
  a terminal shell still running something, marks never used, failed commands. Off by default,
  so nothing changes until you set it.
- **Quitting during a copy or move now says why the prompt has not come back**: Trail waits for
  the copy to finish, and prints one line saying so, whatever `exit_summary` is set to, with how
  much is left (`waiting for 1.2 GB to finish`).
- **Copies and moves show a progress bar**:
  `copying ▕█████░░░░░▏ 58% · 1.6 / 2.9 GB · 214 files left`, where `copying 3/10` only counted
  the entries picked, so one large file or folder looked frozen. The percentage goes by bytes,
  and the files left count what is inside folders. A move on the same drive is a rename and keeps
  the plain count.

### Changed

- **Files of 4 MB or more are copied in pieces**, so their progress shows. They keep their
  contents, modification time and read-only flag, but on Windows lose the hidden and system
  attributes and the mark that a file was downloaded, and on macOS their extended attributes.
  A copy of one that fails partway no longer leaves a half-written file behind.

## [1.14.1] - 2026-11-13

### Changed

- **The tab panel underlines the tab you are in**, instead of putting it in italics, which was
  hard to tell apart from the other entries.

## [1.14.0] - 2026-11-03

### Added

- **`t` opens a panel listing your open tabs.** Each is labelled with the directory it is in, so
  you can see what is open and go straight to one with `j`, `k` and `Enter` instead of pressing
  `Tab` until it comes round. `t` or `Esc` closes it without switching. The panel takes no room
  until it is opened. A config that already uses `t` keeps its binding, and
  `toggle_tab_panel` gives the panel another key.

## [1.13.0] - 2026-11-03

### Added

- **A result block after a `!` or `:git` command.** Under its output, the command, `ok` or
  `failed: exit N`, the time it took and the folder it ran in, closed by a rule so several
  runs stay readable. It replaces `[trail] press Enter to return…`.
- **`r` runs the command again** from that block, in the same folder, without going back to
  Trail. `Enter` or `Esc` goes back. Anything typed while the command ran is thrown away, so
  an `r` pressed early cannot repeat it by accident, and holding `r` runs it once.
- **The status bar reports the last run** back in Trail, `!cargo test failed: exit 101
  (12.4s)`, whatever `[general] shell_pause` says. Under `never`, a failed command used to
  come back with no sign that anything had gone wrong.

## [1.12.2] - 2026-11-02

### Fixed

- **Image previews no longer leave stray pixels behind in WezTerm and other terminals that
  draw real images.** Opening the terminal panel with an image showing left bits of the
  larger image on screen, and closing it left bits of the shell around the image, until a
  reload with `R`. The same could happen moving from a text file, or a differently shaped
  image, onto an image. Half-block previews, as in Windows Terminal, were never affected.
- **The Linux x86_64 release runs on older CPUs again.** On a CPU older than Intel Haswell
  (2013) it crashed with `Illegal instruction` on every launch, though `trail --version`
  worked. The bundled Lua had been compiled for newer CPUs by the build machine's default.

## [1.12.1] - 2026-11-01

### Fixed

- **`install.sh` works without `VERSION=`.** The documented one-liner failed on every Linux
  and macOS machine with a curl error such as `URL rejected: Bad path`, because a status
  message ended up inside the download URL. A successful install also reported failure
  (`tmpdir: unbound variable`) and left its temporary directory behind, and its fish advice
  pointed into that directory.

## [1.12.0] - 2026-10-26

### Added

- **The terminal tab says Trail is in it.** While Trail runs, the window or tab title reads
  `trail <directory>`, following you as you move, so the tab with Trail is easy to find.
  `[general] terminal_title` picks `"dir"` (the default), `"path"` for the full path, or
  `"off"`; `:set terminal_title off` blanks the title rather than leaving it frozen.
  The shell's title comes back when Trail exits; on Windows the PowerShell
  wrapper does that, so re-copy `shell/trail.ps1` (or merge its title lines into yours).

## [1.11.4] - 2026-10-26

### Changed

- `Space` marks or unmarks the selection and leaves the cursor on it, instead of moving
  down. To mark a run of entries, use visual mode (`v`).

## [1.11.3] - 2026-10-26

### Changed

- **A preview that stops early says so.** When `[preview] max_lines` or
  `[general] text_sync_threshold_kb` cuts a preview short, the bottom-left of the preview
  border reads `preview limit: first 2000 lines · max_lines` (or `first 256 KB ·
  text_sync_threshold_kb`), naming the key to raise. The footer's `+` stays.
- **An empty file reads `(empty file)`** instead of a blank pane that looked like a failed
  preview.

### Fixed

- **Leaving search keeps the cursor on what you found.** Pressing `Esc` after `/` used to
  drop the cursor on whatever entry sat at the same row of the full listing, so `dd`, `o`,
  `:` and the rest acted on the wrong file. It now stays on the match. Opening a file from
  search leaves it selected when the editor closes, and entering a directory from search
  then pressing `h` comes back to that directory rather than an unrelated one.
- **A dev build reports itself as one.** A build made after a `cargo publish` could report
  the bare release version (`1.11.2`) in `--version` and the `show_version` badge, because the
  publish's own test build replaced the version check. It now reads `1.11.2-dev.N+<commit>`.
- **Text files that are not UTF-8 are previewed.** A file saved as Windows "ANSI"
  (Windows-1252 / Latin-1) or as UTF-16 used to show an empty pane; it now shows its text,
  accents included. A stray invalid byte part-way down a file no longer ends the preview
  there without marking it truncated.
- **A single line longer than `text_sync_threshold_kb` is cut at that limit** and the
  preview marked truncated. It used to be loaded whole and reported as complete.

## [1.11.2] - 2026-10-21

### Fixed

- **`cargo install trail-fm` compiles.** Without `--locked`, v1.11.1 picked ratatui 0.30
  for its image preview beside Trail's 0.28, and the build failed. The image preview now
  uses `ratatui-image` 2, which asks for exactly the ratatui Trail uses, so the plain
  command works. `--locked` is still recommended.

## [1.11.1] - 2026-10-20

### Added

- **Install with `cargo install trail-fm`.** Trail is on crates.io under the name
  `trail-fm`, because `trail` there is an unrelated library. The command it installs is
  still `trail`. As with every source install, the shell wrappers for cd-on-exit are not
  included — take them from the release archive or `shell/` in the repository.

### Fixed

- **The selected entry is readable with the default theme.** The selected row was drawn bold,
  and WezTerm, Windows Terminal and xterm draw bold `black` as bright black — the same
  colour as the `dark_gray` highlight behind it — so the selected name disappeared. The
  selection is no longer bold, including over directory names. Themes set in hex colours
  were never affected.
- **The preview keeps up with a search.** Typing a search query showed the preview of
  whatever was first in the list when the search began, not of the match actually
  highlighted, until the selection was moved by hand. It now follows the top match as
  you type.
- The README and user guide said `Enter` in Search mode only selects the match. It opens
  it — entering a directory, or opening a file in your editor — and the docs now say so.

## [1.11.0] - 2026-10-19

### Added

- **Dev builds say so.** A binary not built from a tagged release now reports itself as one:
  `trail --version` and the `[general] show_version` badge read `1.10.1-dev.3+f7863b6`
  (three commits past v1.10.1, at commit `f7863b6`, with `.dirty` if built with uncommitted
  changes) instead of passing for `1.10.1`, and the badge is drawn in the `[theme] git_dirty`
  colour. Released binaries still read a plain `1.10.1`.
- **Marks that survive navigation.** `Space` marks the selection and moves down; go anywhere
  — another directory, another tab — and `pp` copies the marked entries there, `pm` moves
  them. `Esc` or `:unmark` clears the marks. Marked entries carry a `*`, and the status
  bar shows `3 marked` while any exist. A name already taken where you paste is skipped
  and reported, never overwritten.
- While anything is marked, `:mv`, `:cp` and `dd` act on the marked entries instead of the
  selection; `dd` asks once for the whole set (`Recycle 4 marked?`).
- **Visual mode**, `v`: extend a range with `j`/`k`/`G`/`gg` as in Vim, then `Space` or `v` to
  mark it, `h`/`l` to mark it and move on, `dd` to delete it, or `Esc` to abandon it.
  `Shift`-arrows still scroll the preview.
- **`@` repeats the last file operation**: the newest `:` or `!` command, or `dd`, `pp` or
  `pm`, whichever came last, on whatever is selected or marked now. A repeated `dd` still
  asks before deleting.
- **`:config write`** saves the session's `:set` changes into your `trail.toml`, touching
  only those keys and keeping every comment. With no config file loaded it creates one in
  Trail's config directory and loads it from then on.
- **`U` returns from a jump.** After `:jump`, however far you wander, `U` goes straight back
  to where you jumped from; `u` still steps back one directory at a time.
- **Bookmarks as destinations.** `:mv @docs` moves into the directory bookmarked as `docs`,
  and `:cp @docs\next\` into a route under it; `Tab` after `@` completes bookmark names and
  then the folders inside. An unknown name is an error. A real folder whose name starts
  with `@` is now written `.\@folder`.
- `p` is now a prefix (for `pp` and `pm`). If you had bound a longer key starting with `p`
  in `[keymap.navigation]`, check that it still does what you expect.

### Changed

- A half-typed key sequence is shown in the status bar — `g…` while `g` waits for its second
  `g`, `d…` for `dd` — so it no longer looks like a keystroke that was swallowed.
- `u` and `Ctrl-r` at either end of the history say so, instead of doing nothing visible.
- `:cp` and `:mv` run in the background. Copying a large folder no longer freezes Trail;
  the status bar shows `copying 3/10` while it works and says what happened when it is
  done.
- A `:cp` or `:mv` of several files (`:mv *.md docs\`) no longer stops at the first file
  whose name is already taken at the destination: that file is skipped, the rest are
  done, and the report counts both. Nothing is ever overwritten.

### Fixed

- A Navigation Mode binding to a symbol typed with `AltGr` (`@`, `|`, `~` on Spanish, Latin
  American and German layouts) could never be pressed: Windows reports `AltGr` as
  `Ctrl`+`Alt`, which Trail read as a `ctrl-` chord.
- `:mv` to another drive (`C:` to `D:`) failed, because a rename cannot cross drives. It
  now copies and then removes the original, and removes the original only once the copy
  has fully succeeded.
- `:cp` of a folder into itself never finished. It is now refused.

## [1.10.1] - 2026-10-18

### Fixed

- The preview could not scroll to the end of a file whose lines are wider than the pane: a
  wrapped line takes more than one row, so the last lines stayed below the bottom edge.
  Scrolling now counts those rows, and the `first–last/total` footer shows the lines
  actually on screen.

## [1.10.0] - 2026-10-12

### Added

- **A terminal panel**: real, interactive shells in a panel under the file list, so you can
  browse and use a shell at the same time. `Ctrl-.` shows and hides it, `F12` moves the
  keyboard between the file list and the shell, `Alt-Shift-PageDown`/`Alt-Shift-PageUp`
  switch shells and `Alt-PageUp`/`Alt-PageDown` scroll back. `:term new [profile]`, `:term close`,
  `:term <n>` and `:term max` do the rest. Each shell starts in the folder Trail is showing
  and is independent of it after that; `!command` is unchanged.
- `[terminal]` config: `default_profile`, `height` (35% by default), `confirm_quit` and
  `confirm_close` (`when_busy` by default — quitting asks only if a shell is running a
  command), and `[[terminal.profile]]` entries naming the shells to run. With none, Trail
  runs PowerShell on Windows and `$SHELL` elsewhere.
- `[keymap.terminal]`: `toggle`, `focus`, `next_shell`, `prev_shell`, `scroll_up`,
  `scroll_down`.

### Known issues

- Making the window narrower can leave the screen drawn as a "staircase" of broken rows
  until the next redraw (moving the selection is enough). Widening it, and resizing
  vertically, are fine.

## [1.9.2] - 2026-10-04

### Fixed

- `\` now reaches the command line and the search box on Windows keyboard
  layouts that type it with AltGr, such as Spanish (Latin America). Windows
  reports AltGr as Ctrl+Alt, and Trail threw away any character that came with
  Ctrl held. That dropped every backslash of a path pasted after `ya`, since a
  paste arrives as one keystroke per character. `@`, `|`, `~` and the other
  AltGr characters are fixed the same way.

## [1.9.1] - 2026-09-29

### Fixed

- `t` and `c` no longer swallow the key pressed after them in the file list.
  Trail mistook the `tab` and `ctrl-r` bindings for two-letter sequences
  starting with `t` and `c`, so each letter waited for a second key that could
  never complete one, and threw that key away. Both are now ordinary unbound
  keys that do nothing, and the key after them works as usual.

## [1.9.0] - 2026-09-29

### Added

- `[navigation] scroll_margin` keeps rows between the selection and the top or
  bottom of the navigation panel while you move, like vim's `scrolloff`.
  Default `3`; `0` lets the selection ride the edge. The margin gives way at
  the ends of the listing, so the first and last entries still reach the first
  and last rows. `:set scroll_margin 5` applies on the next frame.

### Fixed

- In a listing longer than the panel, the selection no longer sticks to the
  bottom row. Past the first screenful every entry was drawn on the last row,
  and moving up scrolled the list under the selection instead of moving it.
  The panel now remembers where it was scrolled to, so moving up moves the
  selection. Entering a directory centres the entry it lands on.

## [1.8.3] - 2026-09-29

### Changed

- The current directory has moved from the status bar to the **navigation
  panel's bottom border**, and is elided from the front (`…\util\trail`) rather
  than the back when it does not fit — the end of a path is the part that
  answers "where am I". It is still drawn once; it has only changed surface. If
  you had learned where to look, look lower and left.

### Fixed

- The path no longer disappears while you type a command. Command Mode takes
  the whole status bar, which is where the path used to be, so it vanished
  exactly when a relative `:mv` or `:cp` destination was being typed against it.
  A border is not the status bar, so nothing covers it now.
- The status bar's right section no longer cuts `  branch*  12 items ` on an
  80-column terminal. Its share of the row grew from 20% to 45%, using the room
  the path gave up.

## [1.8.2] - 2026-09-29

### Added

- `[general] show_version` puts Trail's version on the preview pane's top
  border. Off by default. `trail --version` cannot be asked of a session that is
  already running, and on Windows an upgrade cannot overwrite a running
  `trail.exe` — it renames the old one aside — so open windows can be on
  different builds and look identical. The badge stands down when a long file
  name needs the whole border.

## [1.8.1] - 2026-09-29

### Fixed

- The navigation panel now shows which sort order is in use, on the right-hand
  end of its top border (`size↓`, `time↑ mixed`). v1.8.0 shipped six ways to
  re-order a listing and no way to see which one was active — the notice that
  confirmed the change aged out on the next keystroke, so the only way to find
  out was to press a sort key and watch. The badge is per tab, like the sort
  itself, and gives up its room to the directory name on a panel too narrow for
  both.

[Unreleased]: https://github.com/WeedonSctt/trail/compare/v1.19.6...HEAD
[1.19.6]: https://github.com/WeedonSctt/trail/compare/v1.19.5...v1.19.6
[1.19.5]: https://github.com/WeedonSctt/trail/compare/v1.19.4...v1.19.5
[1.19.4]: https://github.com/WeedonSctt/trail/compare/v1.19.3...v1.19.4
[1.19.3]: https://github.com/WeedonSctt/trail/compare/v1.19.2...v1.19.3
[1.19.2]: https://github.com/WeedonSctt/trail/compare/v1.19.1...v1.19.2
[1.19.1]: https://github.com/WeedonSctt/trail/compare/v1.19.0...v1.19.1
[1.19.0]: https://github.com/WeedonSctt/trail/compare/v1.18.1...v1.19.0
[1.18.1]: https://github.com/WeedonSctt/trail/compare/v1.17.0...v1.18.1
[1.17.0]: https://github.com/WeedonSctt/trail/compare/v1.16.0...v1.17.0
[1.16.0]: https://github.com/WeedonSctt/trail/compare/v1.15.2...v1.16.0
[1.15.2]: https://github.com/WeedonSctt/trail/compare/v1.15.1...v1.15.2
[1.15.1]: https://github.com/WeedonSctt/trail/compare/v1.15.0...v1.15.1
[1.15.0]: https://github.com/WeedonSctt/trail/compare/v1.14.1...v1.15.0
[1.14.1]: https://github.com/WeedonSctt/trail/compare/v1.14.0...v1.14.1
[1.14.0]: https://github.com/WeedonSctt/trail/compare/v1.13.0...v1.14.0
[1.13.0]: https://github.com/WeedonSctt/trail/compare/v1.12.2...v1.13.0
[1.12.2]: https://github.com/WeedonSctt/trail/compare/v1.12.1...v1.12.2
[1.12.1]: https://github.com/WeedonSctt/trail/compare/v1.12.0...v1.12.1
[1.12.0]: https://github.com/WeedonSctt/trail/compare/v1.11.4...v1.12.0
[1.11.4]: https://github.com/WeedonSctt/trail/compare/v1.11.3...v1.11.4
[1.11.3]: https://github.com/WeedonSctt/trail/compare/v1.11.2...v1.11.3
[1.11.2]: https://github.com/WeedonSctt/trail/compare/v1.11.1...v1.11.2
[1.11.1]: https://github.com/WeedonSctt/trail/compare/v1.11.0...v1.11.1
[1.11.0]: https://github.com/WeedonSctt/trail/compare/v1.10.1...v1.11.0
[1.10.1]: https://github.com/WeedonSctt/trail/compare/v1.10.0...v1.10.1
[1.10.0]: https://github.com/WeedonSctt/trail/compare/v1.9.2...v1.10.0
[1.9.2]: https://github.com/WeedonSctt/trail/compare/v1.9.1...v1.9.2
[1.9.1]: https://github.com/WeedonSctt/trail/compare/v1.9.0...v1.9.1
[1.9.0]: https://github.com/WeedonSctt/trail/compare/v1.8.3...v1.9.0
[1.8.3]: https://github.com/WeedonSctt/trail/compare/v1.8.2...v1.8.3
[1.8.2]: https://github.com/WeedonSctt/trail/compare/v1.8.1...v1.8.2
[1.8.1]: https://github.com/WeedonSctt/trail/compare/v1.8.0...v1.8.1
