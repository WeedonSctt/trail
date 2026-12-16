//! The tables a plugin is handed when something it cares about has ended: a
//! job, a copy or move, a command.
//!
//! Kept apart from [`crate::plugin::read`], which describes what is true now.
//! Field meanings are documented for plugin authors in `docs/plugin_guide.md`.

use std::path::PathBuf;

use mlua::{Lua, Table};

use crate::actions::run_report::{RunReport, RunResult};
use crate::actions::transfer::{ActiveTransfer, TransferKind, TransferReport};
use crate::pathfmt;
use crate::plugin::read::display_all;
use crate::plugin::request::{JobResult, Origin};

/// A terminal command that has ended, with what its report does not say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedRun {
    /// How it went.
    pub report: RunReport,
    /// Where it ran.
    pub cwd: PathBuf,
    /// Who asked for it.
    pub origin: Origin,
}

fn kind_name(kind: TransferKind) -> &'static str {
    match kind {
        TransferKind::Copy => "copy",
        TransferKind::Move => "move",
    }
}

/// What `on_exit` of a `trail.spawn` job gets.
pub(crate) fn job<'lua>(lua: &'lua Lua, id: u64, result: &JobResult) -> mlua::Result<Table<'lua>> {
    let t = lua.create_table()?;
    t.set("id", id)?;
    t.set("ok", result.ok)?;
    t.set("code", result.code)?;
    t.set("stdout", result.stdout.as_str())?;
    t.set("stderr", result.stderr.as_str())?;
    t.set("truncated", result.truncated)?;
    t.set("cancelled", result.cancelled)?;
    t.set("timed_out", result.timed_out)?;
    t.set("dropped_lines", result.dropped_lines)?;
    Ok(t)
}

/// What `on_done` and `on_transfer` get.
pub(crate) fn transfer<'lua>(lua: &'lua Lua, report: &TransferReport) -> mlua::Result<Table<'lua>> {
    let t = lua.create_table()?;
    t.set("id", report.id)?;
    t.set("kind", kind_name(report.kind))?;
    t.set("source", report.origin.name())?;
    t.set("ok", !report.has_failures())?;
    let done = lua.create_table()?;
    for (from, to) in &report.done {
        let pair = lua.create_table()?;
        pair.set("from", pathfmt::display(from))?;
        pair.set("to", pathfmt::display(to))?;
        done.push(pair)?;
    }
    t.set("done", done)?;
    t.set("skipped", display_all(&report.skipped))?;
    t.set("vanished", display_all(&report.vanished))?;
    let failed = lua.create_table()?;
    for (path, reason) in &report.failed {
        let failure = lua.create_table()?;
        failure.set("path", pathfmt::display(path))?;
        failure.set("reason", reason.as_str())?;
        failed.push(failure)?;
    }
    t.set("failed", failed)?;
    Ok(t)
}

/// One element of `trail.transfers()`.
pub(crate) fn active_transfer<'lua>(
    lua: &'lua Lua,
    active: &ActiveTransfer,
) -> mlua::Result<Table<'lua>> {
    let progress = &active.progress;
    let t = lua.create_table()?;
    t.set("id", active.id)?;
    t.set("kind", kind_name(active.kind))?;
    t.set("source", active.origin.name())?;
    t.set("counting", progress.counting)?;
    t.set("entries_done", progress.entries_done)?;
    t.set("entries_total", progress.entries_total)?;
    t.set("bytes_done", progress.bytes_done)?;
    t.set("bytes_total", progress.bytes_total)?;
    if progress.bytes_total > 0 {
        t.set("percent", progress.percent())?;
    }
    t.set("into", pathfmt::display(&active.into))?;
    Ok(t)
}

/// What `on_exit` of `trail.run`, `on_run` and `trail.last_run()` get.
pub(crate) fn run<'lua>(lua: &'lua Lua, run: &FinishedRun) -> mlua::Result<Table<'lua>> {
    let report = &run.report;
    let t = lua.create_table()?;
    t.set("label", report.label.as_deref())?;
    t.set("program", report.program.as_str())?;
    t.set("source", run.origin.name())?;
    t.set("ok", report.succeeded())?;
    match &report.result {
        RunResult::Success => t.set("code", 0)?,
        RunResult::Failed { code } => t.set("code", *code)?,
        RunResult::CouldNotRun(reason) => t.set("reason", reason.as_str())?,
    }
    t.set("elapsed", report.elapsed.as_secs_f64())?;
    t.set("cwd", pathfmt::display(&run.cwd))?;
    Ok(t)
}
