//! The static half of the `trail` Lua table: registration and utilities, and
//! the tables behind them. The write functions are in [`crate::plugin::writes`].
//!
//! Every function here is `'static` — it closes over nothing but the Lua state
//! and talks to the engine through Lua app data: registrations land in
//! `Registry`, write requests in `Queue`, job callbacks in `Callbacks`. The
//! read functions (`trail.selection` and friends) need `&AppState` and are
//! installed per call by the engine instead; outside a call they are the stubs
//! `install_read_stubs` puts back. See `docs/plugin_api_plan.md` §3 and §4.

use std::collections::HashMap;
use std::time::Duration;

use mlua::{Function, Lua, RegistryKey, Table, Value, Variadic};

use crate::app::mode::Mode;
use crate::plugin::previewer::{PreviewerRule, DEFAULT_TIMEOUT_MS};
use crate::plugin::request::{Cause, PluginRequest, QueuedRequest};
use crate::plugin::writes::{command_spec, install_writes};

/// A registered callback, attributed to the plugin that registered it.
pub(crate) struct Hook {
    /// The registering plugin's name, for error messages.
    pub plugin: String,
    /// The Lua function, kept alive in the Lua registry.
    pub key: RegistryKey,
}

/// A key or sequence a plugin bound to one of its actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The plugin that asked for it.
    pub plugin: String,
    /// The key or sequence, in `[keymap]` spelling: `gv`, `ctrl-g`.
    pub keys: String,
    /// The registered action it runs.
    pub action: String,
    /// The argument passed to the action.
    pub arg: String,
    /// Whether it fires in Navigation Mode.
    pub in_navigation: bool,
    /// Whether it fires in visual mode.
    pub in_visual: bool,
}

impl Binding {
    /// Whether the binding fires in `mode`.
    pub fn fires_in(&self, mode: &Mode) -> bool {
        match mode {
            Mode::Navigation => self.in_navigation,
            Mode::Visual { .. } => self.in_visual,
            _ => false,
        }
    }
}

/// An action a plugin registered.
pub(crate) struct RegisteredAction {
    /// What `:plugin` and `trail.bind` call it.
    pub name: String,
    /// The function it runs.
    pub hook: Hook,
    /// Whether `@` repeats it when a key ran it.
    pub repeatable: bool,
}

/// Everything plugins have registered, in load order.
#[derive(Default)]
pub(crate) struct Registry {
    /// The plugin whose code is running now: set by the engine before every
    /// load and every call, so a registration made at runtime is attributed
    /// to the plugin that made it.
    pub current: String,
    /// Why that code is running, which every request it makes carries.
    pub cause: Cause,
    /// The plugins that loaded, in load order.
    pub loaded: Vec<String>,
    pub on_select: Vec<Hook>,
    pub on_enter_dir: Vec<Hook>,
    pub on_fs_change: Vec<Hook>,
    pub on_marks_change: Vec<Hook>,
    pub actions: Vec<RegisteredAction>,
    pub bindings: Vec<Binding>,
    pub previewers: Vec<PreviewerRule>,
}

/// Requests queued since the host last drained.
#[derive(Default)]
pub(crate) struct Queue(pub Vec<QueuedRequest>);

/// `on_exit` callbacks of jobs still running, by job id.
#[derive(Default)]
pub(crate) struct Callbacks {
    pub next_id: u64,
    pub by_job: HashMap<u64, Hook>,
}

/// The message a read function raises when called outside a hook.
const OUTSIDE_CALL: &str =
    "is only available inside a hook, an action or a job callback, not at load time";

/// The read functions, by name. Kept in one list so the engine installs and
/// removes exactly the same set.
pub(crate) const READ_FUNCTIONS: &[&str] = &[
    "selection",
    "entries",
    "cwd",
    "config",
    "tabs",
    "mode",
    "marks",
    "targets",
];

/// Builds the `trail` global and the app data the engine relies on.
pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    lua.set_app_data(Registry::default());
    lua.set_app_data(Queue::default());
    lua.set_app_data(Callbacks::default());

    let trail = lua.create_table()?;
    install_registration(lua, &trail)?;
    install_writes(lua, &trail)?;
    install_utilities(lua, &trail)?;
    install_read_stubs(lua, &trail)?;
    lua.globals().set("trail", trail)?;
    Ok(())
}

