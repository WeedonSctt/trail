//! Applying what plugins asked for.
//!
//! The engine queues [`PluginRequest`]s while a hook runs, because the hook
//! runs with `AppState` borrowed. This module is the other half: once the
//! borrow has ended, [`settle`] drains the queue and applies each request —
//! through [`crate::actions::apply`] wherever an `Action` already does the job,
//! so a plugin gets exactly the behaviour a keystroke gets.
//!
//! Applying a request can fire more hooks (a navigation fires `on_enter_dir`,
//! a new selection fires `on_select`), which queue more requests. `settle`
//! drains in rounds and stops after [`MAX_ROUNDS`], so two plugins that answer
//! each other's events cannot freeze the UI thread. See
//! `docs/plugin_api_plan.md` §3.2.
//!
//! A request that would change what the user's next key does is not applied
//! while they are in the middle of something: it waits in [`HostState`] until
//! Trail is back in Navigation Mode with no question on screen (§3.5).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use tokio::sync::mpsc;

use crate::actions::{self, shell_exec, Action};
use crate::app::mode::Mode;
use crate::app::state::AppState;
use crate::input::command_parser::{self, ParsedCommand};
use crate::plugin::files::{self, Relist};
use crate::plugin::jobs::{JobSpec, Jobs};
use crate::plugin::request::{Cause, CommandSpec, PluginRequest, QueuedRequest};
use crate::terminal::TermCommand;
use crate::workers::WorkerMsg;

/// How many rounds of requests one input event may cause.
///
/// One round is what the plugins asked for directly; each further round is a
/// reaction to the round before. Four covers any sensible chain — a jump that
/// triggers an `on_enter_dir` that selects something that triggers `on_select`
/// — while a genuine loop is cut off before anyone notices a delay.
pub const MAX_ROUNDS: usize = 4;

/// How many commands may take over the terminal in a row after one event.
///
/// A command's return can make a plugin ask for another, and each one takes
/// the screen from the user, so a chain has to end.
pub const MAX_COMMANDS: usize = 4;

/// How many requests may wait for the user to finish what they are doing.
pub const MAX_HELD: usize = 64;

/// What Trail keeps on plugins' behalf between events.
#[derive(Debug, Default)]
pub struct HostState {
    /// Commands running in the background.
    pub jobs: Jobs,
    /// The segment each plugin set with `trail.set_status`, in load order.
    ///
    /// Unlike a notice, one stays until its plugin clears it: it is for
    /// standing information, not for reporting that something happened.
    statuses: Vec<(String, String)>,
    /// The directory plugins were last told they entered. `None` until the
    /// first settle, which is what makes the start directory count as entered.
    announced_dir: Option<PathBuf>,
    /// The entry plugins were last told was selected.
    announced_entry: Option<PathBuf>,
    /// The marks plugins were last told about.
    announced_marks: Vec<PathBuf>,
    /// What renames have left to do to the listing.
    pub(crate) relist: Relist,
    /// Requests waiting until the user has finished what they are doing.
    held: Vec<Held>,
    /// Terminal commands waiting behind `AppState::pending_external`.
    commands: VecDeque<Action>,
}

/// A waiting request, with where the user was when it was made.
#[derive(Debug)]
struct Held {
    queued: QueuedRequest,
    dir: PathBuf,
    entry: Option<PathBuf>,
}

impl HostState {
    /// The status-bar segments plugins have set, in load order.
    pub fn statuses(&self) -> impl Iterator<Item = &str> {
        self.statuses.iter().map(|(_, text)| text.as_str())
    }
}

