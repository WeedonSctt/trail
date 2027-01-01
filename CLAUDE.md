# CLAUDE.md

Guidance for AI agents working in this repository. Read this before touching code.

This file is **tracked in git on purpose** — it is not in `.gitignore` and must not be
added to it. It is shared project context, the same as `docs/`.

---

## 1. What Trail is

Trail is a terminal-first file manager written in Rust: a three-panel TUI (navigation
list, type-aware preview, status bar) plus a command line for filesystem work. It
replaces `cd`/`ls` in a hot path, so **startup latency and input responsiveness are
product requirements, not nice-to-haves**.

The authoritative documents, in order of precedence for code-quality questions:

| Document | Decides |
|---|---|
| `docs/coding_standard.md` | *How* code is written — wins over every other doc on quality |
| `docs/trail.md` | *What* gets built (product spec) |
| `docs/trail_architecture.md` | *How it is structured* (tech stack, threading model, module tables) |
| `docs/trail_implementation_plan.md` | Phase breakdown and the Decision Log |
| `docs/configuration_guide.md` | Every user-facing config key |
| `docs/decisions.md` | *Why* each decision was made, and who made it — the register of every decision |
| `docs/upcoming_features.md` | Assessed-but-unbuilt improvements, and why the deferred ones wait |
| `docs/plugin_api_plan.md` | The shape the Lua plugin API is growing into, and the two decisions blocking it |
| `docs/terminal_panel.md` | Product spec for the built-in terminal panel, and the decisions behind it |
| `docs/release_process.md` / `docs/release_checklist.md` | Cutting a release |
| `docs/status.md` | Where the repository stands on a given date: work in progress, what waits on the maintainer. A dated snapshot, so check its date |

The user-facing documents — `README.md`, `docs/user_guide.md`, `docs/installation.md`,
`docs/plugin_guide.md` and `CHANGELOG.md` — describe what `main` ships, and must agree with
the code and with each other. `docs/trail_implementation_plan.md`,
`docs/trail_implementation_guide.md` and parts of
`docs/trail_development_environment_setup_guide.md` are records of the original build-out,
marked as such at the top; read them as history, not as a description of the code.

If code and a doc disagree, that is a bug in one of them — say so rather than silently
picking a side.

---

## 2. Commands

```sh
cargo fmt --check                                                    # formatting gate
cargo clippy --workspace --all-targets --all-features -- -D warnings # lint gate
cargo build --workspace --all-features                               # build gate
cargo test --workspace --all-features                                # test gate
cargo doc --workspace --no-deps --all-features                       # doc gate
```

These five, in this order, are exactly what `.github/workflows/ci.yml` runs. Locally,
`cargo test --all-targets` compiles everything and is the fastest single signal.

`cargo run` takes over the terminal (alternate screen) — it is not usable for automated
verification. Rendering is verified through `tests/integration/render_snapshot_tests.rs`
(`ratatui::backend::TestBackend`), never by launching the binary. Those tests assert on the
buffer's *contents* — a substring, a cursor position, a count of occurrences — not against
golden files: `insta` is a dev-dependency kept for the day a whole-frame snapshot is worth
the churn, and there are no `.snap` files. Assert the thing that would regress, not the
frame.

---

## 3. Repository map

