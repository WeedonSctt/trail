//! Settings, from a plugin's side: its own config file, and saving one of
//! Trail's.
//!
//! Each plugin has `plugins/<name>.toml` in Trail's config directory.
//! `trail.options` reads it over the plugin's defaults and `trail.save_options`
//! writes keys back, leaving the comments and the layout alone. Both act at
//! once rather than through the request queue: they touch nothing of Trail's,
//! and a mistake is then an error at the call. See `docs/plugin_api_plan.md`
//! §4.15.

use std::path::PathBuf;

use mlua::{Lua, Table, Value};
use toml_edit::{Array, DocumentMut, InlineTable, Item, TableLike};

use crate::app::state::AppState;
use crate::config::persist;
use crate::plugin::api::{push, registry_mut};
use crate::plugin::read::toml_to_lua;
use crate::plugin::request::{Cause, PluginRequest};

/// How deep tables may nest. A Lua table can contain itself, and TOML cannot.
const MAX_DEPTH: usize = 16;

/// The directory plugins' config files are in. Lua app data; absent in an
/// engine nobody gave one, which then reads no file and can write none.
pub(crate) struct OptionsDir(pub PathBuf);

fn error(message: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(message.into())
}

/// Adds `trail.options` and `trail.save_options`.
pub(crate) fn install(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    trail.set("options", lua.create_function(options)?)?;
    trail.set("save_options", lua.create_function(save_options)?)?;
    Ok(())
}

/// The calling plugin's config file.
fn file_of_caller(lua: &Lua) -> mlua::Result<Option<PathBuf>> {
    let name = format!("{}.toml", registry_mut(lua)?.current);
    Ok(lua.app_data_ref::<OptionsDir>().map(|dir| dir.0.join(name)))
}

/// The text of `file`, or `None` when there is no such file.
fn read(file: &std::path::Path) -> mlua::Result<Option<String>> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(error(format!("{}: {e}", crate::pathfmt::display(file)))),
    }
}

/// `trail.options(defaults)`: the file's values over `defaults`.
fn options<'lua>(lua: &'lua Lua, defaults: Option<Table<'lua>>) -> mlua::Result<Table<'lua>> {
    let found = match file_of_caller(lua)? {
        Some(file) => read(&file)?.map(|text| (file, text)),
        None => None,
    };
    let Some((file, text)) = found else {
        return defaults.map_or_else(|| lua.create_table(), Ok);
    };
    let shown = crate::pathfmt::display(&file);
    let values: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        // Its first line says where, `TOML parse error at line 3, column 1`.
        let report = e.to_string();
        let place = report.lines().next().unwrap_or("not valid TOML");
        error(format!("{shown}: {place}: {}", e.message()))
    })?;
    let Some(defaults) = defaults else {
        return match toml_to_lua(lua, &toml::Value::Table(values))? {
            Value::Table(table) => Ok(table),
            _ => lua.create_table(),
        };
    };
    let mut problems = Vec::new();
    let merged = over(lua, &defaults, &values, "", &mut problems)?;
    if !problems.is_empty() {
        let plugin = registry_mut(lua)?.current.clone();
        let message = format!("plugin {plugin}: {shown}: {}", problems.join("; "));
        push(lua, PluginRequest::Error(message))?;
    }
    Ok(merged)
}

/// `values` over `defaults`, noting the keys that are not among the defaults
/// and the values of another type, which are left out.
fn over<'lua>(
    lua: &'lua Lua,
    defaults: &Table<'lua>,
    values: &toml::Table,
    section: &str,
    problems: &mut Vec<String>,
) -> mlua::Result<Table<'lua>> {
    let merged = lua.create_table()?;
    for pair in defaults.clone().pairs::<Value, Value>() {
        let (key, value) = pair?;
        merged.set(key, value)?;
    }
    for (key, value) in values {
        let default: Value = defaults.get(key.as_str())?;
        match (&default, value) {
            (Value::Nil, _) => problems.push(format!("unknown key `{section}{key}`")),
            (Value::Table(inner), toml::Value::Table(values)) if is_map(inner) => {
                let section = format!("{section}{key}.");
                merged.set(key.as_str(), over(lua, inner, values, &section, problems)?)?;
            }
            _ if same_type(&default, value) => {
                merged.set(key.as_str(), toml_to_lua(lua, value)?)?;
            }
            _ => problems.push(format!(
                "`{section}{key}` should be a {}, not a {}",
                default.type_name(),
                value.type_str()
            )),
        }
    }
    Ok(merged)
}

/// Whether `table` has names rather than positions. An empty one could be
/// either, and is neither.
fn is_map(table: &Table) -> bool {
    table.raw_len() == 0 && !table.is_empty()
}

