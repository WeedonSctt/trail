//! What plugins start and hear the end of: copies, commands and background
//! jobs. The basics of the API are in `plugin_api_tests`.

use std::fs;
use std::time::Duration;

use tokio::sync::mpsc;

use trail::actions::run_report::{RunReport, RunResult};
use trail::actions::{self, Action};
use trail::app::state::AppState;
use trail::plugin::bookmarks::BookmarkStore;
use trail::plugin::host;
use trail::workers::{self, WorkerMsg};

use crate::plugin_api_tests::{
    fixture, notice, press, run_action, select, settle, status, with_plugin,
};

/// Ends every command waiting for the terminal with `result`, the way the event
/// loop does, and returns the labels they had.
fn run_commands(
    state: &mut AppState,
    tx: &mpsc::Sender<WorkerMsg>,
    result: &RunResult,
) -> Vec<Option<String>> {
    let mut labels = Vec::new();
    while let Some(command) = host::next_command(state, labels.len()) {
        let Action::RunExternal {
            argv,
            cwd,
            label,
            origin,
            ..
        } = command
        else {
            panic!("not a command: {command:?}");
        };
        let report = RunReport {
            label: label.clone(),
            program: argv[0].clone(),
            result: result.clone(),
            elapsed: Duration::from_secs(2),
        };
        actions::report_run(state, &report, cwd, origin);
        labels.push(label);
        settle(state, tx);
    }
    labels
}

// ── Copies and moves ──────────────────────────────────────────────────────────

#[test]
fn a_transfer_copies_reports_and_never_overwrites() {
    let dir = fixture();
    fs::write(dir.path().join("sub/beta.txt"), "old").unwrap();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
local heard = "nothing"
trail.on_transfer(function(r) heard = r.source .. " " .. r.kind end)
trail.register_action("copy", function()
    trail.transfer{
        kind = "copy", from = { "alpha.txt", "beta.txt" }, to = "sub",
        on_done = function(r)
            trail.set_status(#r.done .. " done, " .. #r.skipped .. " skipped, ok " .. tostring(r.ok))
        end,
    }
end)
trail.register_action("heard", function() return heard end)
"#,
    );
    run_action(&mut state, &tx, "copy", "");
    assert_eq!(
        status(&state).as_deref(),
        Some("1 done, 1 skipped, ok true")
    );
    assert!(dir.path().join("sub/alpha.txt").exists());
    let kept = fs::read_to_string(dir.path().join("sub/beta.txt")).unwrap();
    assert_eq!(kept, "old", "a taken name is never replaced");

    run_action(&mut state, &tx, "heard", "");
    assert_eq!(notice(&state), "test copy");
}

#[test]
fn a_transfer_can_choose_the_new_names() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.register_action("go", function()
    trail.transfer{ kind = "move", items = { { from = "alpha.txt", to = "sub/first.txt" } } }
end)
"#,
    );
    run_action(&mut state, &tx, "go", "");
    assert!(dir.path().join("sub/first.txt").exists());
    assert!(!dir.path().join("alpha.txt").exists());
}

#[test]
fn a_transfer_that_cannot_start_still_answers() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.register_action("copy", function(to)
    trail.transfer{
        kind = "copy", from = "alpha.txt", to = to,
        on_done = function(r) trail.set_status(r.failed[1].reason) end,
    }
end)
"#,
    );
    run_action(&mut state, &tx, "copy", "nowhere");
    assert_eq!(
        status(&state).as_deref(),
        Some("'nowhere' is not a directory")
    );
    run_action(&mut state, &tx, "copy", "@nobody");
    assert_eq!(
        status(&state).as_deref(),
        Some("no bookmark named 'nobody'")
    );
    assert_eq!(
        state.stats.failed_commands, 0,
        "the user typed no command that failed"
    );
}

#[test]
fn the_users_own_copy_is_heard_as_theirs() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"trail.on_transfer(function(r) trail.set_status(r.source) end)"#,
    );
    press(&mut state, &tx, ":cp sub\n");
    assert_eq!(status(&state).as_deref(), Some("user"));
}