```
src/
  main.rs          startup, terminal setup, the event loop; the only place anyhow is allowed
  lib.rs           library surface (so integration tests can reach internals)
  cli.rs           clap flags (--config, --cwd-file, --paths, ...)
  window_title.rs  the terminal tab title (`trail <dir>`), and giving the shell's back
  pathfmt.rs       how a path is spelled for a human vs. for the OS (Windows `\\?\`)
  metafmt.rs       how a size and a timestamp are spelled for a human
  version.rs       the build label from build.rs; read the version here, never CARGO_PKG_VERSION
  paths.rs         every location Trail owns; the only ProjectDirs caller
  runtime.rs       the Tokio runtime, capped at 4 workers / 32 blocking threads
  logging.rs       the log file writer thread; a refused thread means no log, not a crash
  session.rs       cd-on-exit handoff to the shell wrappers
  summary.rs       what a session did, printed to the shell at exit ([general] exit_summary)
  terminal/        the terminal panel: mod.rs (TerminalPanel), input (keys, :term),
                   session (one shell: pty + threads), keys, profile, busy
  app/             state.rs (AppState), mode.rs, history.rs, tabs.rs, sort.rs, scroll.rs,
                   git_view.rs (the `gi` status-bar view), anchor.rs (`:anchor`, the base of `yr`),
                   messages.rs (how long a message lasts, `:messages`), deep_search.rs (`/@…`),
                   marks.rs (the mark set, shared by every tab)
  ui/              mod.rs (render entry), nav_panel, preview_panel, tab_panel, terminal_panel,
                   status_bar, messages_panel, theme
  input/           keymap.rs, command_parser.rs
  preview/         provider.rs (PreviewProvider trait + PreviewContent), text, directory,
                   binary, image, graphics (terminal inline-image protocol state)
  workers/         mod.rs (WorkerMsg + merge), git, git_log, fswatch, highlight, image_decode
  actions/         mod.rs (dispatch), fs_ops, rename_name, deletion, cd, shell_exec, os_open, run_report,
                   transfer, progress, clipboard, clipboard_route
  config/          schema.rs (serde structs), terminal.rs ([terminal] section),
                   mod.rs (overrides + merge), default.toml, last_used.rs,
                   persist.rs (`:config write`)
  plugin/          mod.rs (loading), lua_api.rs (engine + budget), api.rs (the `trail`
                   table), writes.rs (what plugins ask for), read.rs, request.rs, host.rs
                   (applies requests), announce.rs (events), results.rs (their tables),
                   files.rs (marks, renames), transfers.rs, jobs.rs + capture.rs
                   (`trail.spawn`), places.rs (bookmarks, jumps, tabs), options.rs (settings),
                   panel.rs (terminal panel), previewer.rs, bookmarks.rs
tests/integration/ main.rs (declares every suite), state_, preview_, progress_, command_parser_,
                   command_repeat_, render_snapshot_, summary_, tab_panel_, terminal_panel_,
                   marks_, run_report_, jump_back_, bookmark_dest_, config_write_,
                   install_script_, plugin_api_, plugin_work_, plugin_session_,
                   test_gg_sequence
examples/plugins/  example Lua plugins; `tests/integration/plugin_api_tests.rs` loads every one
pkg/               homebrew/ aur/ scoop/ packaging manifests
shell/             trail.bash|zsh|fish|ps1 — cd-on-exit wrappers, shipped in every archive
```

Soft ceiling of ~500 lines per file. Past that it usually owns more than one
responsibility from the architecture doc's tables and should be split.

---

## 4. Invariants — treat a regression here as a release blocker

1. **The UI thread never blocks.** No git calls, image decodes, large file reads, or
   network on it. Anything variable-latency goes to the tokio worker pool and reports
   back over `mpsc`.
2. **The generation guard holds.** Every `WorkerMsg::Preview` / `WorkerMsg::ImageMeta`
   carries the `generation` it answers, and `workers::merge` checks it against
   `state.preview.generation` before applying. This is what stops a stale preview
   appearing when you navigate quickly.
3. **Workers never touch `ratatui`/`crossterm`.** All render-relevant mutation happens on
   the UI thread after a channel receive.
4. **`#![forbid(unsafe_code)]` stays.** This is why terminal capabilities are detected
   from environment variables rather than by querying the tty.
5. **No `unwrap()`/`expect()`/`panic!` outside `#[cfg(test)]` and `tests/`.** The single
   documented exception is unrecoverable startup failure in `main.rs`, after the panic
   hook is installed.
6. **The panic hook that restores cooked terminal mode is installed first** and stays
   intact — without it a panic leaves the user's terminal corrupted.
7. **Never write to stdout/stderr while the alternate screen is active.** Use the logging
   subscriber, never `println!`.