/// Replaces the read functions with stubs that raise a clear error.
///
/// The engine installs scoped versions for the length of one call; after it,
/// a plugin that stashed one would otherwise get mlua's "callback destructed",
/// which says nothing about what the plugin did wrong.
pub(crate) fn install_read_stubs(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    for name in READ_FUNCTIONS {
        let message = format!("trail.{name}() {OUTSIDE_CALL}");
        trail.set(
            *name,
            lua.create_function(move |_, _: Variadic<Value>| -> mlua::Result<()> {
                Err(mlua::Error::RuntimeError(message.clone()))
            })?,
        )?;
    }
    Ok(())
}

fn registry_mut(lua: &Lua) -> mlua::Result<mlua::AppDataRefMut<'_, Registry>> {
    lua.app_data_mut::<Registry>()
        .ok_or_else(|| mlua::Error::RuntimeError("plugin registry missing".to_owned()))
}

/// Queues `request` for the host to apply after the current call returns.
pub(crate) fn push(lua: &Lua, request: PluginRequest) -> mlua::Result<()> {
    let (plugin, cause) = {
        let registry = registry_mut(lua)?;
        (registry.current.clone(), registry.cause)
    };
    lua.app_data_mut::<Queue>()
        .ok_or_else(|| mlua::Error::RuntimeError("plugin queue missing".to_owned()))?
        .0
        .push(QueuedRequest {
            plugin,
            cause,
            request,
        });
    Ok(())
}

pub(crate) fn hook(lua: &Lua, f: Function) -> mlua::Result<Hook> {
    let plugin = registry_mut(lua)?.current.clone();
    Ok(Hook {
        plugin,
        key: lua.create_registry_value(f)?,
    })
}

fn install_registration(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    trail.set(
        "on_select",
        lua.create_function(|lua, f: Function| {
            let h = hook(lua, f)?;
            registry_mut(lua)?.on_select.push(h);
            Ok(())
        })?,
    )?;
    trail.set(
        "on_enter_dir",
        lua.create_function(|lua, f: Function| {
            let h = hook(lua, f)?;
            registry_mut(lua)?.on_enter_dir.push(h);
            Ok(())
        })?,
    )?;
    trail.set(
        "on_fs_change",
        lua.create_function(|lua, f: Function| {
            let h = hook(lua, f)?;
            registry_mut(lua)?.on_fs_change.push(h);
            Ok(())
        })?,
    )?;
    trail.set(
        "on_marks_change",
        lua.create_function(|lua, f: Function| {
            let h = hook(lua, f)?;
            registry_mut(lua)?.on_marks_change.push(h);
            Ok(())
        })?,
    )?;
    trail.set(
        "on",
        lua.create_function(|lua, (event, f): (String, Function)| {
            let h = hook(lua, f)?;
            let mut registry = registry_mut(lua)?;
            match event.as_str() {
                "select" => registry.on_select.push(h),
                "enter_dir" => registry.on_enter_dir.push(h),
                "fs_change" => registry.on_fs_change.push(h),
                "marks_change" => registry.on_marks_change.push(h),
                other => {
                    return Err(mlua::Error::RuntimeError(format!(
                        "unknown event '{other}' — expected select, enter_dir, fs_change or marks_change"
                    )))
                }
            }
            Ok(())
        })?,
    )?;
    trail.set(
        "register_action",
        lua.create_function(|lua, (name, f, opts): (String, Function, Option<Table>)| {
            if name.trim().is_empty() || name.contains(char::is_whitespace) {
                return Err(mlua::Error::RuntimeError(format!(
                    "action name '{name}' must be one word"
                )));
            }
            let repeatable = match opts {
                Some(opts) => opts.get::<_, Option<bool>>("repeatable")?,
                None => None,
            };
            let hook = hook(lua, f)?;
            registry_mut(lua)?.actions.push(RegisteredAction {
                name,
                hook,
                repeatable: repeatable.unwrap_or(false),
            });
            Ok(())
        })?,
    )?;
    trail.set(
        "bind",
        lua.create_function(
            |lua, (keys, action, arg, opts): (String, String, Option<String>, Option<Table>)| {
                validate_keys(&keys)?;
                let (in_navigation, in_visual) = binding_modes(opts)?;
                let mut registry = registry_mut(lua)?;
                let plugin = registry.current.clone();
                registry.bindings.push(Binding {
                    plugin,
                    keys,
                    action,
                    arg: arg.unwrap_or_default(),
                    in_navigation,
                    in_visual,
                });
                Ok(())
            },
        )?,
    )?;
    trail.set(
        "register_previewer",
        lua.create_function(|lua, spec: Table| {
            let rule = previewer_rule(lua, &spec)?;
            registry_mut(lua)?.previewers.push(rule);
            Ok(())
        })?,
    )?;
    Ok(())
}