/// Tells plugins what changed and applies every request they make, in rounds,
/// until there are none or [`MAX_ROUNDS`] is reached.
///
/// `refresh` is called after any round that may have changed what is on
/// screen, so the caller can re-run the preview. Requests still queued after
/// the last round are dropped and reported, rather than carried into the next
/// input event where they would look like something the user did.
pub fn settle(
    state: &mut AppState,
    worker_tx: &mpsc::Sender<WorkerMsg>,
    refresh: &mut dyn FnMut(&mut AppState),
) {
    let mut waited = release(state);
    for _ in 0..MAX_ROUNDS {
        announce(state);
        let mut requests = std::mem::take(&mut waited);
        requests.extend(take(state));
        if requests.is_empty() {
            return;
        }
        let before = (state.selected, state.cwd.clone());
        let mut visible = false;
        for queued in requests {
            // Asked each time: a request can itself put up a question.
            if must_wait(&queued.request) && !is_settled(state) {
                hold(state, queued);
                continue;
            }
            // Anything but another rename may look at the listing.
            if !matches!(queued.request, PluginRequest::Rename { .. }) {
                files::relist(state);
            }
            visible |= changes_view(&queued.request);
            apply(queued, state, worker_tx);
        }
        files::relist(state);
        if visible || before != (state.selected, state.cwd.clone()) {
            refresh(state);
        }
    }
    announce(state);
    let dropped = take(state);
    if !dropped.is_empty() {
        state.set_error(format!(
            "plugins: stopped after {MAX_ROUNDS} rounds of requests causing more requests \
             ({} dropped) — two hooks are probably answering each other",
            dropped.len()
        ));
    }
}

/// Fires `on_enter_dir`, `on_select` and `on_marks_change` for whatever changed
/// since plugins were last told.
///
/// Comparing here, rather than firing from each thing that can change them,
/// covers every way of moving — `l`, `h`, `u`, `:jump`, a tab switch, a search,
/// a plugin's own `navigate` — and stays quiet when a file merely changed on
/// disk.
fn announce(state: &mut AppState) {
    if state.plugin_engine.is_none() {
        return;
    }
    if state.plugins.announced_dir.as_ref() != Some(&state.cwd) {
        state.plugins.announced_dir = Some(state.cwd.clone());
        if let Some(engine) = &state.plugin_engine {
            engine.fire_on_enter_dir(state, &state.cwd);
        }
    }
    let entry = state.selected_entry().cloned();
    let path = entry.as_ref().map(|e| e.path.clone());
    if state.plugins.announced_entry != path {
        state.plugins.announced_entry = path;
        if let (Some(engine), Some(entry)) = (&state.plugin_engine, &entry) {
            engine.fire_on_select(state, entry);
        }
    }
    announce_marks(state);
}

/// Fires `on_marks_change` if entries were marked or unmarked.
fn announce_marks(state: &mut AppState) {
    let listening = state
        .plugin_engine
        .as_ref()
        .is_some_and(|e| e.has_marks_hooks());
    if !listening || state.marks.paths().eq(&state.plugins.announced_marks) {
        return;
    }
    let now: Vec<PathBuf> = state.marks.paths().cloned().collect();
    let before = std::mem::replace(&mut state.plugins.announced_marks, now);
    // Both lists are in path order, as the mark set is.
    let without = |these: &[PathBuf], those: &[PathBuf]| -> Vec<PathBuf> {
        these
            .iter()
            .filter(|p| those.binary_search(p).is_err())
            .cloned()
            .collect()
    };
    let now = &state.plugins.announced_marks;
    let (added, removed) = (without(now, &before), without(&before, now));
    if let Some(engine) = &state.plugin_engine {
        engine.fire_on_marks_change(state, &added, &removed);
    }
}

fn take(state: &AppState) -> Vec<QueuedRequest> {
    state
        .plugin_engine
        .as_ref()
        .map(|e| e.take_requests())
        .unwrap_or_default()
}

/// Whether the user is between things: no range, query or command half made,
/// and no question waiting for a `y`.
fn is_settled(state: &AppState) -> bool {
    state.mode == Mode::Navigation && !state.pending_delete && state.terminal.pending().is_none()
}

/// Whether a request could change what the user's next key does.
///
/// A delete prompt is the sharp case: `y` deletes whatever is selected or
/// marked when it is pressed, not what the prompt named when it appeared.
fn must_wait(request: &PluginRequest) -> bool {
    !matches!(
        request,
        PluginRequest::Notify(_)
            | PluginRequest::Error(_)
            | PluginRequest::SetStatus(_)
            | PluginRequest::Yank(_)
            | PluginRequest::MarksUsed(_)
            | PluginRequest::Spawn { .. }
    )
}