8. **Config parsing is strict.** `#[serde(deny_unknown_fields)]` everywhere; an unknown
   key is a hard error surfaced to the user, never silently dropped.
9. **Every release archive contains `shell/`.** A binary-only archive is a regression —
   the binary alone cannot cd the parent shell.

---

## 5. Workflow rules — what to do after what

### After editing any Rust source
1. `cargo fmt` — always, before anything else reads the file.
2. `cargo clippy --all-targets` — must be clean; fix rather than `#[allow]`. If a lint
   genuinely must be suppressed, scope it to one expression or function and add
   `// clippy: <lint> — <reason>`.
3. `cargo test` — the full suite, not just the file you touched.
4. Only then report the work as done, and state anything you could not verify.

Do not re-run a gate that already passed unless you changed code since.

### After adding or changing a `pub` item
1. Write the `///` doc comment in the same edit — state the contract (panics, errors,
   invariants), not the signature.
2. If it is a new module, open it with a `//!` summary that matches its row in
   `docs/trail_architecture.md`'s tables; if there is no such row, add one.
3. If the doc comment contains an example, it must be a passing doctest.

### After adding a config key
Touch all six places or the key is half-wired:
1. `src/config/schema.rs` — the field on the section struct.
2. `src/config/schema.rs` — `TrailConfig::validate` for it.
3. `src/config/schema.rs` — the `set_value` arm, so `:set` reaches it at runtime.
4. `src/config/mod.rs` — the matching `*Overrides` struct and its `apply_to`.
5. `src/config/default.toml` — the default plus a comment explaining the trade-off.
6. `docs/configuration_guide.md` — the user-facing description.

If the key feeds process-wide state rather than being read at render time (as
`[preview] image_*` does), the `set_value` caller in `src/actions/mod.rs` must rebuild
that state too, or `:set` silently does nothing until restart.

### After adding a preview provider
Implement `PreviewProvider`, then register it in the `PreviewRegistry` built in
`main.rs` — an unregistered provider compiles fine and never runs. Slow work belongs in
a worker returning `PreviewOutcome::Deferred`, not in `preview()`.

### After adding a keybinding or command
Update `src/input/keymap.rs` or `command_parser.rs`, then `docs/user_guide.md`, then the
key table in `README.md`. A binding documented in only one of the three is a bug report
waiting to happen.

### After adding a dependency
1. Justify it in the commit body: why it is needed, why nothing in the stack covers it.
2. Pin the version in `Cargo.toml` and commit the updated `Cargo.lock`.
3. If it replaces or deviates from a crate named in the architecture doc, update the
   Decision Log in `docs/trail_implementation_plan.md` — do not silently swap it.

### After resolving a `// TODO(phase-N):` marker
Delete the marker. A stub outliving its assigned phase is a bug, not a shortcut, and the
release checklist gates on no markers remaining for phases ≤ current.

### Before committing
1. Run the full Definition of Done gate (§15 of `docs/coding_standard.md`): fmt, clippy,
   build, test, docs on new `pub` items, no new `unwrap`/`unsafe`, tests for new logic.
2. Check `git status` for **untracked** files that belong to the change — a new module is
   invisible to CI until it is `git add`ed.
3. Write the commit message in the repo's format (§7).
4. Commit it. See §6 — git is yours to run, not the maintainer's.

### After making or recording a decision
Add an entry to `docs/decisions.md` in the same change: what was chosen, why, what it gives
up, and **who decided**. A choice made while building, without the maintainer — a default,
an algorithm, a behaviour in a case the spec does not cover — is a decision too: mark it
*not reviewed* and name it in the report, so the maintainer can confirm or overturn it.
`gi` naming merge commits (D-501) is what happens when such a choice is only written down
in passing.

### After changing anything a user would notice
Add the entry to `CHANGELOG.md` under `## [Unreleased]`, in the same change. Written at
release time it becomes a summary of the commits; written now it is a note to whoever
upgrades.

