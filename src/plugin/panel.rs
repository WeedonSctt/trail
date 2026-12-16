//! Plugins and the terminal panel.
//!
//! A plugin may start a **new** shell and run a command in it. It may never
//! type into one that is already there, whoever opened it, and only a key the
//! user pressed lets it move the keyboard to the panel. See
//! `docs/plugin_api_plan.md` §4.13 and §6.4.

use mlua::{Lua, Scope, Table};

use crate::app::state::AppState;
use crate::pathfmt;
use crate::plugin::api::push;
use crate::plugin::places::locate;
use crate::plugin::request::{Cause, PluginRequest, ShellSpec};
use crate::terminal::{ConfirmPolicy, NewShell};

/// Adds the functions that need no answer. `trail.term_open` returns an id, so
/// it is lent for each call by [`lend`].
pub(crate) fn install(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    trail.set(
        "term_show",
        lua.create_function(|lua, opts: Option<Table>| {
            let focus: Option<bool> = match opts {
                Some(opts) => opts.get("focus")?,
                None => None,
            };
            let focus = focus.unwrap_or(false);
            push(lua, PluginRequest::TermShow { focus })
        })?,
    )?;
    trail.set(
        "term_hide",
        lua.create_function(|lua, ()| push(lua, PluginRequest::TermHide))?,
    )?;
    trail.set(
        "term_close",
        lua.create_function(|lua, id: u64| push(lua, PluginRequest::TermClose(id)))?,
    )?;
    Ok(())
}

/// Lends `trail.terminal` and `trail.term_open` over `state`.
pub(crate) fn lend<'lua, 'scope>(
    trail: &Table<'lua>,
    scope: &Scope<'lua, 'scope>,
    state: &'scope AppState,
) -> mlua::Result<()> {
    trail.set(
        "terminal",
        scope.create_function(move |lua, ()| terminal(lua, state))?,
    )?;
    trail.set(
        "term_open",
        scope.create_function(move |lua, opts: Option<Table>| {
            let opts = match opts {
                Some(opts) => opts,
                None => lua.create_table()?,
            };
            let command: Option<String> = opts.get("command")?;
            if command.iter().any(|c| c.contains(char::is_control)) {
                return Err(mlua::Error::RuntimeError(
                    "term_open: `command` must be one line, with no control characters".to_owned(),
                ));
            }
            let focus: Option<bool> = opts.get("focus")?;
            let shell = ShellSpec {
                id: state.terminal.reserve_id(),
                command: command.filter(|c| !c.trim().is_empty()),
                cwd: opts.get("cwd")?,
                profile: opts.get("profile")?,
                focus: focus.unwrap_or(false),
            };
            let id = shell.id;
            push(lua, PluginRequest::TermOpen(shell))?;
            Ok(id)
        })?,
    )?;
    Ok(())
}

/// `trail.terminal()`: the panel and the shells in it.
pub(crate) fn terminal<'lua>(lua: &'lua Lua, state: &AppState) -> mlua::Result<Table<'lua>> {
    let panel = &state.terminal;
    let t = lua.create_table()?;
    t.set("visible", panel.is_visible())?;
    t.set("focused", panel.shell_focused())?;
    t.set("maximized", panel.is_maximized())?;
    let shells = lua.create_table()?;
    for (index, session) in panel.sessions().iter().enumerate() {
        let shell = lua.create_table()?;
        shell.set("id", session.id())?;
        shell.set("n", index + 1)?;
        shell.set("profile", session.label())?;
        shell.set("plugin", session.owner())?;
        shells.push(shell)?;
    }
    if !panel.sessions().is_empty() {
        t.set("active", panel.active() + 1)?;
    }
    t.set("shells", shells)?;
    Ok(t)
}

const IN_USE: &str = "a shell is being typed in, so it needs a key you press";

/// Whether the user is typing in a shell that a hook or a callback must leave
/// alone.
fn in_use(state: &AppState, cause: Cause) -> bool {
    cause != Cause::Action && state.terminal.shell_focused()
}

/// Starts the shell `spec` describes.
pub(crate) fn open(
    state: &mut AppState,
    plugin: &str,
    cause: Cause,
    spec: &ShellSpec,
) -> Result<(), String> {
    if in_use(state, cause) {
        return Err(IN_USE.to_owned());
    }
    let cwd = match &spec.cwd {
        Some(dir) => locate(state, dir)?,
        None => state.cwd.clone(),
    };
    if !cwd.is_dir() {
        return Err(format!("{} is not a directory", pathfmt::display(&cwd)));
    }
    state.dirty = true;
    state.terminal.open_shell(
        &state.config.terminal,
        NewShell {
            id: spec.id,
            profile: spec.profile.as_deref(),
            cwd: &cwd,
            command: spec.command.as_deref(),
            owner: Some(plugin),
            focus: spec.focus && cause == Cause::Action,
        },
    )
}

/// Shows the panel, starting a shell if there is none, as the toggle key does.
pub(crate) fn show(state: &mut AppState, cause: Cause, focus: bool) -> Result<(), String> {
    if in_use(state, cause) {
        return Ok(());
    }
    if !state.terminal.is_visible() {
        state.terminal.toggle(&state.config.terminal, &state.cwd)?;
        state.terminal.release_keyboard();
    }
    if focus && cause == Cause::Action && !state.terminal.shell_focused() {
        state
            .terminal
            .switch_focus(&state.config.terminal, &state.cwd)?;
    }
    state.dirty = true;
    Ok(())
}

/// Hides the panel. Its shells keep running.
pub(crate) fn hide(state: &mut AppState, cause: Cause) -> Result<(), String> {
    if in_use(state, cause) {
        return Err(IN_USE.to_owned());
    }
    if state.terminal.is_visible() {
        state.terminal.toggle(&state.config.terminal, &state.cwd)?;
        state.dirty = true;
    }
    Ok(())
}

/// Closes the shell `id` if `plugin` opened it, asking first as
/// `[terminal] confirm_close` says. A hook or a callback cannot put a question
/// up, so it is refused where there would be one. A shell that is gone already
/// is no mistake: the user may have closed it.
pub(crate) fn close(
    state: &mut AppState,
    plugin: &str,
    cause: Cause,
    id: u64,
) -> Result<(), String> {
    let Some(index) = state.terminal.sessions().iter().position(|s| s.id() == id) else {
        return Ok(());
    };
    if state.terminal.sessions()[index].owner() != Some(plugin) {
        return Err("only the plugin that opened a shell can close it".to_owned());
    }
    let policy = ConfirmPolicy::parse(&state.config.terminal.confirm_close)
        .unwrap_or(ConfirmPolicy::WhenBusy);
    let question = state.terminal.close_question(index, policy);
    state.dirty = true;
    match question {
        None => state.terminal.close(id),
        Some(_) if cause != Cause::Action => {
            return Err("closing that shell asks first, so it needs a key you press".to_owned());
        }
        Some(confirm) => {
            // The question is about a shell the user can see.
            state.terminal.select(index + 1)?;
            state.terminal.ask(confirm);
        }
    }
    Ok(())
}