/// Whether a request means "here": it depends on the directory or the
/// selection the plugin saw, so it is wrong once either has changed.
fn means_here(request: &PluginRequest) -> bool {
    let relative = |p: &str| !Path::new(p).is_absolute();
    match request {
        PluginRequest::Navigate(path) | PluginRequest::OpenTab(Some(path)) => !path.is_absolute(),
        PluginRequest::Mark(paths) | PluginRequest::Unmark(paths) => {
            paths.iter().any(|p| relative(p))
        }
        PluginRequest::Rename { path, .. } => relative(path),
        other => matches!(
            other,
            PluginRequest::Select(_)
                | PluginRequest::Move(_)
                | PluginRequest::GoParent
                | PluginRequest::Back
                | PluginRequest::Forward
                | PluginRequest::Command(_)
                | PluginRequest::Run { .. }
                | PluginRequest::CloseTab
        ),
    }
}

/// Keeps `queued` until the user has finished what they are doing.
fn hold(state: &mut AppState, queued: QueuedRequest) {
    if state.plugins.held.len() >= MAX_HELD {
        state.set_error(format!(
            "plugin {}: too many requests waiting, one was dropped",
            queued.plugin
        ));
        return;
    }
    let held = Held {
        queued,
        dir: state.cwd.clone(),
        entry: state.selected_entry().map(|e| e.path.clone()),
    };
    state.plugins.held.push(held);
}

/// Takes the waiting requests if the user has finished, without those that
/// meant a place the user has since left.
///
/// All are judged before any is applied, so that a plugin's own `select` does
/// not make the request after it look out of date.
fn release(state: &mut AppState) -> Vec<QueuedRequest> {
    if state.plugins.held.is_empty() || !is_settled(state) {
        return Vec::new();
    }
    let entry = state.selected_entry().map(|e| e.path.clone());
    let held = std::mem::take(&mut state.plugins.held);
    held.into_iter()
        .filter_map(|h| {
            let moved = h.dir != state.cwd || h.entry != entry;
            if moved && means_here(&h.queued.request) {
                tracing::info!(
                    plugin = %h.queued.plugin,
                    "dropped a request that waited until the user had moved on: {:?}",
                    h.queued.request
                );
                return None;
            }
            Some(h.queued)
        })
        .collect()
}

/// The next command to give the terminal to, when `already_run` have run since
/// the last event.
///
/// Past [`MAX_COMMANDS`] the rest are dropped and reported: a plugin that runs
/// a command each time one ends would otherwise never give the screen back.
pub fn next_command(state: &mut AppState, already_run: usize) -> Option<Action> {
    let next = state
        .pending_external
        .take()
        .or_else(|| state.plugins.commands.pop_front())?;
    if already_run < MAX_COMMANDS {
        return Some(next);
    }
    let dropped = state.plugins.commands.len() + 1;
    state.plugins.commands.clear();
    state.set_error(format!(
        "plugins: stopped after {MAX_COMMANDS} commands in a row ({dropped} dropped)"
    ));
    None
}

/// Whether a request can change the listing or the preview, as opposed to
/// only the status bar or the clipboard.
fn changes_view(request: &PluginRequest) -> bool {
    !matches!(
        request,
        PluginRequest::Notify(_)
            | PluginRequest::Error(_)
            | PluginRequest::SetStatus(_)
            | PluginRequest::Yank(_)
            | PluginRequest::Spawn { .. }
    )
}

/// Applies one request, keeping any terminal command it starts in turn behind
/// the ones already waiting.
fn apply(queued: QueuedRequest, state: &mut AppState, worker_tx: &mpsc::Sender<WorkerMsg>) {
    let waiting = state.pending_external.take();
    if let Some(engine) = &state.plugin_engine {
        engine.set_applying(Some(queued.cause));
    }
    apply_request(queued, state, worker_tx);
    if let Some(engine) = &state.plugin_engine {
        engine.set_applying(None);
    }
    if waiting.is_some() {
        let started = std::mem::replace(&mut state.pending_external, waiting);
        state.plugins.commands.extend(started);
    }
}

