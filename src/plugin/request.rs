//! What a plugin asks Trail to do.
//!
//! A plugin never mutates `AppState`: the engine lives inside it, so a hook
//! runs while the state is borrowed. Instead every write function in the Lua
//! API pushes a [`PluginRequest`], and [`crate::plugin::host::settle`] applies
//! the queue once the hook has returned and the borrow has ended. See
//! `docs/plugin_api_plan.md` §3.2.

use crate::actions::transfer::TransferKind;
use crate::plugin::jobs::{JobProgress, JobSpec};

/// How a command a plugin runs is spelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandSpec {
    /// A program and its arguments, run directly with no shell in between.
    Argv(Vec<String>),
    /// A command line, run through `[general] shell` exactly as `!` runs one.
    Shell(String),
}

/// Why plugin code was running when it asked for something.
///
/// Decides what a request may do: taking the keyboard, for one, is for a key
/// the user pressed. See `docs/plugin_api_plan.md` §3.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cause {
    /// The plugin file's top level, at startup.
    #[default]
    Load,
    /// A hook fired.
    Event,
    /// The user pressed the plugin's key or typed `:plugin name`.
    Action,
    /// Something the plugin started has finished.
    Callback,
}

/// Who started a copy, a move or a terminal command.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Origin {
    /// The user: a key they pressed or a command they typed.
    #[default]
    User,
    /// A plugin.
    Plugin {
        /// Its name.
        name: String,
        /// The Lua callback waiting for the result, if it gave one.
        callback: Option<u64>,
    },
}

impl Origin {
    /// What a plugin sees as `source`: `user`, or the plugin's name.
    pub fn name(&self) -> &str {
        match self {
            Origin::User => "user",
            Origin::Plugin { name, .. } => name,
        }
    }

    /// The callback waiting for the result, if there is one.
    pub fn callback(&self) -> Option<u64> {
        match self {
            Origin::User => None,
            Origin::Plugin { callback, .. } => *callback,
        }
    }
}

/// What `trail.transfer` is to copy or move, and where to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferPlan {
    /// Entries into one existing directory, under their own names.
    Into {
        /// The entries.
        from: Vec<String>,
        /// The directory.
        to: String,
    },
    /// Each entry to a destination of its own, name included.
    Items(Vec<(String, String)>),
}

/// The shell `trail.term_open` is to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellSpec {
    /// The id it will have, already told to the plugin.
    pub id: u64,
    /// A command line to run in it.
    pub command: Option<String>,
    /// Where it starts; the current directory when `None`.
    pub cwd: Option<String>,
    /// The profile to start it from; the default one when `None`.
    pub profile: Option<String>,
    /// Whether the plugin wants the keyboard to move to it.
    pub focus: bool,
}

/// A request, with who made it and why.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedRequest {
    /// The plugin that asked.
    pub plugin: String,
    /// What its code was running for.
    pub cause: Cause,
    /// What it asked for.
    pub request: PluginRequest,
}