fn same_type(default: &Value, value: &toml::Value) -> bool {
    match (default, value) {
        (Value::String(_), toml::Value::String(_) | toml::Value::Datetime(_))
        | (Value::Boolean(_), toml::Value::Boolean(_))
        | (Value::Integer(_) | Value::Number(_), toml::Value::Integer(_) | toml::Value::Float(_)) => {
            true
        }
        (Value::Table(table), toml::Value::Array(_)) => !is_map(table),
        (Value::Table(table), toml::Value::Table(_)) => table.is_empty(),
        _ => false,
    }
}

/// `trail.save_options(values)`: writes `values` into the plugin's file.
fn save_options(lua: &Lua, values: Table) -> mlua::Result<()> {
    let file = file_of_caller(lua)?
        .ok_or_else(|| error("save_options: there is no config directory to write in"))?;
    let shown = crate::pathfmt::display(&file);
    let mut doc: DocumentMut = read(&file)?.unwrap_or_default().parse().map_err(|_| {
        error(format!(
            "save_options: {shown} is not valid TOML, so it was left alone"
        ))
    })?;
    merge(doc.as_table_mut(), &values, MAX_DEPTH)?;
    persist::write_whole(&file, &doc.to_string())
        .map_err(|e| error(format!("save_options: {shown}: {e}")))
}

/// Writes `values` into `target`, key by key, in alphabetical order.
fn merge(target: &mut dyn TableLike, values: &Table, depth: usize) -> mlua::Result<()> {
    let mut pairs = Vec::new();
    for pair in values.clone().pairs::<Value, Value>() {
        match pair? {
            (Value::String(key), value) => pairs.push((key.to_str()?.to_owned(), value)),
            (other, _) => {
                return Err(error(format!(
                    "save_options: a key must be a name, not a {}",
                    other.type_name()
                )))
            }
        }
    }
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    for (key, value) in pairs {
        if let (Value::Table(inner), Some(existing)) = (
            &value,
            target.get_mut(&key).and_then(Item::as_table_like_mut),
        ) {
            if is_map(inner) && depth > 0 {
                merge(existing, inner, depth - 1)?;
                continue;
            }
        }
        let mut new = to_toml(&value, depth)?;
        match target.get_mut(&key) {
            // In place, so the comments around the old value stay.
            Some(slot) => {
                if let Some(old) = slot.as_value() {
                    *new.decor_mut() = old.decor().clone();
                }
                *slot = Item::Value(new);
            }
            None => {
                target.insert(&key, Item::Value(new));
            }
        }
    }
    Ok(())
}

fn to_toml(value: &Value, depth: usize) -> mlua::Result<toml_edit::Value> {
    Ok(match value {
        Value::String(text) => text.to_str()?.into(),
        Value::Integer(n) => (*n).into(),
        Value::Number(n) => (*n).into(),
        Value::Boolean(b) => (*b).into(),
        Value::Table(_) if depth == 0 => {
            return Err(error("save_options: tables are nested too deep"))
        }
        Value::Table(table) if is_map(table) => {
            let mut inline = InlineTable::new();
            merge(&mut inline, table, depth - 1)?;
            inline.into()
        }
        Value::Table(table) => {
            let mut array = Array::new();
            for item in table.clone().sequence_values::<Value>() {
                array.push(to_toml(&item?, depth - 1)?);
            }
            array.into()
        }
        other => {
            return Err(error(format!(
                "save_options: cannot save a {}",
                other.type_name()
            )))
        }
    })
}

/// Changes one of Trail's settings: for this session, or with `save` in the
/// user's config file too, which takes a key they pressed.
pub(crate) fn set_config(
    state: &mut AppState,
    plugin: &str,
    cause: Cause,
    (key, value): (&str, &str),
    save: bool,
) {
    if save && cause != Cause::Action {
        state.set_error(format!(
            "plugin {plugin}: saving a setting changes your config file, so it needs a key you press"
        ));
        return;
    }
    if let Err(e) = crate::actions::change_setting(state, key, value) {
        state.set_error(format!("plugin {plugin}: set_config: {e}"));
        return;
    }
    if !save {
        return;
    }
    let Some(full) = persist::canonical_key(key) else {
        state.set_error(format!(
            "plugin {plugin}: set_config: use the full name of `{key}` to save it"
        ));
        return;
    };
    let value = value.trim();
    let change = [(full.clone(), value.to_owned())];
    match crate::actions::save_settings(state, &change) {
        Ok(path) => {
            // An older `:set` of the same key must not come back over it.
            state.settings.forget(&full);
            state.notify(format!(
                "plugin {plugin} saved {full} = {value} to {}",
                crate::pathfmt::display(&path)
            ));
        }
        Err(e) => state.set_error(format!("plugin {plugin}: set_config: {e}")),
    }
}