/// Applies one request to `state`.
///
/// Failures are reported through [`AppState::set_error`], never returned: a
/// plugin asking for something impossible is the plugin's problem, and the
/// requests queued after it still run.
fn apply_request(queued: QueuedRequest, state: &mut AppState, worker_tx: &mpsc::Sender<WorkerMsg>) {
    let QueuedRequest {
        plugin,
        cause,
        request,
    } = queued;
    let plugin = plugin.as_str();
    match request {
        PluginRequest::Navigate(path) => {
            let target = resolve(&state.cwd, &path);
            if !target.is_dir() {
                state.set_error(format!(
                    "plugin {plugin}: navigate: {} is not a directory",
                    crate::pathfmt::display(&target)
                ));
            } else if let Err(e) = state.enter_dir(target) {
                state.set_error(format!("plugin {plugin}: navigate: {e}"));
            }
        }
        PluginRequest::Select(target) => select(state, plugin, &target),
        PluginRequest::Move(n) => {
            let step = if n < 0 {
                Action::MoveUp
            } else {
                Action::MoveDown
            };
            // Bounded by the listing: moving further than the list is long
            // changes nothing more, so there is no reason to loop past it.
            let times = n.unsigned_abs().min(state.filtered_count() as u64);
            for _ in 0..times {
                run(state, plugin, step.clone());
            }
        }
        PluginRequest::GoParent => run(state, plugin, Action::GoParent),
        PluginRequest::Back => run(state, plugin, Action::HistoryBack),
        PluginRequest::Forward => run(state, plugin, Action::HistoryForward),
        PluginRequest::Refresh => run(state, plugin, Action::Refresh),
        PluginRequest::CloseTab => run(state, plugin, Action::CloseTab),
        PluginRequest::OpenTab(path) => {
            let path = path.map(|p| resolve(&state.cwd, &p));
            if let Err(e) = state.open_tab(path) {
                state.set_error(format!("plugin {plugin}: open_tab: {e}"));
            }
        }
        PluginRequest::SetSort {
            by,
            reverse,
            dirs_first,
        } => {
            let mut settings = state.sort;
            if let Some(by) = by.as_deref().and_then(crate::app::sort::SortBy::parse) {
                settings.by = by;
            }
            if let Some(reverse) = reverse {
                settings.reverse = reverse;
            }
            if let Some(dirs_first) = dirs_first {
                settings.dirs_first = dirs_first;
            }
            state.set_sort(settings);
        }
        PluginRequest::SetHidden(show) => {
            if state.show_hidden != show {
                run(state, plugin, Action::ToggleHidden);
            }
        }
        PluginRequest::Yank(text) => actions::record_yank(state, Ok(text)),
        PluginRequest::Mark(paths) => files::mark(state, plugin, &paths),
        PluginRequest::Unmark(paths) => files::unmark(state, &paths),
        PluginRequest::ClearMarks => {
            state.marks.clear();
            state.dirty = true;
        }
        PluginRequest::MarksUsed(paths) => files::marks_used(state, &paths),
        PluginRequest::Rename { path, new_name } => {
            files::rename(state, plugin, &path, &new_name);
        }
        PluginRequest::SetConfig { key, value } => set_config(state, plugin, &key, &value),
        PluginRequest::Command(line) => match command_parser::parse(&line, false) {
            Ok(command) => run_command(state, plugin, cause, command),
            Err(e) => state.set_error(format!("plugin {plugin}: command `{line}`: {e}")),
        },
        PluginRequest::Run { cmd, pause } => {
            let argv = argv_for(&cmd, &state.config.general.shell);
            if argv.is_empty() {
                state.set_error(format!("plugin {plugin}: run: empty command"));
                return;
            }
            let pause = pause
                .as_deref()
                .and_then(shell_exec::ShellPause::parse)
                .unwrap_or_else(|| actions::configured_pause(state));
            state.pending_external = Some(Action::RunExternal {
                argv,
                cwd: state.cwd.clone(),
                pause,
                // Like an editor open: reported only if it fails, so a plugin
                // that opens things does not leave a result block each time.
                label: None,
                opens: None,
            });
            state.dirty = true;
        }
        PluginRequest::Spawn {
            id,
            cmd,
            cwd,
            wait_on_exit,
        } => {
            let spec = JobSpec {
                id,
                plugin: plugin.to_owned(),
                cmd,
                shell: state.config.general.shell.clone(),
                cwd: cwd.map_or_else(|| state.cwd.clone(), |c| resolve(&state.cwd, &c)),
                wait_on_exit,
            };
            if let Err(e) = state.plugins.jobs.start(spec, worker_tx.clone()) {
                state.set_error(format!("plugin {plugin}: spawn: {e}"));
            }
        }
        PluginRequest::Notify(text) => state.notify(text),
        PluginRequest::Error(text) => state.set_error(text),
        PluginRequest::SetStatus(text) => {
            set_status(state, plugin, text);
        }
    }
}