/// One thing a plugin asked for, in the order it asked.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginRequest {
    /// Enter a directory. Relative paths resolve against the current one.
    Navigate {
        /// The directory, or `@bookmark`.
        path: String,
        /// Whether `U` returns from it, as from a `:jump`.
        jump: bool,
    },
    /// Go back to where the newest jump left from, as `U`.
    ReturnFromJump,
    /// Bookmark a directory.
    AddBookmark {
        /// The bookmark's name.
        name: String,
        /// The directory; the current one when `None`.
        path: Option<String>,
    },
    /// Remove the bookmark with this name.
    RemoveBookmark(String),
    /// Move the selection to the entry with this path or file name.
    Select(String),
    /// Move the selection by this many rows; negative moves up.
    Move(i64),
    /// Go to the parent directory.
    GoParent,
    /// Step back through the navigation history.
    Back,
    /// Step forward through the navigation history.
    Forward,
    /// Re-read the listing, keeping the selection.
    Refresh,
    /// Change the active tab's order. `None` keeps the current value.
    SetSort {
        /// Sort key, spelled as `[navigation] sort_by` takes it.
        by: Option<String>,
        /// Whether the order is flipped.
        reverse: Option<bool>,
        /// Whether directories are grouped first.
        dirs_first: Option<bool>,
    },
    /// Show or hide hidden entries.
    SetHidden(bool),
    /// Put text on the clipboard.
    Yank(String),
    /// Change a setting for this session. Unlike `:set`, not remembered for
    /// `:config write`: that saves what the user changed.
    SetConfig {
        /// The key, spelled as `:set` takes it.
        key: String,
        /// The value, spelled as `:set` takes it.
        value: String,
        /// Whether to write it into the user's config file as well.
        save: bool,
    },
    /// Mark entries, by path.
    Mark(Vec<String>),
    /// Unmark entries, by path.
    Unmark(Vec<String>),
    /// Unmark everything.
    ClearMarks,
    /// Count marks as used, for the exit summary.
    MarksUsed(Vec<String>),
    /// Rename one entry within its directory.
    Rename {
        /// The entry.
        path: String,
        /// Its new name, not a path.
        new_name: String,
    },
    /// Run a Trail command line, as if typed after `:`.
    Command(String),
    /// Open a tab, at this path or at the current directory.
    OpenTab(Option<String>),
    /// Switch to this tab, counted from 1.
    SwitchTab(usize),
    /// Close this tab, counted from 1, or the active one.
    CloseTab(Option<usize>),
    /// Suspend Trail and run a command in the terminal.
    Run {
        /// What to run.
        cmd: CommandSpec,
        /// A `[general] shell_pause` value overriding the configured one.
        pause: Option<String>,
        /// What to show it as. Without one it reports only a failure.
        label: Option<String>,
        /// Working directory; the current directory when `None`.
        cwd: Option<String>,
        /// The callback to give the result to.
        on_exit: Option<u64>,
    },
    /// Copy or move entries in the background.
    Transfer {
        /// Copy or move.
        kind: TransferKind,
        /// What goes where.
        plan: TransferPlan,
        /// The callback to give the result to.
        on_done: Option<u64>,
    },
    /// Run a command in the background.
    Spawn(JobSpec),
    /// Stop a background command the plugin started.
    Cancel(u64),
    /// Say how far a background command has got.
    Progress {
        /// The job.
        id: u64,
        /// How far it has got.
        progress: JobProgress,
    },
    /// Start a new terminal panel shell.
    TermOpen(ShellSpec),
    /// Show the terminal panel, with the keyboard in it or not.
    TermShow {
        /// Whether the keyboard moves to the shell.
        focus: bool,
    },
    /// Hide the terminal panel.
    TermHide,
    /// Close the shell with this id, if the plugin opened it.
    TermClose(u64),
    /// Show a notice.
    Notify(String),
    /// Show an error.
    Error(String),
    /// Set or clear the plugin's segment of the status bar.
    SetStatus(Option<String>),
    /// Set or clear what the plugin adds to the terminal's title.
    SetTitle(Option<String>),
    /// Set or clear the plugin's line in the exit summary.
    SetSummary {
        /// The line, without the plugin's name.
        text: Option<String>,
        /// Whether it is a warning.
        warning: bool,
    },
}

/// What a finished job reports back to its `on_exit` callback.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobResult {
    /// Whether the command ran and exited with status zero.
    pub ok: bool,
    /// The exit code, or `None` when the process was killed by a signal or
    /// could not be started at all.
    pub code: Option<i32>,
    /// Everything the command wrote to stdout, lossily decoded as UTF-8.
    pub stdout: String,
    /// Everything it wrote to stderr — or, when it could not be started, why.
    pub stderr: String,
    /// Whether either stream was longer than Trail keeps.
    pub truncated: bool,
    /// Whether the plugin stopped it.
    pub cancelled: bool,
    /// Whether it was stopped for running past its time limit.
    pub timed_out: bool,
    /// How many lines never reached `on_output`, because it fell behind.
    pub dropped_lines: usize,
}
