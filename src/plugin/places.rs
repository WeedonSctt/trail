//! Places: the paths plugins give, bookmarks, jumps and tabs.
//!
//! A plugin may write a path as a user would in `:mv`: absolute, relative to
//! the current directory, or starting with a bookmark's `@name`. The bookmarks
//! are the ones `:bookmark` and `:jump` use. See `docs/plugin_api_plan.md`
//! §4.12 and §4.14.

use std::path::{Path, PathBuf};

use mlua::{Lua, Table};

use crate::actions::{self, Action};
use crate::app::state::AppState;
use crate::pathfmt;
use crate::plugin::api::push;
use crate::plugin::host::resolve;
use crate::plugin::request::PluginRequest;

/// `path` made absolute, with a leading `@name` expanded.
///
/// # Errors
///
/// Returns a message when `@name` names no bookmark.
pub(crate) fn locate(state: &AppState, path: &str) -> Result<PathBuf, String> {
    let expanded = state
        .expand_bookmark(path)
        .map_err(|name| format!("no bookmark named '{name}'"))?;
    Ok(resolve(&state.cwd, &expanded))
}

/// Whether what `path` means depends on the current directory.
pub(crate) fn is_relative(path: &str) -> bool {
    !path.starts_with('@') && !Path::new(path).is_absolute()
}

/// Like [`locate`], for a path that has to be a directory.
fn locate_dir(state: &AppState, path: &str) -> Result<PathBuf, String> {
    let dir = locate(state, path)?;
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(format!("{} is not a directory", pathfmt::display(&dir)))
    }
}

/// Adds the write functions that go to a place or change one.
pub(crate) fn install(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    trail.set(
        "navigate",
        lua.create_function(|lua, (path, opts): (String, Option<Table>)| {
            let jump: Option<bool> = match opts {
                Some(opts) => opts.get("jump")?,
                None => None,
            };
            let jump = jump.unwrap_or(false);
            push(lua, PluginRequest::Navigate { path, jump })
        })?,
    )?;
    trail.set(
        "return_from_jump",
        lua.create_function(|lua, ()| push(lua, PluginRequest::ReturnFromJump))?,
    )?;
    trail.set(
        "add_bookmark",
        lua.create_function(|lua, (name, path): (String, Option<String>)| {
            let name = name.trim().to_owned();
            // `@name/sub` is read up to the first separator.
            if name.is_empty() || name.starts_with('@') || name.contains(['/', '\\']) {
                return Err(mlua::Error::RuntimeError(format!(
                    "add_bookmark: '{name}' cannot be a bookmark's name"
                )));
            }
            push(lua, PluginRequest::AddBookmark { name, path })
        })?,
    )?;
    trail.set(
        "remove_bookmark",
        lua.create_function(|lua, name: String| push(lua, PluginRequest::RemoveBookmark(name)))?,
    )?;
    trail.set(
        "open_tab",
        lua.create_function(|lua, path: Option<String>| push(lua, PluginRequest::OpenTab(path)))?,
    )?;
    trail.set(
        "switch_tab",
        lua.create_function(|lua, n: usize| push(lua, PluginRequest::SwitchTab(n)))?,
    )?;
    trail.set(
        "close_tab",
        lua.create_function(|lua, n: Option<usize>| push(lua, PluginRequest::CloseTab(n)))?,
    )?;
    Ok(())
}

/// Enters `path`. With `jump` it is recorded, so `U` returns from it.
pub(crate) fn navigate(state: &mut AppState, path: &str, jump: bool) -> Result<(), String> {
    let target = locate_dir(state, path)?;
    // As for `:jump`: a jump to where the user already is would give a `U`
    // that does nothing.
    if jump && target != state.cwd {
        state.history.push_jump(state.cwd.clone());
    }
    state.enter_dir(target).map_err(|e| e.to_string())
}

/// Opens a tab at `path`, or at the current directory.
pub(crate) fn open_tab(state: &mut AppState, path: Option<&str>) -> Result<(), String> {
    let dir = path.map(|path| locate_dir(state, path)).transpose()?;
    state.open_tab(dir).map_err(|e| e.to_string())
}

/// Switches to tab `n`, counted from 1.
pub(crate) fn switch_tab(state: &mut AppState, n: usize) -> Result<(), String> {
    let index = tab_index(state, n)?;
    state.switch_tab_to(index).map_err(|e| e.to_string())
}

/// Closes tab `n`, counted from 1, or the active one. The last tab stays.
pub(crate) fn close_tab(state: &mut AppState, n: Option<usize>) -> Result<(), String> {
    if let Some(n) = n {
        let index = tab_index(state, n)?;
        if index != state.tab_manager.active {
            state.tab_manager.close_other(index);
            state.dirty = true;
            return Ok(());
        }
    }
    actions::apply(Action::CloseTab, state).map_err(|e| e.to_string())
}

fn tab_index(state: &AppState, n: usize) -> Result<usize, String> {
    if (1..=state.tab_manager.len()).contains(&n) {
        Ok(n - 1)
    } else {
        Err(format!("there is no tab {n}"))
    }
}

const NO_STORE: &str = "the bookmarks could not be loaded";

/// Bookmarks `path`, or the current directory, as `name`.
pub(crate) fn add_bookmark(
    state: &mut AppState,
    name: String,
    path: Option<&str>,
) -> Result<(), String> {
    let dir = match path {
        Some(path) => locate_dir(state, path)?,
        None => state.cwd.clone(),
    };
    let store = state.bookmark_store.as_mut().ok_or(NO_STORE)?;
    store.add(name.clone(), dir).map_err(|e| e.to_string())?;
    state.notify(format!("bookmark added: {name}"));
    Ok(())
}

/// Removes the bookmark `name`.
pub(crate) fn remove_bookmark(state: &mut AppState, name: &str) -> Result<(), String> {
    let store = state.bookmark_store.as_mut().ok_or(NO_STORE)?;
    if store.get(name).is_none() {
        return Err(format!("no bookmark named '{name}'"));
    }
    store.remove(name).map_err(|e| e.to_string())?;
    state.notify(format!("bookmark removed: {name}"));
    Ok(())
}

/// `trail.bookmarks()`: every bookmark as `{ name, path }`, by name.
pub(crate) fn bookmarks<'lua>(lua: &'lua Lua, state: &AppState) -> mlua::Result<Vec<Table<'lua>>> {
    let Some(store) = &state.bookmark_store else {
        return Ok(Vec::new());
    };
    store
        .list()
        .map(|(name, path)| {
            let t = lua.create_table()?;
            t.set("name", name)?;
            t.set("path", pathfmt::display(path))?;
            Ok(t)
        })
        .collect()
}

/// `trail.history()`: where `u`, `Ctrl-r` and `U` would go, as far as it is
/// known.
pub(crate) fn history<'lua>(lua: &'lua Lua, state: &AppState) -> mlua::Result<Table<'lua>> {
    let t = lua.create_table()?;
    t.set("can_back", state.history.can_go_back())?;
    t.set("can_forward", state.history.can_go_forward())?;
    let jump_from = state.history.newest_jump().map(|dir| pathfmt::display(dir));
    t.set("jump_from", jump_from)?;
    Ok(t)
}