/// Reads `modes` from `trail.bind`'s options, as (Navigation Mode, visual
/// mode). Without it a binding is Navigation Mode's alone.
fn binding_modes(opts: Option<Table>) -> mlua::Result<(bool, bool)> {
    let modes: Option<Vec<String>> = match opts {
        Some(opts) => opts.get("modes")?,
        None => None,
    };
    let Some(modes) = modes else {
        return Ok((true, false));
    };
    if modes.is_empty() {
        return Err(mlua::Error::RuntimeError(
            "bind: `modes` is empty, so the key could never fire".to_owned(),
        ));
    }
    let (mut navigation, mut visual) = (false, false);
    for mode in &modes {
        match mode.as_str() {
            "navigation" => navigation = true,
            "visual" => visual = true,
            other => {
                return Err(mlua::Error::RuntimeError(format!(
                    "bind: unknown mode '{other}' — expected navigation or visual"
                )))
            }
        }
    }
    Ok((navigation, visual))
}

/// Rejects a key spelling that could never match a keystroke.
///
/// A key name (`ctrl-g`, `enter`) is one key. Anything else is typed
/// characters, and Navigation Mode's sequences are at most two keys long —
/// the prefix waits for exactly one more — so a longer string could never
/// complete.
fn validate_keys(keys: &str) -> mlua::Result<()> {
    let typed = keys.chars().count();
    let ok = crate::input::keymap::is_named_key(keys)
        || ((1..=2).contains(&typed) && !keys.contains(char::is_whitespace));
    if ok {
        Ok(())
    } else {
        Err(mlua::Error::RuntimeError(format!(
            "'{keys}' is not a key — use one or two characters like \"gv\", or a key name like \"ctrl-g\""
        )))
    }
}

fn previewer_rule(lua: &Lua, spec: &Table) -> mlua::Result<PreviewerRule> {
    let plugin = registry_mut(lua)?.current.clone();
    let name: Option<String> = spec.get("name")?;
    let strings = |field: &str| -> mlua::Result<Vec<String>> {
        let list: Option<Vec<String>> = spec.get(field)?;
        Ok(list.unwrap_or_default())
    };
    let extensions: Vec<String> = strings("extensions")?
        .into_iter()
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .collect();
    let names = strings("names")?;
    if extensions.is_empty() && names.is_empty() {
        return Err(mlua::Error::RuntimeError(
            "register_previewer needs `extensions` or `names`".to_owned(),
        ));
    }
    let command = command_spec(spec.get("command")?, "register_previewer `command`")?;
    let timeout_ms: Option<u64> = spec.get("timeout_ms")?;
    Ok(PreviewerRule {
        name: name.unwrap_or_else(|| plugin.clone()),
        plugin,
        extensions,
        names,
        command,
        timeout: Duration::from_millis(timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS)),
    })
}

fn install_utilities(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    trail.set(
        "log",
        lua.create_function(|lua, msg: String| {
            let plugin = registry_mut(lua)?.current.clone();
            tracing::info!(plugin = %plugin, "{msg}");
            Ok(())
        })?,
    )?;
    // Lua's own `print` writes to stdout, which is the screen Trail draws on.
    lua.globals().set(
        "print",
        lua.create_function(|lua, values: Variadic<Value>| {
            let text = values
                .iter()
                .map(Value::to_string)
                .collect::<mlua::Result<Vec<_>>>()?
                .join("\t");
            let plugin = registry_mut(lua)?.current.clone();
            tracing::info!(plugin = %plugin, "{text}");
            Ok(())
        })?,
    )?;
    trail.set(
        "version",
        lua.create_function(|_, ()| Ok(crate::version::VERSION))?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_spellings_are_checked() {
        assert!(validate_keys("gv").is_ok());
        assert!(validate_keys("ctrl-g").is_ok());
        assert!(validate_keys("shift-end").is_ok());
        assert!(validate_keys("-").is_ok());
        assert!(validate_keys("g-").is_ok());
        assert!(validate_keys("abc").is_err());
        assert!(validate_keys("").is_err());
        assert!(validate_keys("g v").is_err());
        assert!(validate_keys("hyper-x").is_err());
    }
}