### Before cutting a release
Follow §8 and `docs/release_checklist.md` in order. Do not tag until all five gates pass
locally — a failing gate blocks the release workflow anyway, and a deleted tag is worse
than a delayed one.

### When something cannot be verified automatically
Say so explicitly rather than leaving it implied. Known-unverifiable paths: the
Kitty/iTerm2/Sixel image matrix (needs those terminals; only Halfblocks is testable),
real terminal rendering outside snapshot tests, OS file dialogs, and terminal cell-size
measurement on Windows.

---

## 6. Git is yours to manage

**The maintainer does not use git.** They have said so plainly: they do not know the
commands and will not run them. Nothing gets committed, merged, pushed, tagged or cleaned
up unless the agent does it. Treat every git operation this file describes as part of the
job, not as something to hand back.

Two consequences, and they are the whole of this section:

- **Never end a turn leaving work only in the working tree.** An uncommitted change is
  work that no one else can save. If it passes the gates, commit it and push it. If it
  does not, say so and either finish it or revert it — do not leave a half-edited tree
  behind.
- **Never leave a branch for someone else to merge.** There is no reviewer and no one to
  click "Merge pull request". A branch that is not merged back is work that has been
  thrown away with extra steps.

### The branch model

`main` is the trunk. It is always the newest thing, it is always what was released last,
and every commit lands on it.

- **Ordinary work commits straight to `main`** and pushes. There is no review gate to
  protect, and a feature branch nobody merges is how this repository ended up with `main`
  stranded at v1.2.0 while six releases shipped from a branch called `feat/preview-scroll`.
- **Branch only when the work might not land** — a spike, something risky, or a change the
  maintainer may want to see before it becomes real. Then, before the turn ends, either
  fast-forward `main` onto it and delete the branch, or say plainly that the branch exists
  and why it is still open.
- **`git merge --ff-only` is how a branch lands on `main`.** Because every open branch
  already contains `main` (next section), `main` is always an ancestor of it and the
  fast-forward succeeds. If it refuses, `main` has moved since the branch was last updated:
  merge `main` into the branch first, as below, then fast-forward. Do not rebase a pushed
  branch — that needs a force-push. `main` itself never gets a merge commit of its own.
- **Delete a branch once it is merged.** `git branch -d` refuses unmerged work, which is
  the safety net — if it refuses, find out why before forcing it.

### Every push to `main` updates the open branches

**After every push to `main`, merge `main` into every open branch, and push each branch.**
A branch is never left behind `main`. This rule exists because `feat/plugin-api` and
`feat/external-previewers` fell more than 100 commits behind while work kept landing on
`main`, and each catch-up got harder the longer it waited: a little conflict after every
push is cheap, a hundred commits of conflicts at once is not.

- **Which branches.** Every branch, local or on GitHub, that holds work not yet on `main`:
  today `feat/plugins` and `feat/external-previewers`. Not `backup/*` branches (a backup
  is kept as it was), and not branches whose work is already all on `main` — those are
  deletion candidates, `docs/status.md` §4 lists them, and deleting one still needs the
  maintainer's OK.
- **How.** A merge, never a rebase: `git merge main` on the branch, with a commit message
  in the repo's format, `[~] merge> bring main up to <short sha> into <branch>`. A merge
  adds to the branch without rewriting what is on GitHub, so "never force-push" still holds.
  Each of the two branches is checked out in its own worktree (`git worktree list`), so run
  the merge there, for example `git -C ../trail-plugin-api merge main`. A branch cannot be
  checked out in a second place.
- **Conflicts.** Resolve them, keeping both sides' intent: the branch's feature, rebuilt
  on what `main` now does. A conflict you cannot resolve with confidence is not guessed at:
  `git merge --abort` leaves the branch exactly as it was, and you report in plain words
  which branch is still behind, and why.
- **Checks.** If the merge brought in any change to Rust code, `Cargo.toml`, `Cargo.lock`
  or `build.rs`, run the five gates in that worktree before pushing the branch. A
  documentation-only merge needs no build. The memory rules of §9 apply: one Cargo command
  at a time, and the worktrees do not get `.cargo/config.toml`, so pass `-j 2` there. A
  branch that fails the gates after a merge is fixed on the branch in the same turn, or
  the merge is undone (`git reset --hard ORIG_HEAD`, before it is pushed) and reported. Never
  push a branch that no longer builds.
