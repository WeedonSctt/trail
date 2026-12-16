//! Telling plugins what happened.
//!
//! Two kinds of thing, both delivered from [`crate::plugin::host::settle`], so
//! a hook never runs in the middle of another piece of Trail's work:
//!
//! - **State that can be compared**: the directory, the selection, the marks,
//!   the tabs and the terminal panel. [`changes`] compares them with what plugins were last told, which
//!   covers every way they can change.
//! - **Things that happen once**: a copy or a command ended. They are noted as
//!   they happen, and [`deliver`] passes each on once.
//!
//! See `docs/plugin_api_plan.md` §3.7.

use std::path::PathBuf;

use mlua::IntoLuaMulti;

use crate::actions::transfer::TransferReport;
use crate::app::state::AppState;
use crate::plugin::api::Event;
use crate::plugin::read;
use crate::plugin::request::{JobResult, Origin};
use crate::plugin::results::{self, FinishedRun};

/// What plugins were last told, and what they have yet to be.
#[derive(Debug, Default)]
pub(crate) struct Announced {
    /// The directory they were told was entered. `None` until the first
    /// settle, which is what makes the start directory count as entered.
    dir: Option<PathBuf>,
    /// The entry they were told was selected.
    entry: Option<PathBuf>,
    /// The marks they were told about.
    marks: Vec<PathBuf>,
    /// The active tab and how many there were. `None` until the first settle:
    /// the tab Trail starts with is not a change.
    tabs: Option<(usize, usize)>,
    /// The terminal panel: whether it is shown, whether it has the keyboard,
    /// and the ids of its shells.
    terminal: Option<(bool, bool, Vec<u64>)>,
    /// Things that have happened, oldest first.
    happened: Vec<Happened>,
}

/// Something that happens once.
#[derive(Debug)]
enum Happened {
    Transfer(TransferReport),
    Run(FinishedRun),
    JobNeverRan { id: u64, reason: String },
}

impl Announced {
    /// Notes that job `id` could not be started, so that its `on_exit` is
    /// called as it would be for one that failed.
    pub(crate) fn job_never_ran(&mut self, id: u64, reason: String) {
        self.happened.push(Happened::JobNeverRan { id, reason });
    }
}

/// Who the host is acting for while it applies a request: the plugin that made
/// it, or the user when it is applying none.
pub(crate) fn acting(state: &AppState) -> Origin {
    match &state.plugins.acting {
        Some(plugin) => Origin::Plugin {
            name: plugin.clone(),
            callback: None,
        },
        None => Origin::User,
    }
}

fn listens(state: &AppState, event: Event) -> bool {
    state
        .plugin_engine
        .as_ref()
        .is_some_and(|engine| engine.listens(event))
}

/// Notes a finished copy or move, if a plugin wants to know.
pub(crate) fn note_transfer(state: &mut AppState, report: &TransferReport) {
    if report.origin.callback().is_some() || listens(state, Event::Transfer) {
        let happened = Happened::Transfer(report.clone());
        state.plugins.announced.happened.push(happened);
    }
}

/// Notes a finished terminal command, if a plugin wants to know. One with no
/// label is not a command of the user's, so only its own plugin hears of it.
pub(crate) fn note_run(state: &mut AppState, run: FinishedRun) {
    let labelled = run.report.label.is_some();
    if run.origin.callback().is_some() || (labelled && listens(state, Event::Run)) {
        let happened = Happened::Run(run.clone());
        state.plugins.announced.happened.push(happened);
    }
    if labelled {
        state.plugins.last_run = Some(run);
    }
}

