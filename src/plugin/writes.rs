//! The write half of the `trail` Lua table: functions that ask for something.
//!
//! Each one checks its arguments, so a mistake is an error at the call site,
//! and queues a [`PluginRequest`] for [`crate::plugin::host`] to apply once the
//! call has returned. Registration and utilities are in [`crate::plugin::api`].
//! See `docs/plugin_api_plan.md` §4.3.

use std::time::Duration;

use mlua::{Function, Lua, Table, Value};

use crate::plugin::api::{callback, keep_callback, keep_output, next_id, push};
use crate::plugin::jobs::{JobProgress, JobSpec};
use crate::plugin::request::{CommandSpec, PluginRequest};

/// Reads a command: a string runs through the shell, a table is an argv.
pub(crate) fn command_spec(value: Value, what: &str) -> mlua::Result<CommandSpec> {
    match value {
        Value::String(s) => Ok(CommandSpec::Shell(s.to_str()?.to_owned())),
        Value::Table(t) => {
            let argv: Vec<String> = t.sequence_values::<String>().collect::<Result<_, _>>()?;
            if argv.is_empty() {
                return Err(mlua::Error::RuntimeError(format!("{what} is empty")));
            }
            Ok(CommandSpec::Argv(argv))
        }
        _ => Err(mlua::Error::RuntimeError(format!(
            "{what} must be a string or a table of strings"
        ))),
    }
}

/// Reads one path, or an array of them.
pub(crate) fn path_list(value: Value, what: &str) -> mlua::Result<Vec<String>> {
    match value {
        Value::String(s) => Ok(vec![s.to_str()?.to_owned()]),
        Value::Table(t) => t.sequence_values::<String>().collect(),
        other => Err(mlua::Error::RuntimeError(format!(
            "{what} takes a path or a table of paths, not {}",
            other.type_name()
        ))),
    }
}