- **When.** In the same turn as the push to `main`, before the turn ends, the same as the
  push itself. "Branches up to date" is part of the clean state §6 ends on.

### Things that are never the agent's call

- **Never force-push, and never rewrite history that has been pushed.** Not to tidy a
  message, not to squash, not to drop a commit. Fix forward with another commit.
- **Never delete or move a published tag.** `docs/release_process.md` says this and means
  it: someone may have pinned it. A bad release is fixed by the next patch release.
- **Never delete a remote branch or a tag without saying so first.** Local branch deletion
  is recoverable from the reflog; a remote one is not, and it is the maintainer's
  repository. Print the SHA before deleting anything, so it can be recovered from the
  message alone.
- **Never commit a secret, a token, or anything from `~/.claude`.** Check `git status`
  rather than `git add -A` when the tree has files you did not create.

### Keeping it clean

At the end of a session the repository should look like someone tidy left it: `main`
current and pushed, every open branch containing all of `main` and pushed, no stray local
branches, no uncommitted changes, `git status` clean.
If it does not, say what is outstanding and why, in plain words — not in git terminology
the maintainer will have to look up.

---

## 7. Commit messages

The format actually used in this repository:

```
[<sigil>] <kind>> <lowercase summary, imperative, no trailing period>
```

- **Sigil** — `[+]` adds something new, `[~]` changes or fixes something existing.
- **Kind** — `feat`, `fix`, `doc`, `phase`, `release`, and `merge` for bringing `main` into
  an open branch (§6).
- **Summary** — lowercase, under ~72 characters, says what changed and, for fixes, what
  was wrong. Backticks around identifiers are fine.

```
[+] feat> yank entry content with `yc`, and fix `yr` duplicating `yn`
[~] fix> install.ps1 silently skipped SHA-256 verification
[~] release> fill v1.0.1 sha256 digests into package manifests
```

The older `[Phase N] ...` prefix belonged to the phased build-out and appears only in early
history. `docs/coding_standard.md` §14 and `docs/release_process.md` now point here.

---

## 8. Versioning and release naming

### Version numbers
Semantic versioning, `MAJOR.MINOR.PATCH`, judged from the **user's** point of view — the
keybindings, the config file, the CLI flags, and the shell wrapper contract are the
public API of a TUI, not the Rust types.

- **MAJOR** — a config key is removed or changes meaning, a default keybinding changes to
  something incompatible, or a shell wrapper needs re-sourcing to keep working.
- **MINOR** — new features, new config keys with defaults that preserve current behaviour,
  new preview providers, new commands.
- **PATCH** — bug fixes, doc changes, packaging and digest fixes, dependency bumps with no
  behaviour change.

Every version number appears in exactly these forms:

| Where | Form | Example |
|---|---|---|
| `Cargo.toml` `[package] version` | bare | `1.0.1` |
| `pkg/scoop/trail.json` `version` | bare | `1.0.1` |
| `pkg/aur/PKGBUILD` `pkgver` | bare | `1.0.1` |
| `pkg/homebrew/trail.rb` `version` | bare | `1.0.1` |
| Git tag (annotated) | `v` prefix | `v1.0.1`, message `Release v1.0.1` |
| GitHub Release title | prose | `Trail v1.0.1` |
| Release archives | `trail-vX.Y.Z-<target>.<ext>` | `trail-v1.0.1-x86_64-pc-windows-msvc.zip` |
| Archive extract dir | `trail-vX.Y.Z-<target>` | matches the archive stem |

The `v` prefix belongs to tags, archives, and human-facing titles. Manifest fields take
the bare number. Getting this wrong breaks the installers, which build download URLs from
these strings.

No codenames, no pre-release suffixes unless one is deliberately introduced — if it is,
use `X.Y.Z-rc.N` and keep it out of the package manifests.

