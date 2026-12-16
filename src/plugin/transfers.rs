//! `trail.transfer`: copies and moves a plugin asks for.
//!
//! They run through [`crate::actions::transfer`] like `:cp` and `:mv`, so they
//! have the same background worker, progress bar and promise: nothing is ever
//! overwritten. A request that cannot start still ends in a report, so the
//! plugin's `on_done` is called either way. See `docs/plugin_api_plan.md` §4.10.

use std::path::PathBuf;

use mlua::{Function, Lua, Table, Value};

use crate::actions::transfer::{self, TransferItem, TransferKind, TransferReport};
use crate::app::state::AppState;
use crate::plugin::api::{callback, push};
use crate::plugin::places::locate;
use crate::plugin::request::{Origin, PluginRequest, TransferPlan};
use crate::plugin::writes::path_list;

fn error(message: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(message.into())
}

/// Adds `trail.transfer`.
pub(crate) fn install(lua: &Lua, trail: &Table) -> mlua::Result<()> {
    trail.set(
        "transfer",
        lua.create_function(|lua, spec: Table| {
            let kind = match spec.get::<_, Option<String>>("kind")?.as_deref() {
                Some("copy") => TransferKind::Copy,
                Some("move") => TransferKind::Move,
                _ => return Err(error("transfer: `kind` must be \"copy\" or \"move\"")),
            };
            let plan = read_plan(&spec)?;
            let on_done: Option<Function> = spec.get("on_done")?;
            let on_done = on_done.map(|f| callback(lua, f)).transpose()?;
            push(
                lua,
                PluginRequest::Transfer {
                    kind,
                    plan,
                    on_done,
                },
            )
        })?,
    )
}

/// Reads what goes where: `from` and `to`, or `items`.
fn read_plan(spec: &Table) -> mlua::Result<TransferPlan> {
    let from: Value = spec.get("from")?;
    let to: Option<String> = spec.get("to")?;
    let items: Option<Vec<Table>> = spec.get("items")?;
    match (from, to, items) {
        (Value::Nil, None, Some(items)) => {
            if items.is_empty() {
                return Err(error("transfer: `items` is empty"));
            }
            let pairs = items
                .iter()
                .map(|item| Ok((item.get("from")?, item.get("to")?)))
                .collect::<mlua::Result<_>>()?;
            Ok(TransferPlan::Items(pairs))
        }
        (Value::Nil, ..) | (_, None, _) | (_, _, Some(_)) => {
            Err(error("transfer needs `from` and `to`, or `items`"))
        }
        (from, Some(to), None) => {
            let from = path_list(from, "transfer `from`")?;
            if from.is_empty() {
                return Err(error("transfer: `from` is empty"));
            }
            Ok(TransferPlan::Into { from, to })
        }
    }
}

/// Starts the copy or move `plan` describes.
pub(crate) fn start(
    state: &mut AppState,
    plugin: &str,
    kind: TransferKind,
    plan: TransferPlan,
    on_done: Option<u64>,
) {
    let label = format!("plugin {plugin}");
    let origin = Origin::Plugin {
        name: plugin.to_owned(),
        callback: on_done,
    };
    match resolve_plan(state, &plan) {
        Ok(items) => {
            state
                .stats
                .mark_used(items.iter().map(|item| item.source.clone()));
            transfer::start(state, kind, &label, origin, items);
        }
        Err(reason) => {
            let sources: Vec<String> = match plan {
                TransferPlan::Into { from, .. } => from,
                TransferPlan::Items(pairs) => pairs.into_iter().map(|(from, _)| from).collect(),
            };
            let report = TransferReport {
                id: state.transfers.reserve_id(),
                kind,
                label,
                origin,
                done: Vec::new(),
                skipped: Vec::new(),
                vanished: Vec::new(),
                failed: sources
                    .into_iter()
                    .map(|source| (PathBuf::from(source), reason.clone()))
                    .collect(),
            };
            transfer::finish(state, report);
        }
    }
}

/// The plan with every path absolute, or why it cannot be carried out.
fn resolve_plan(state: &AppState, plan: &TransferPlan) -> Result<Vec<TransferItem>, String> {
    match plan {
        TransferPlan::Into { from, to } => {
            let dir = locate(state, to)?;
            if !dir.is_dir() {
                return Err(format!("'{to}' is not a directory"));
            }
            from.iter()
                .map(|source| {
                    let source = locate(state, source)?;
                    let dest = dir.join(source.file_name().unwrap_or_default());
                    Ok(TransferItem { source, dest })
                })
                .collect()
        }
        TransferPlan::Items(pairs) => pairs
            .iter()
            .map(|(from, to)| {
                Ok(TransferItem {
                    source: locate(state, from)?,
                    dest: locate(state, to)?,
                })
            })
            .collect(),
    }
}