/// Coerces a config value a plugin passed to the string `:set` parses.
fn value_text(value: Value) -> mlua::Result<String> {
    match value {
        Value::String(s) => Ok(s.to_str()?.to_owned()),
        Value::Integer(i) => Ok(i.to_string()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Boolean(b) => Ok(b.to_string()),
        other => Err(mlua::Error::RuntimeError(format!(
            "a config value must be a string, number or boolean, not {}",
            other.type_name()
        ))),
    }
}

pub(crate) fn install_writes(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    // The simple ones: one argument, one request.
    trail.set(
        "select",
        lua.create_function(|lua, target: String| push(lua, PluginRequest::Select(target)))?,
    )?;
    trail.set(
        "move",
        lua.create_function(|lua, n: i64| push(lua, PluginRequest::Move(n)))?,
    )?;
    trail.set(
        "go_parent",
        lua.create_function(|lua, ()| push(lua, PluginRequest::GoParent))?,
    )?;
    trail.set(
        "back",
        lua.create_function(|lua, ()| push(lua, PluginRequest::Back))?,
    )?;
    trail.set(
        "forward",
        lua.create_function(|lua, ()| push(lua, PluginRequest::Forward))?,
    )?;
    trail.set(
        "refresh",
        lua.create_function(|lua, ()| push(lua, PluginRequest::Refresh))?,
    )?;
    trail.set(
        "set_hidden",
        lua.create_function(|lua, show: bool| push(lua, PluginRequest::SetHidden(show)))?,
    )?;
    trail.set(
        "yank",
        lua.create_function(|lua, text: String| push(lua, PluginRequest::Yank(text)))?,
    )?;
    trail.set(
        "command",
        lua.create_function(|lua, line: String| {
            let line = line.trim().trim_start_matches(':').to_owned();
            push(lua, PluginRequest::Command(line))
        })?,
    )?;
    trail.set(
        "notify",
        lua.create_function(|lua, msg: String| push(lua, PluginRequest::Notify(msg)))?,
    )?;
    trail.set(
        "error",
        lua.create_function(|lua, msg: String| push(lua, PluginRequest::Error(msg)))?,
    )?;
    trail.set(
        "set_status",
        lua.create_function(|lua, text: Option<String>| {
            let text = text.filter(|t| !t.trim().is_empty());
            push(lua, PluginRequest::SetStatus(text))
        })?,
    )?;

    trail.set(
        "set_title",
        lua.create_function(|lua, text: Option<String>| {
            let text = text.filter(|t| !t.trim().is_empty());
            push(lua, PluginRequest::SetTitle(text))
        })?,
    )?;
    trail.set(
        "set_summary",
        lua.create_function(|lua, (text, opts): (Option<String>, Option<Table>)| {
            let warning: Option<bool> = match opts {
                Some(opts) => opts.get("warning")?,
                None => None,
            };
            let request = PluginRequest::SetSummary {
                text: text.filter(|t| !t.trim().is_empty()),
                warning: warning.unwrap_or(false),
            };
            push(lua, request)
        })?,
    )?;

    trail.set(
        "mark",
        lua.create_function(|lua, paths: Value| {
            push(lua, PluginRequest::Mark(path_list(paths, "mark")?))
        })?,
    )?;
    trail.set(
        "unmark",
        lua.create_function(|lua, paths: Value| {
            push(lua, PluginRequest::Unmark(path_list(paths, "unmark")?))
        })?,
    )?;
    trail.set(
        "marks_used",
        lua.create_function(|lua, paths: Value| {
            let paths = path_list(paths, "marks_used")?;
            push(lua, PluginRequest::MarksUsed(paths))
        })?,
    )?;
    trail.set(
        "clear_marks",
        lua.create_function(|lua, ()| push(lua, PluginRequest::ClearMarks))?,
    )?;
    trail.set(
        "rename",
        lua.create_function(|lua, (path, new_name): (String, String)| {
            push(lua, PluginRequest::Rename { path, new_name })
        })?,
    )?;

    // The ones with structure, validated here so a mistake is an error at the
    // call site rather than a silent no-op later.
    trail.set(
        "set_sort",
        lua.create_function(|lua, spec: Table| {
            let by: Option<String> = spec.get("by")?;
            if let Some(by) = &by {
                if crate::app::sort::SortBy::parse(by).is_none() {
                    return Err(mlua::Error::RuntimeError(format!(
                        "set_sort: '{by}' {}",
                        crate::app::sort::SORT_BY_REASON
                    )));
                }
            }
            push(
                lua,
                PluginRequest::SetSort {
                    by,
                    reverse: spec.get("reverse")?,
                    dirs_first: spec.get("dirs_first")?,
                },
            )
        })?,
    )?;
    trail.set(
        "set_config",
        lua.create_function(|lua, (key, value, opts): (String, Value, Option<Table>)| {
            let value = value_text(value)?;
            let save: Option<bool> = match opts {
                Some(opts) => opts.get("save")?,
                None => None,
            };
            let save = save.unwrap_or(false);
            push(lua, PluginRequest::SetConfig { key, value, save })
        })?,
    )?;
    trail.set(
        "run",
        lua.create_function(|lua, (cmd, opts): (Value, Option<Table>)| {
            let cmd = command_spec(cmd, "run `cmd`")?;
            let opts = match opts {
                Some(opts) => opts,
                None => lua.create_table()?,
            };
            let pause: Option<String> = opts.get("pause")?;
            if let Some(p) = &pause {
                if crate::actions::shell_exec::ShellPause::parse(p).is_none() {
                    return Err(mlua::Error::RuntimeError(format!(
                        "run: pause '{p}' must be always, on_error or never"
                    )));
                }
            }
            let label: Option<String> = opts.get("label")?;
            let on_exit: Option<Function> = opts.get("on_exit")?;
            let request = PluginRequest::Run {
                cmd,
                pause,
                label: label.filter(|l| !l.trim().is_empty()),
                cwd: opts.get("cwd")?,
                on_exit: on_exit.map(|f| callback(lua, f)).transpose()?,
            };
            push(lua, request)
        })?,
    )?;
    trail.set(
        "spawn",
        lua.create_function(|lua, spec: Table| {
            let cmd = command_spec(spec.get("cmd")?, "spawn `cmd`")?;
            let on_exit: Option<Function> = spec.get("on_exit")?;
            let on_output: Option<Function> = spec.get("on_output")?;
            let timeout_ms: Option<u64> = spec.get("timeout_ms")?;
            let wait_on_exit: Option<bool> = spec.get("wait_on_exit")?;
            let id = next_id(lua)?;
            let job = JobSpec {
                id,
                cmd,
                cwd: spec.get("cwd")?,
                title: spec.get("title")?,
                wants_output: on_output.is_some(),
                stdin: spec.get("stdin")?,
                timeout: timeout_ms.map(Duration::from_millis),
                wait_on_exit: wait_on_exit.unwrap_or(false),
            };
            if let Some(f) = on_exit {
                keep_callback(lua, id, f)?;
            }
            if let Some(f) = on_output {
                keep_output(lua, id, f)?;
            }
            push(lua, PluginRequest::Spawn(job))?;
            Ok(id)
        })?,
    )?;
    trail.set(
        "cancel",
        lua.create_function(|lua, id: u64| push(lua, PluginRequest::Cancel(id)))?,
    )?;
    trail.set(
        "progress",
        lua.create_function(|lua, (id, spec): (u64, Table)| {
            let done: Option<f64> = spec.get("done")?;
            let progress = JobProgress {
                done: done.unwrap_or(0.0),
                total: spec.get("total")?,
                text: spec.get("text")?,
            };
            push(lua, PluginRequest::Progress { id, progress })
        })?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_strings_or_argv_tables() {
        let lua = Lua::new();
        let s = lua.create_string("echo hi").unwrap();
        assert_eq!(
            command_spec(Value::String(s), "x").unwrap(),
            CommandSpec::Shell("echo hi".to_owned())
        );
        let t = lua.create_sequence_from(["jq", "."]).unwrap();
        assert_eq!(
            command_spec(Value::Table(t), "x").unwrap(),
            CommandSpec::Argv(vec!["jq".to_owned(), ".".to_owned()])
        );
        let empty = lua.create_table().unwrap();
        assert!(command_spec(Value::Table(empty), "x").is_err());
        assert!(command_spec(Value::Integer(1), "x").is_err());
    }
}