### Release sequence

**Release from `main`, and tag `main`.** Earlier releases were cut from feature branches
and pushed to a `release/vX.Y.Z` branch; that is why `main` sat at v1.2.0 while v1.7.2
shipped. The tag is what `release.yml` fires on and what pins the commit, so the release
branch bought nothing and cost the trunk. Do not recreate it.

1. All five gates pass locally, on `main`, with everything committed and pushed.
2. Close the changelog: rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`, open a
   fresh empty `[Unreleased]` above it, and update the link definitions at the foot.
3. Bump `Cargo.toml` and the four package manifests, plus `pkg/aur/.SRCINFO`, which has to
   agree with `PKGBUILD` or the AUR package breaks. Leave SHA-256 digests as placeholders.
   Commit as `[~] release> bump version to vX.Y.Z` and push.
4. `git tag -a vX.Y.Z -m "Release vX.Y.Z"` and push the tag — `release.yml` fires on it,
   runs the gates, builds all five targets, generates `checksums.txt`, and opens a
   **draft** release.
5. Review the draft: ten assets (five archives, `checksums.txt`, and the four install /
   uninstall scripts), every archive containing the binary, `shell/`, the README and the
   uninstallers. Verify a digest against `checksums.txt` rather than trusting the job.
6. Set the title to `Trail vX.Y.Z` and write real release notes — `generate_release_notes`
   produces a commit list, which is not what an upgrading user needs. Publish.
7. `cargo publish` from the tagged commit, with a clean tree — the crate is `trail-fm`, since
   `trail` on crates.io belongs to an unrelated library. A published version can be yanked
   but never replaced, so this comes after the draft has been reviewed, not before.
   Run it as `cargo publish --target-dir target/publish`: its verification build of the
   packaged copy otherwise lands in `target/debug` under the same unit hashes as the
   working tree, and its "release" version label poisons every later dev build (see §9).
   Afterwards delete `target/publish`: it holds a whole second build, nearly 8 GB, that
   nothing reads until the next release.
8. Fill the real digests from `checksums.txt` into the four manifests and commit as
   `[~] release> fill vX.Y.Z sha256 digests into package manifests`.
9. Push the manifests to their tap / AUR / bucket repositories.

### After a release is published — mandatory, every time

A release is not finished when the GitHub Release is published. Two more steps are part
of it, and the turn does not end until both are done:

1. **Update the documentation.** Anything that names the current version or describes
   what is shipped: §9 of this file (`Released: vX.Y.Z`), the status column and
   "shipped in" notes of `docs/upcoming_features.md`, and `README.md` /
   `docs/user_guide.md` / `docs/configuration_guide.md` for anything the release added
   that they do not yet describe. Commit as `[~] doc> ...` and push.
2. **Replace the Trail binary on this machine.** The maintainer's PowerShell profile
   dot-sources the wrapper at `%LOCALAPPDATA%\trail\bin\trail.ps1`, and that wrapper runs
   the `trail.exe` beside it (found on `PATH`). Replace **only `trail.exe`** there, with
   the one from the published `trail-vX.Y.Z-x86_64-pc-windows-msvc.zip` (verify its
   digest against `checksums.txt` first). Then confirm with
   `& "$env:LOCALAPPDATA\trail\bin\trail.exe" --version`.

   - **Do not touch `trail.ps1`, and never rename its function.** The installed copy
     defines `function tt`, not the repository's `function trail` — the maintainer
     renamed it on purpose. Overwriting the file from `shell/trail.ps1` silently renames
     the command they type back to `trail`. If a release changed `shell/trail.ps1`, merge
     that change into the installed copy by hand and keep `function tt`.
   - **Do not run `install.ps1` here** — it overwrites `trail.ps1` for exactly that
     reason, and it also **fails when Trail is running**, because it force-copies over a
     locked `trail.exe`.
   - Trail is usually running. Rename the running binary aside
     (`trail.exe.inuse-<stamp>.tmp` — Windows permits renaming a running image, only not
     overwriting it) and copy the new one into place. Open sessions keep the old image
     until they exit; nothing has to be killed.

**Never delete or move a published tag** — it breaks anyone who pinned it. Fix forward
with a patch release, and annotate the bad release's notes with a pointer to the fix.

---

## 9. Current state and known traps

- **This machine is low on memory (temporary, noted 2026-11-02).** It has 8 GB until a second
  stick arrives, often with under 1 GB free. A git-ignored `.cargo/config.toml` limits Cargo
  to two compile jobs and two test threads and trims debug info, so plain `cargo` commands
  are already safe; do not override it. It does not reach the `trail-plugin-api` worktree.
  Until the upgrade:
  - Run **one Cargo command at a time, across all agents**. Check for a running `cargo` or
    `rustc` first, and never start gates or builds in parallel, including by subagents.
  - Do not build `--release` locally: `lto = true` with one codegen unit is the most
    memory-hungry thing here. `release.yml` builds the release binaries.
  - Builds are slower, and a full rebuild can pass the 10-minute tool limit, so run long ones
    in the background.
  - `cargo publish`'s own verification build (§8 step 7) compiles everything from scratch,
    and at v1.15.2 it was stopped for lack of memory before uploading anything. If that
    happens, check that `cargo package --list` holds every tracked file under `src/` plus
    `build.rs`, then publish with `--no-verify`: `release.yml` has already built and tested
    the tagged commit. Delete any partial `target/publish` afterwards.

  When the maintainer says the RAM is in, delete `.cargo/config.toml` and this entry. The
  `.gitignore` line can stay.
- Released: **v1.19.5**, from `main`, which is current and pushed. Also on crates.io as
  `trail-fm` (1.11.1 through 1.19.5, skipping 1.14.0, which never reached it, and 1.18.0,
  tagged but never released: its release build failed a test).
- The Homebrew tap (`WeedonSctt/homebrew-trail`), the Scoop bucket
  (`WeedonSctt/trail-scoop-bucket`) and the AUR package **do not exist** (checked
  2026-10-21) — release step 9 has had nowhere to push. `README.md` and
  `docs/installation.md` keep their instructions but mark all three "not available yet";
  remove those notes when they are created. The manifests in `pkg/` are current; creating
  the three is the maintainer's call.
- A new key name in `keymap.rs`'s `key_to_config_string` must also go in `NAMED_KEYS`.
  Otherwise its first letter becomes a prefix that swallows the next keystroke — how `t`
  (from `tab`) and `c` (from `ctrl-r`) were dead keys until v1.9.1. A unit test enumerates
  the translated names and will fail if one is missing.
- No `// TODO(phase-N):` markers remain (the last three were resolved on 2026-10-19), and
  the release checklist gates on that staying true. Do not add one: say what is missing in a
  plain comment, or do it.