#[test]
fn backup_copies_to_the_bookmark_and_skips_what_is_there() {
    let dir = fixture();
    let store_dir = tempfile::tempdir().unwrap();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        include_str!("../../examples/plugins/backup.lua"),
    );
    let mut store = BookmarkStore::open(store_dir.path().join("bookmarks.toml")).unwrap();
    store
        .add("backup".to_owned(), dir.path().join("sub"))
        .unwrap();
    state.bookmark_store = Some(store);

    select(&mut state, "alpha.txt");
    press(&mut state, &tx, "gb");
    assert_eq!(notice(&state), "1 backed up");
    press(&mut state, &tx, "gb");
    assert_eq!(notice(&state), "0 backed up, 1 already there");
}

// ── Commands ──────────────────────────────────────────────────────────────────

#[test]
fn a_labelled_run_is_reported_and_heard() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.on_run(function(r) trail.log(r.label) trail.set_status("heard " .. r.label) end)
trail.register_action("test", function()
    trail.run("cargo test", {
        label = "tests", cwd = "sub",
        on_exit = function(r)
            trail.yank(r.source .. " " .. tostring(r.ok) .. " " .. r.code .. " " .. r.elapsed)
        end,
    })
end)
trail.register_action("last", function()
    local r = trail.last_run()
    return r and r.label or "none"
end)
"#,
    );
    run_action(&mut state, &tx, "last", "");
    assert_eq!(notice(&state), "none");

    run_action(&mut state, &tx, "test", "");
    let Some(Action::RunExternal { cwd, .. }) = &state.pending_external else {
        panic!("nothing to run");
    };
    assert!(cwd.ends_with("sub"), "{cwd:?}");
    let failed = RunResult::Failed { code: Some(3) };
    assert_eq!(
        run_commands(&mut state, &tx, &failed),
        [Some("tests".to_owned())]
    );
    assert_eq!(state.last_yank.as_deref(), Some("test false 3 2.0"));
    assert_eq!(status(&state).as_deref(), Some("heard tests"));
    assert_eq!(
        state.stats.failed_commands, 0,
        "not a command of the user's"
    );

    run_action(&mut state, &tx, "last", "");
    assert_eq!(notice(&state), "tests");
}

#[test]
fn a_run_without_a_label_is_between_trail_and_its_plugin() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.on_run(function() trail.set_status("heard") end)
trail.register_action("edit", function()
    trail.run({ "vim" }, { on_exit = function(r) trail.notify("back from " .. r.program) end })
end)
"#,
    );
    run_action(&mut state, &tx, "edit", "");
    run_commands(&mut state, &tx, &RunResult::Success);
    assert_eq!(notice(&state), "back from vim");
    assert_eq!(status(&state), None);
}

#[test]
fn a_plugin_that_runs_a_command_each_time_one_ends_is_stopped() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
local function again() trail.run("true", { on_exit = again }) end
trail.register_action("loop", again)
"#,
    );
    run_action(&mut state, &tx, "loop", "");
    let ran = run_commands(&mut state, &tx, &RunResult::Success);
    assert_eq!(ran.len(), host::MAX_COMMANDS);
    assert!(
        notice(&state).contains("stopped after"),
        "{}",
        notice(&state)
    );
}

#[test]
fn a_bang_command_works_through_trail_command() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.on_run(function(r) trail.set_status(r.source .. " " .. r.label) end)
trail.register_action("ls", function() trail.command("!ls") end)
"#,
    );
    run_action(&mut state, &tx, "ls", "");
    run_commands(&mut state, &tx, &RunResult::Success);
    assert_eq!(status(&state).as_deref(), Some("test !ls"));

    press(&mut state, &tx, ":!ls\n");
    run_commands(&mut state, &tx, &RunResult::Success);
    assert_eq!(status(&state).as_deref(), Some("user !ls"));
}

#[test]
fn test_status_keeps_the_last_test_result() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        include_str!("../../examples/plugins/test_status.lua"),
    );
    press(&mut state, &tx, ":!cargo test\n");
    run_commands(&mut state, &tx, &RunResult::Failed { code: Some(1) });
    assert_eq!(status(&state).as_deref(), Some("tests FAILED · 2s"));
    press(&mut state, &tx, ":!ls\n");
    run_commands(&mut state, &tx, &RunResult::Success);
    assert_eq!(status(&state).as_deref(), Some("tests FAILED · 2s"));
}

