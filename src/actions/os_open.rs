//! Opening an entry with the operating system's handler (`o`).
//!
//! The handler (`cmd /C start` on Windows, `open` on macOS, `xdg-open`
//! elsewhere) opens its own window and draws nothing in the terminal, so Trail
//! keeps the screen: the handler runs on the blocking pool with no terminal
//! attached, and its result comes back as [`WorkerMsg::Opened`]. Handing the
//! terminal over, as a `!` command does, flashed the shell's screen for nothing
//! (`docs/upcoming_features.md` §2.41).
//!
//! The one exception is Linux and the other Unixes without a desktop session,
//! over SSH for instance: there `xdg-open` may fall back to a program that runs
//! in the terminal, which needs it handed over as before.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use tokio::sync::mpsc::Sender;

use crate::actions::run_report::{RunReport, RunResult};
use crate::plugin::request::Origin;
use crate::workers::WorkerMsg;

/// The command that opens `path` with the operating system's handler.
pub fn handler_argv(path: &Path) -> Vec<String> {
    let path = path.display().to_string();
    if cfg!(windows) {
        // `start` takes its first quoted argument as a window title, hence "".
        vec![
            "cmd.exe".to_owned(),
            "/C".to_owned(),
            "start".to_owned(),
            String::new(),
            path,
        ]
    } else if cfg!(target_os = "macos") {
        vec!["open".to_owned(), path]
    } else {
        vec!["xdg-open".to_owned(), path]
    }
}

/// Whether the handler can run without the terminal: always on Windows and
/// macOS, and elsewhere only in a desktop session (`DISPLAY` or
/// `WAYLAND_DISPLAY` set), where `xdg-open` opens a window of its own.
pub fn runs_in_background() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    background_for(
        cfg!(any(windows, target_os = "macos")),
        set("DISPLAY") || set("WAYLAND_DISPLAY"),
    )
}

/// [`runs_in_background`]'s rule, with the platform and environment passed in.
fn background_for(windows_or_macos: bool, desktop_session: bool) -> bool {
    windows_or_macos || desktop_session
}

/// Runs `argv` in `cwd` on the blocking pool, with no terminal attached, and
/// sends the outcome for `path` back as [`WorkerMsg::Opened`], with `origin`
/// to say who asked. Without a runtime (tests), nothing runs.
pub fn spawn(
    argv: Vec<String>,
    cwd: PathBuf,
    path: PathBuf,
    origin: Origin,
    tx: Sender<WorkerMsg>,
) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    runtime.spawn_blocking(move || {
        let report = run(&argv, &cwd);
        let _ = tx.blocking_send(WorkerMsg::Opened {
            path,
            cwd,
            origin,
            report,
        });
    });
}

/// Runs the handler to its exit. Blocking, but the handlers return as soon as
/// the file is handed to its program.
fn run(argv: &[String], cwd: &Path) -> RunReport {
    let started = Instant::now();
    let program = argv.first().cloned().unwrap_or_default();
    let result = match argv.split_first() {
        None => RunResult::CouldNotRun("nothing to run".to_owned()),
        Some((first, rest)) => {
            let mut command = Command::new(first);
            command
                .args(rest)
                .current_dir(cwd)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            no_console(&mut command);
            match command.status() {
                Ok(status) if status.success() => RunResult::Success,
                Ok(status) => RunResult::Failed {
                    code: status.code(),
                },
                Err(e) => RunResult::CouldNotRun(e.to_string()),
            }
        }
    };
    RunReport {
        label: None,
        program,
        result,
        elapsed: started.elapsed(),
    }
}

/// On Windows, starts `cmd.exe` without a console of its own, so it neither
/// opens a window nor shares Trail's.
#[cfg(windows)]
fn no_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_console(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handler_names_the_path_last() {
        let argv = handler_argv(Path::new("notes.txt"));
        assert_eq!(argv.last().map(String::as_str), Some("notes.txt"));
        if cfg!(windows) {
            assert_eq!(argv[..4], ["cmd.exe", "/C", "start", ""]);
        }
    }

    #[test]
    fn only_a_unix_without_a_desktop_hands_the_terminal_over() {
        assert!(background_for(true, false));
        assert!(background_for(false, true));
        assert!(!background_for(false, false));
    }

    #[test]
    fn a_handler_that_cannot_start_says_so() {
        let report = run(
            &["trail-no-such-program-for-this-test".to_owned()],
            Path::new("."),
        );
        assert!(
            matches!(report.result, RunResult::CouldNotRun(_)),
            "{report:?}"
        );
        assert_eq!(report.label, None);
    }
}
