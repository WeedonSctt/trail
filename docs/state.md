# Trail — State of the Repository

A snapshot, not a living spec. It says where things stand on the date below and what is
waiting on whom. When it disagrees with the code or another document, the other one is
probably newer; check the date first.

**As of 2026-12-14.**

---

## 1. Snapshot

| | |
|---|---|
| Current release | **v1.15.1**, released 2026-12-12 from `main` |
| Published on | GitHub Releases (five platforms) and crates.io as `trail-fm` 1.15.1 |
| `main` | current, pushed, nothing uncommitted |
| Unreleased changes | none: `CHANGELOG.md`'s `[Unreleased]` section is empty |
| `TODO(phase-N)` markers | none left |

## 2. What recent releases shipped

The full list is in [`CHANGELOG.md`](../CHANGELOG.md). The last few releases in brief:

- **v1.15.1:** each account on a shared Linux machine gets its own log, not one shared
  `/tmp/trail.log`.
- **v1.15.0:** a session summary when Trail exits (`[general] exit_summary`), a progress
  bar for copies and moves, a fix for the crash on hosts that limit threads per account,
  and Linux builds that run on systems as old as glibc 2.28 (Red Hat 9 and older).
- **v1.14.x:** a tab list panel (`t`).
- **v1.13.0:** a result block after a `!` command, with `r` to run it again.

Of the 29 improvements tracked in [`upcoming_features.md`](upcoming_features.md) §1, 27
are done. The two that aren't are below.

## 3. Work in progress

Both are built and pushed to GitHub, but neither is on `main`, so neither is in a
release. Each has its own folder beside the repository.

### 3.1 Plugin API — `feat/plugin-api`

- **Folder:** `../trail-plugin-api`
- **What it does:** plugins can read the session, act on it, bind keys, run background
  jobs and add previewers. The design is in that branch's copy of
  `docs/plugin_api_plan.md`.
- **How far along:** built and documented in 4 commits, all dated 2026-09-29.
- **How far behind:** `main` has moved on **112 commits** since the branch was made
  (`upcoming_features.md` still says 87, as counted on 2026-11-03). Expected conflicts
  include `CHANGELOG.md`, `CLAUDE.md`, `docs/trail_architecture.md`, `src/main.rs` and
  `src/ui/status_bar.rs`.
- **Before it can be released:** bring it up to date with `main`, pass all five checks,
  then a release. The open design questions were settled on 2026-11-03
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
2. **Go-ahead to update the plugin API branch** (§3.1). It is a big catch-up, and doing it
   before the previewers land means doing some of it twice.
3. **The Homebrew tap, Scoop bucket and AUR package.** `README.md` tells people to install
   from them, but none of the three exists (checked 2026-10-21). Creating them is your call.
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

## 5. Known problems

### 5.1 Documents that disagree with each other

**The plugin API plan on `main` is the old version.** On `main`,
[`plugin_api_plan.md`](plugin_api_plan.md) says "Nothing here is built" and has a §6
titled "Two things that need a decision", which it leaves open. But
[`upcoming_features.md`](upcoming_features.md) §2.14 on `main` says both questions were
"Decided 2026-11-03": plugins may change files, and hooks stay on the UI thread with a
time limit (`[plugins] budget_ms`). The branch's copy of the plan agrees with
`upcoming_features.md`. `upcoming_features.md` notes that the branch's copy "replaces the
one on `main`". So the newer copy exists, but anyone reading `main` sees two answers.
This resolves itself when the branch lands.

**The date of the plugin decisions doesn't match what was built.** `upcoming_features.md`
says the decisions were made on 2026-11-03, but the branch commit that settles them
(`496a06c`, "settle the plugin API design") and the code are dated 2026-09-29. The
explanation given is that the maintainer approved the branch's choices afterwards, but the
document reads as if the decisions came first.

**The external previewers are labelled "planned".** Row 21 of the table in
`upcoming_features.md` §1 says **planned**. The same document's §2.19 says the decisions
are "settled, not open" and that the work happens on `feat/external-previewers`, and that
branch has finished all five steps. "Built, waiting on the maintainer's test" would be
accurate.

**The plugin API's "behind by" count is out of date.** `upcoming_features.md` §2.14 says 87
commits behind, as of 2026-11-03; it is now 112.

**[`plugin_guide.md`](plugin_guide.md) describes only the old API.** That is right for
`main`, but the guide hasn't changed since 2026-08-02, so the branch has to bring its new
version when it lands. Something to watch during the merge, not a bug today.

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
2. Update the plugin API branch on top of that, check it, and release it as the next
   minor version. Its plan document replaces the one on `main`, which clears most of §5.1.
3. Fix whatever disagreements §5.1 still lists afterwards.
4. Delete the old branches in §4.4, once approved.
5. Split the oversized files in §5.2.
6. Decide whether to create the package repositories, or stop listing them in `README.md`.
