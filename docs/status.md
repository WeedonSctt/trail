# Trail — State of the Repository

A snapshot, not a living spec. It says where things stand on the date below and what is
waiting on whom. When it disagrees with the code or another document, the other one is
probably newer; check the date first.

**As of 2026-12-31.**

---

## 1. Snapshot

| | |
|---|---|
| Current release | **v1.19.5**, released 2026-12-23 from `main` |
| Published on | GitHub Releases (five platforms) and crates.io as `trail-fm` 1.19.5 |
| `main` | current, pushed, nothing uncommitted |
| Unreleased changes | `gi` names the commit git names; `o` opens in the background. Both on branch `fix/open-and-gi`, released after the maintainer tests `o` |
| `TODO(phase-N)` markers | none left |

## 2. What recent releases shipped

The full list is in [`CHANGELOG.md`](../CHANGELOG.md). The last few releases in brief:

- **v1.19.5:** images land in the preview again in WezTerm on Windows.
- **v1.19.4:** programs take `Enter` again in a Windows terminal tab where Trail has run.
- **v1.19.3:** the search box has a cursor.
- **v1.19.2:** `Tab` completes paths whatever their case on Windows.
- **v1.19.1:** `gi` on a folder that is a repository, seen from outside one.
- **v1.19.0:** find below (`/@name`), `:cd <path>`, the git view (`gi`), the anchor for `yr`
  (`ga`, `:anchor`), messages that last and `:messages`, and fixes for wrapped-line
  scrolling, combining accents and sixel stalls. The status bar showing one thing at a time
  is a known issue, waiting on a redesign.