- `ratatui-image` must resolve against the **same** `ratatui` the crate uses (0.28), or
  `StatefulImage` no longer matches the `Frame` it draws into and the preview path stops
  compiling. 1.x asked for `ratatui >= 0.23`, so only `Cargo.lock` held the two together —
  and `cargo install trail-fm` ignores the lock file, which is how v1.11.1 failed to install
  from crates.io. Trail is on 2.x, which asks for `^0.28.1`; 3.x moves to ratatui 0.29, so
  bump the two together or not at all. Verify with `cargo tree -i ratatui` after any
  dependency change: it must show a single version.
- Inline-image protocol detection is environment-variable based and floors at Halfblocks,
  so an image always renders *something*. Terminal cell size cannot be measured on
  Windows at all; it falls back to a deliberately small default so images leave a margin
  rather than overflowing (an overflowing image is dropped entirely by the terminal).
- `.gitignore` contains `test-*`, which will swallow a new top-level file or directory
  starting with `test-`. Name test fixtures accordingly, or place them in `tests/`.
- The terminal panel's threads are OS threads, not tokio tasks (every pty call blocks), and
  they report on the shared `WorkerMsg` channel. Its keys are matched in
  `terminal::handle_key` *before* Trail's keymap, and are parsed by `terminal::keys::KeyChord`
  — a separate grammar from `keymap.rs`, so they never touch `NAMED_KEYS`. Real-terminal
  behaviour (ConPTY resizing, which keys a terminal delivers) is not testable here; the
  tests run real `cmd.exe`/`sh` sessions against `TestBackend`.