/// Sets or clears `plugin`'s segment of the status bar.
fn set_status(state: &mut AppState, plugin: &str, text: Option<String>) {
    let statuses = &mut state.plugins.statuses;
    statuses.retain(|(owner, _)| owner != plugin);
    if let Some(text) = text {
        statuses.push((plugin.to_owned(), text));
        if let Some(engine) = &state.plugin_engine {
            statuses.sort_by_key(|(owner, _)| engine.load_position(owner));
        }
    }
    state.dirty = true;
}

/// Changes a setting for this session, and only this session.
fn set_config(state: &mut AppState, plugin: &str, key: &str, value: &str) {
    if let Err(e) = actions::change_setting(state, key, value) {
        state.set_error(format!("plugin {plugin}: set_config: {e}"));
    }
}

/// Runs a `:` command for a plugin, refusing what only the user may ask for.
fn run_command(state: &mut AppState, plugin: &str, cause: Cause, command: ParsedCommand) {
    let users_key = cause == Cause::Action;
    match command {
        ParsedCommand::Set { key, value } => set_config(state, plugin, &key, &value),
        ParsedCommand::ConfigWrite if !users_key => state.set_error(format!(
            "plugin {plugin}: config write saves your settings, so it needs a key you press"
        )),
        ParsedCommand::Term(term) if !users_key => {
            // Any of these would send the keys the user is typing into a shell
            // somewhere else, and closing can ask a question.
            if state.terminal.shell_focused() || term == TermCommand::Close {
                state.set_error(format!(
                    "plugin {plugin}: the terminal panel is in use, so :term needs a key you press"
                ));
                return;
            }
            run(
                state,
                plugin,
                Action::ExecuteCommand(ParsedCommand::Term(term)),
            );
            state.terminal.release_keyboard();
        }
        other => run(state, plugin, Action::ExecuteCommand(other)),
    }
}

/// Runs `action` the way a keystroke would, reporting a failure.
fn run(state: &mut AppState, plugin: &str, action: Action) {
    if let Err(e) = actions::apply(action, state) {
        state.set_error(format!("plugin {plugin}: {e}"));
    }
}

/// A path a plugin gave, made absolute against `cwd` and with `.` and `..`
/// resolved lexically.
///
/// Lexically rather than through the filesystem: a plugin's `navigate("..")`
/// should land where the user would by pressing `h`, not wherever a symlink
/// in between points.
pub(crate) fn resolve(cwd: &Path, path: &Path) -> PathBuf {
    use std::path::Component;
    let joined = if path.is_absolute() {
        path.to_owned()
    } else {
        cwd.join(path)
    };
    let mut out = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Moves the selection to the entry `target` names: a file name in the
/// current listing, or a path.
fn select(state: &mut AppState, plugin: &str, target: &str) {
    let as_path = resolve(&state.cwd, Path::new(target));
    let found = state.filtered_entries().position(|(_, e)| {
        e.file_name == target || e.path == as_path || crate::pathfmt::display(&e.path) == target
    });
    match found {
        Some(index) => {
            if state.selected != index {
                state.selected = index;
                state.dirty = true;
            }
        }
        None => state.set_error(format!(
            "plugin {plugin}: select: no '{target}' in this listing"
        )),
    }
}

fn argv_for(cmd: &CommandSpec, shell: &str) -> Vec<String> {
    match cmd {
        CommandSpec::Argv(argv) => argv.clone(),
        CommandSpec::Shell(line) => shell_exec::shell_argv(shell, line),
    }
}