- **v1.18.1:** yanks work without a system clipboard (OSC 52 and Trail's own copy), `Ctrl-v`
  pastes the last yank, `[general] clipboard`. v1.18.0 was tagged but never released.
- **v1.17.0:** deleting runs in the background with progress in the status bar, and the
  prompt counts the items that go.
- **v1.16.0:** `:rename` keeps a file's extension unless a new one is typed; `foo.` drops it,
  `\.` is a plain dot.
- **v1.15.2:** fixes: no screen flash around image previews, `Ctrl+C` in a `!` command no
  longer closes Trail, no crash returning from `!`, `:rename` keeps the cursor, and
  `Ctrl+F`/`Ctrl+B` survive `!` on Windows.
- **v1.15.1:** each account on a shared Linux machine gets its own log, not one shared
  `/tmp/trail.log`.
- **v1.15.0:** a session summary when Trail exits (`[general] exit_summary`), a progress
  bar for copies and moves, a fix for the crash on hosts that limit threads per account,
  and Linux builds that need only glibc 2.28 (Red Hat 8, Debian 10, Ubuntu 18.10 and later).
- **v1.14.x:** a tab list panel (`t`).
- **v1.13.0:** a result block after a `!` command, with `r` to run it again.

Of the 29 improvements tracked in [`upcoming_features.md`](upcoming_features.md) §1, 27
are done. The two that aren't are below.

## 3. Work in progress

Both are built and pushed to GitHub, but neither is on `main`, so neither is in a
release. Each has its own folder beside the repository.

### 3.1 Plugin API — `feat/plugins`

- **Folder:** `../trail-plugin-api`
- **What it does:** plugins can read the session, act on it, bind keys, run background
  jobs and add previewers. The design is in that branch's copy of
  `docs/plugin_api_plan.md`.
- **How far along:** built and documented on 2026-09-29 on `feat/plugin-api`, which had
  fallen 114 commits behind. On 2026-12-14 its 4 commits were replayed onto `main`
  (v1.15.1) as the new branch `feat/plugins`, and the old branch was deleted. Its last
  commit was `53b9324`, if it is ever needed.
- **How far behind:** up to date with `main` at `ba2bbbd` (2026-12-31). Since then branches
  are no longer brought up to date after every push (D-906), so it falls behind until it
  is about to land.
- **Before it can be released:** the maintainer tests it by hand, then it goes onto
  `main` and into a minor release. The design questions were settled on 2026-11-03
  (`upcoming_features.md` §2.14).

### 3.2 External previewers — `feat/external-previewers`

- **Folder:** `../trail-previewers`
- **What it does:** runs outside tools such as `pdftotext`, `glow` or `chafa` per file
  type and shows their output in the preview. `P` switches between the outside tool and
  the built-in preview (`upcoming_features.md` §2.19).
- **How far along:** all five planned steps are built, plus performance budgets, in 7
  commits dated 2026-10-05.
- **How far behind:** `main` has moved on **107 commits**. The terminal panel shipped
  first, so this branch has to be updated to sit on top of it
  ([`terminal_panel.md`](terminal_panel.md) §12).
- **Before it can be released:** the agreed sequence is: maintainer tests it →
  performance budgets pass → `main` → release. **It is waiting on the maintainer's test.**

## 4. Waiting on the maintainer

1. **Test the external previewers** (§3.2). Nothing else blocks them.
2. **Test the plugin API** (§3.1).
3. **The Homebrew tap, Scoop bucket and AUR package.** None of the three exists (checked
   2026-10-21), so `README.md` and `installation.md` now mark them "not available yet".
   Creating them is your call.
4. **Old branches.** Nothing is lost by deleting any of these, but deleting a branch on
   GitHub can't be undone, so it needs your OK:

   | Branch | Where | Unique work left |
   |---|---|---|
   | `feat/terminal-panel` | GitHub | none, everything is on `main` |
   | `fix/wezterm-detection-test` | GitHub | none |
   | `release/v1.7.2` | GitHub | none |
   | `release/v1.8.0` | GitHub | none |
   | `feat/preview-scroll` | GitHub | one commit, "the path was drawn twice". The same fix shipped on `main` in a different form (`upcoming_features.md` §1, row 8) |
   | `backup/pre-release-tags` | this machine only | the same "path drawn twice" commit; the other 14 are already on `main` |
5. **Develop the idea of `gi` as a git integration** (`upcoming_features.md` item 58). You asked to be reminded: git is the source of truth for `gi` (`decisions.md` D-101), and the product spec does not say so yet.
6. **Review the agent's decisions** marked *not reviewed* in `decisions.md`.
7. **Discuss separating Trail's navigation from its other features** (`upcoming_features.md` item 59). Your note: not every feature is about navigation; some may have to leave Trail's core and become plugins, to keep navigation the primary principle.
8. **Test `o` without the flash** (issue 55): built, waiting on your test before release, together with `gi` naming the commit git names (issue 57).

## 5. Known problems

### 5.1 Documentation health

A pass over every document on 2026-12-14 found these disagreements and fixed them:

- **The plugin API plan on `main` is the first draft.** It still lists two questions as
  open that `upcoming_features.md` §2.14 records as answered, and the branch's copy
  replaces it. It now opens with a note saying so. The plan is fully fixed when the branch
  lands.
- **The plugin decision dates.** The roadmap now says the API was built on 2026-09-29 and
  its design choices approved on 2026-11-03, rather than reading as if the decisions came
  first.
- **The external previewers were labelled "planned".** They are now "built, awaiting the
  maintainer's test", and §2.19 says what remains. Its shipping note still named v1.10.0,
  the number the terminal panel took.
- **Out-of-date counts.** How far the plugin branch is behind is now 112, dated.
- **The coding standard contradicted `CLAUDE.md`.** It asked for `[Phase N]` commit
  messages, a reviewer's approval and `TODO(phase-N)` markers, allowed `unsafe` at the Lua
  boundary, mentioned a `rustfmt.toml` that doesn't exist, and used wrong file names. It now
  matches `CLAUDE.md`.
- **The architecture doc** still offered alternatives (`gix` or `git2`, Lua or WASM, Rust
  or Go) and four "open questions", all long settled. It now names the choices, describes
  the generation guard and the real `WorkerMsg` enum, and has a row for every module.
- **The README and installation guide** offered Homebrew, AUR and Scoop as if they work;
  they now say these are not available yet. The README also said CI runs four checks (it
  runs five), and its tables lacked `--paths` and `:sort`. The installation guide said
  every method installs the shell wrappers; `cargo install` does not.
- **The user guide** didn't mention `:plugin`.
- **The release process** didn't mention publishing to crates.io, or that releases are
  cut from `main`.
- **`CLAUDE.md`**: its repository map was missing four source files and seven test suites.
- **The build-out documents** (implementation plan and guide, part of the setup guide)
  read as current, and the setup guide's starter `Cargo.toml` asks for `ratatui-image` 1,
  the version that once broke `cargo install`. All three now say at the top that they are
  history.

Still to watch: [`plugin_guide.md`](plugin_guide.md) describes only the API on `main`,
which is right today. The plugin branch has to bring its new version when it lands.

### 5.2 Files past the size limit

The coding standard sets a soft limit of about 500 lines per file. Three files are near
three times that, and four more are past it:

| File | Lines |
|---|---|
| `src/app/state.rs` | 1674 |
| `src/input/command_parser.rs` | 1663 |
| `src/actions/mod.rs` | 1437 |
| `src/config/schema.rs` | 997 |
| `src/main.rs` | 897 |
| `src/actions/fs_ops.rs` | 846 |
| `src/input/keymap.rs` | 795 |

Splitting them is worth doing **after** both branches land. Doing it before would make
both catch-ups much harder, because both branches change `main.rs`.

## 6. Limits of this machine

The machine has 8 GB of RAM until a second stick arrives (noted 2026-11-02). A local
`.cargo/config.toml`, which git ignores, keeps builds small. Until the upgrade, build one
thing at a time, never build `--release` here, and run long builds in the background.
When the RAM is in, delete that file and the entry in `CLAUDE.md` §9.

## 7. Suggested next steps

1. Maintainer tests the external previewers; update the branch on top of `main`; release
   as v1.16.0.
2. Maintainer tests the plugin API (`feat/plugins`), then
   release it as the next minor version. Its plan document and plugin guide replace the
   ones on `main` (§5.1).
3. Delete the old branches in §4.4, once approved.
4. Split the oversized files in §5.2.
5. Decide whether to create the package repositories. Until then, `README.md` and
   `installation.md` mark them "not available yet".