- `build.rs` labels every binary: the bare version only when built from the commit tagged
  `v<Cargo.toml version>` with a clean tree (or with `TRAIL_RELEASE=v<version>`, which
  `release.yml` sets and `Cross.toml` passes into the cross container); otherwise
  `X.Y.Z-dev.N+<hash>[.dirty]`. Read it through `trail::version`, never `CARGO_PKG_VERSION`,
  or a dev build will show as the release. `release.yml` fails the build if a native binary
  does not report exactly `trail X.Y.Z`. A plain `cargo publish` / `cargo package` shares
  `target/debug` with the working tree, and its packaged copy (no `.git`, so a release)
  collides with it: from v1.11.0 to v1.11.2 every dev build afterwards reported the bare
  release number. Publish with `--target-dir target/publish`; if a dev build ever reports a
  bare version, `cargo clean -p trail-fm` clears it. `TRAIL_RELEASE` is only believed where
  git cannot see the commit, so a stray one in a shell cannot do the same.
- `ubuntu-latest` is Ubuntu 26.04, whose gcc defaults to `-march=x86-64-v3` (and whose own
  system binaries need it too). Anything `cc` compiles there, which today is the vendored
  Lua, crashes with `Illegal instruction` before Haswell (2013) unless `release.yml` holds it
  down with `CFLAGS_x86_64_unknown_linux_gnu`. `--version` exits before Lua starts, so only
  `.github/scripts/check-baseline-cpu.sh`, which launches the binary under qemu, catches
  this. Test old CPUs inside Arch, not on the runner: there even `/bin/true` crashes under
  qemu, and always run that control first, or the runner's loader looks like Trail's bug.
- Both Linux releases are built inside `cross`'s container, not natively on `ubuntu-latest`,
  because a native build asks for the runner's glibc: v1.14.1 needed 2.39 and warned on Red
  Hat 9 (2.34) and Hostinger shared hosting. `check-glibc-ceiling.sh` fails the release, and the
  `linux-glibc` CI job fails any push, if a binary needs more than 2.28. Those hosts also cap
  threads per account (one had 48 cores and about 80 threads to give), which is why
  `src/runtime.rs` caps Tokio's threads and `src/logging.rs` survives a refused thread: do not
  go back to `#[tokio::main]` or `tracing_appender::non_blocking`.
- Both macOS release binaries are built on GitHub's Intel runner (`macos-15-intel`), the arm64
  one cross-compiled with the Xcode SDK. The Apple Silicon runner (`macos-latest`) ran short of
  capacity in December 2026 and GitHub cancelled release builds unstarted ("not acquired by
  Runner of type hosted"); re-running the job sometimes helped, sometimes not. If GitHub retires
  the Intel image, `mac-build-check.yml` (run by hand) tests a replacement without releasing.
- All integration tests are one program, `tests/integration/main.rs`, because a program per
  file linked all of Trail thirteen times. A new suite needs a `mod` line there or it never
  runs (`autotests = false`). They share a process, so a test that changes process-wide state
  must hold that state's lock, as the image tests do with `graphics_lock`. Run one suite with
  `cargo test --test integration state_tests::`.
- Cargo never deletes old builds, and a new Rust version or a changed `[profile]` starts a
  fresh set beside them; `target/` had reached 50 GB. After either change run `cargo clean`,
  in the `trail-plugin-api` worktree too, if it has built anything. Keep `target/preview-test`,
  which holds hand-written files: delete the other folders by name rather than cleaning it.
- Line endings: the working tree is CRLF on Windows, the repo is LF. `git diff` warnings
  about this are expected and not something to fix.