#[test]
fn a_run_in_a_directory_that_is_not_there_is_not_started_elsewhere() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"trail.register_action("go", function() trail.run("ls", { cwd = "@nope" }) end)"#,
    );
    run_action(&mut state, &tx, "go", "");
    assert_eq!(state.pending_external, None);
    assert!(notice(&state).contains("no bookmark"), "{}", notice(&state));
}

// ── Background jobs ───────────────────────────────────────────────────────────

/// Merges worker messages, settling after each, until `done` or half a minute.
async fn drive(
    state: &mut AppState,
    tx: &mpsc::Sender<WorkerMsg>,
    rx: &mut mpsc::Receiver<WorkerMsg>,
    done: impl Fn(&AppState) -> bool,
) {
    while !done(state) {
        let message = tokio::time::timeout(Duration::from_secs(30), rx.recv())
            .await
            .expect("nothing more happened")
            .expect("the channel is open");
        workers::merge(message, state);
        settle(state, tx);
    }
}

#[tokio::test]
async fn a_jobs_output_arrives_and_moves_its_bar() {
    let dir = fixture();
    let (tx, mut rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
local id, seen = nil, {}
trail.register_action("go", function()
    id = trail.spawn{
        cmd = { "sort" }, stdin = "pear\napple\n", title = "sorting",
        on_output = function(lines)
            for _, line in ipairs(lines) do table.insert(seen, line) end
            trail.progress(id, { done = #seen, total = 4, text = "lines" })
        end,
        on_exit = function(r) trail.set_status(table.concat(seen, "") .. " " .. r.dropped_lines) end,
    }
end)
trail.register_action("jobs", function()
    local jobs = trail.jobs()
    return #jobs .. " " .. (jobs[1] and jobs[1].title or "")
end)
"#,
    );
    run_action(&mut state, &tx, "go", "");
    run_action(&mut state, &tx, "jobs", "");
    assert_eq!(notice(&state), "1 sorting");

    let halfway = |state: &AppState| {
        let job = state.plugins.jobs.running().first();
        job.and_then(|job| job.describe(80)).as_deref() == Some("sorting ▕█████░░░░░▏ 50% · lines")
    };
    drive(&mut state, &tx, &mut rx, halfway).await;
    drive(&mut state, &tx, &mut rx, |state| status(state).is_some()).await;
    assert_eq!(status(&state).as_deref(), Some("applepear 0"));
    run_action(&mut state, &tx, "jobs", "");
    assert_eq!(notice(&state), "0 ");
}

#[tokio::test]
async fn a_plugin_can_cancel_its_job() {
    let dir = fixture();
    let (tx, mut rx) = workers::channel();
    let slow = if cfg!(windows) {
        r#"{ "ping", "-n", "60", "127.0.0.1" }"#
    } else {
        r#"{ "sleep", "60" }"#
    };
    let source = format!(
        r#"
local id
trail.register_action("go", function()
    id = trail.spawn{{ cmd = {slow}, on_exit = function(r)
        trail.set_status("cancelled " .. tostring(r.cancelled))
    end }}
end)
trail.register_action("stop", function() trail.cancel(id) end)
"#
    );
    let mut state = with_plugin(dir.path(), &source);
    run_action(&mut state, &tx, "go", "");
    run_action(&mut state, &tx, "stop", "");
    drive(&mut state, &tx, &mut rx, |state| status(state).is_some()).await;
    assert_eq!(status(&state).as_deref(), Some("cancelled true"));
    assert!(state.plugins.jobs.running().is_empty());
}

#[tokio::test]
async fn a_job_that_cannot_start_still_answers() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.register_action("go", function()
    trail.spawn{ cmd = "echo hi", cwd = "@nobody", on_exit = function(r)
        trail.set_status(tostring(r.ok) .. " " .. r.stderr)
    end }
end)
"#,
    );
    run_action(&mut state, &tx, "go", "");
    assert_eq!(
        status(&state).as_deref(),
        Some("false no bookmark named 'nobody'")
    );
}