/// Delivers everything noted since the last call: each to the callback of
/// whoever asked for it, then to every hook.
pub(crate) fn deliver(state: &mut AppState) {
    let happened = std::mem::take(&mut state.plugins.announced.happened);
    let Some(engine) = &state.plugin_engine else {
        return;
    };
    for event in &happened {
        match event {
            Happened::JobNeverRan { id, reason } => {
                let result = JobResult {
                    stderr: reason.clone(),
                    ..JobResult::default()
                };
                engine.fire_job(state, *id, &result);
            }
            Happened::Transfer(report) => {
                if let Some(id) = report.origin.callback() {
                    engine.fire_callback(state, id, "on_done", |lua| {
                        results::transfer(lua, report)?.into_lua_multi(lua)
                    });
                }
                engine.fire_event(state, Event::Transfer, |lua| {
                    results::transfer(lua, report)?.into_lua_multi(lua)
                });
            }
            Happened::Run(run) => {
                if let Some(id) = run.origin.callback() {
                    engine.fire_callback(state, id, "on_exit", |lua| {
                        results::run(lua, run)?.into_lua_multi(lua)
                    });
                }
                if run.report.label.is_some() {
                    engine.fire_event(state, Event::Run, |lua| {
                        results::run(lua, run)?.into_lua_multi(lua)
                    });
                }
            }
        }
    }
}

/// Fires the hooks for whatever changed since plugins were last told.
///
/// Comparing here, rather than firing from each thing that can change them,
/// covers every way of moving — `l`, `h`, `u`, `:jump`, a tab switch, a search,
/// a plugin's own `navigate` — and stays quiet when a file merely changed on
/// disk.
pub(crate) fn changes(state: &mut AppState) {
    if state.plugin_engine.is_none() {
        return;
    }
    if state.plugins.announced.dir.as_ref() != Some(&state.cwd) {
        state.plugins.announced.dir = Some(state.cwd.clone());
        if let Some(engine) = &state.plugin_engine {
            engine.fire_on_enter_dir(state, &state.cwd);
        }
    }
    let entry = state.selected_entry().cloned();
    let path = entry.as_ref().map(|e| e.path.clone());
    if state.plugins.announced.entry != path {
        state.plugins.announced.entry = path;
        if let (Some(engine), Some(entry)) = (&state.plugin_engine, &entry) {
            engine.fire_on_select(state, entry);
        }
    }
    marks(state);
    let tabs = (state.tab_manager.active, state.tab_manager.len());
    let before = state.plugins.announced.tabs.replace(tabs);
    if before.is_some_and(|before| before != tabs) {
        if let Some(engine) = &state.plugin_engine {
            engine.fire_event(state, Event::TabChange, |lua| {
                read::tabs(lua, state)?.into_lua_multi(lua)
            });
        }
    }
    terminal(state);
}

/// Fires `on_terminal` if the panel opened, closed or changed focus, or a
/// shell started or ended.
fn terminal(state: &mut AppState) {
    if !listens(state, Event::Terminal) {
        return;
    }
    let panel = &state.terminal;
    let now = (
        panel.is_visible(),
        panel.shell_focused(),
        panel.sessions().iter().map(|s| s.id()).collect(),
    );
    if state.plugins.announced.terminal.as_ref() == Some(&now) {
        return;
    }
    let first = state.plugins.announced.terminal.replace(now).is_none();
    if let (false, Some(engine)) = (first, &state.plugin_engine) {
        engine.fire_event(state, Event::Terminal, |lua| {
            crate::plugin::panel::terminal(lua, state)?.into_lua_multi(lua)
        });
    }
}

/// Fires `on_marks_change` if entries were marked or unmarked.
fn marks(state: &mut AppState) {
    if !listens(state, Event::MarksChange) || state.marks.paths().eq(&state.plugins.announced.marks)
    {
        return;
    }
    let now: Vec<PathBuf> = state.marks.paths().cloned().collect();
    let before = std::mem::replace(&mut state.plugins.announced.marks, now);
    // Both lists are in path order, as the mark set is.
    let without = |these: &[PathBuf], those: &[PathBuf]| -> Vec<PathBuf> {
        these
            .iter()
            .filter(|p| those.binary_search(p).is_err())
            .cloned()
            .collect()
    };
    let now = &state.plugins.announced.marks;
    let (added, removed) = (without(now, &before), without(&before, now));
    if let Some(engine) = &state.plugin_engine {
        engine.fire_on_marks_change(state, &added, &removed);
    }
}
