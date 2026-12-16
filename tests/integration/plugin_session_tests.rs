//! Plugins and the rest of the session: bookmarks, jumps, tabs, settings, the
//! terminal panel, and what is left behind at exit. The basics of the API are
//! in `plugin_api_tests`.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;

use trail::app::state::AppState;
use trail::plugin::bookmarks::BookmarkStore;
use trail::plugin::PluginEngine;
use trail::workers::{self, WorkerMsg};

use crate::plugin_api_tests::{
    fixture, fs_change, key, notice, press, run_action, settle, status, with_plugin,
};

/// Gives `state` bookmarks kept in `dir`.
fn with_bookmarks(state: &mut AppState, dir: &Path, marks: &[(&str, &Path)]) {
    let mut store = BookmarkStore::open(dir.join("bookmarks.toml")).unwrap();
    for (name, path) in marks {
        store.add((*name).to_owned(), path.to_path_buf()).unwrap();
    }
    state.bookmark_store = Some(store);
}

// ── Bookmarks and jumps ───────────────────────────────────────────────────────

#[test]
fn bookmarks_are_listed_added_resolved_and_removed() {
    let dir = fixture();
    let data = tempfile::tempdir().unwrap();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.register_action("add", function() trail.add_bookmark("s", "sub") end)
trail.register_action("bad", function() trail.add_bookmark("a/b") end)
trail.register_action("remove", function(name) trail.remove_bookmark(name) end)
trail.register_action("list", function()
    local names = {}
    for _, b in ipairs(trail.bookmarks()) do table.insert(names, b.name) end
    return #names .. ":" .. table.concat(names, ",")
end)
trail.register_action("resolve", function(path)
    local found, why = trail.resolve(path)
    return found and found:match("[^/\\]+$") or why
end)
"#,
    );
    with_bookmarks(&mut state, data.path(), &[("here", dir.path())]);

    run_action(&mut state, &tx, "add", "");
    run_action(&mut state, &tx, "list", "");
    assert_eq!(notice(&state), "2:here,s");
    run_action(&mut state, &tx, "resolve", "@s/deeper");
    assert_eq!(notice(&state), "deeper");
    run_action(&mut state, &tx, "resolve", "@nobody");
    assert_eq!(notice(&state), "no bookmark named 'nobody'");
    run_action(&mut state, &tx, "bad", "");
    assert!(notice(&state).contains("cannot be"), "{}", notice(&state));

    run_action(&mut state, &tx, "remove", "here");
    run_action(&mut state, &tx, "list", "");
    assert_eq!(notice(&state), "1:s");
    run_action(&mut state, &tx, "remove", "here");
    assert!(notice(&state).contains("no bookmark"), "{}", notice(&state));
}

#[test]
fn only_a_jump_is_returned_from() {
    let dir = fixture();
    let data = tempfile::tempdir().unwrap();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.register_action("go", function(to) trail.navigate(to) end)
trail.register_action("jump", function(to) trail.navigate(to, { jump = true }) end)
trail.register_action("home", function() trail.return_from_jump() end)
trail.register_action("from", function()
    local h = trail.history()
    return tostring(h.can_back) .. " " .. tostring(h.jump_from ~= nil)
end)
"#,
    );
    let start = state.cwd.clone();
    let sub = dir.path().join("sub");
    with_bookmarks(&mut state, data.path(), &[("s", &sub)]);

    run_action(&mut state, &tx, "go", "@s");
    assert!(state.cwd.ends_with("sub"));
    run_action(&mut state, &tx, "from", "");
    assert_eq!(notice(&state), "true false");

    run_action(&mut state, &tx, "go", "..");
    run_action(&mut state, &tx, "jump", "@s");
    run_action(&mut state, &tx, "from", "");
    assert_eq!(notice(&state), "true true");
    run_action(&mut state, &tx, "home", "");
    assert_eq!(state.cwd, start);
}

// ── Tabs ──────────────────────────────────────────────────────────────────────

#[test]
fn tabs_are_listed_switched_and_closed_by_number() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
local changes = 0
trail.on_tab_change(function(tabs) changes = changes + 1 end)
trail.register_action("open", function(path) trail.open_tab(path) end)
trail.register_action("switch", function(n) trail.switch_tab(tonumber(n)) end)
trail.register_action("close", function(n) trail.close_tab(tonumber(n)) end)
trail.register_action("show", function()
    local t, names = trail.tabs(), {}
    for _, tab in ipairs(t.list) do
        table.insert(names, (tab.active and "*" or "") .. tab.path:match("[^/\\]+$"))
    end
    return changes .. " " .. table.concat(names, " ")
end)
"#,
    );
    settle(&mut state, &tx);
    let start = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();

    run_action(&mut state, &tx, "open", "sub");
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), format!("1 {start} *sub"));
    run_action(&mut state, &tx, "switch", "1");
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), format!("2 *{start} sub"));

    run_action(&mut state, &tx, "switch", "2");
    run_action(&mut state, &tx, "close", "1");
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), "4 *sub", "the active tab stays active");
    assert!(state.cwd.ends_with("sub"));

    run_action(&mut state, &tx, "switch", "5");
    assert!(notice(&state).contains("no tab 5"), "{}", notice(&state));
}

#[test]
fn project_tabs_opens_each_bookmark_once() {
    let dir = fixture();
    let data = tempfile::tempdir().unwrap();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        include_str!("../../examples/plugins/project_tabs.lua"),
    );
    let here = state.cwd.clone();
    let sub = here.join("sub");
    with_bookmarks(&mut state, data.path(), &[("here", &here), ("s", &sub)]);
    press(&mut state, &tx, "gt");
    assert_eq!(state.tab_manager.len(), 2);
    assert_eq!(notice(&state), "1 tabs opened");
    press(&mut state, &tx, "gt");
    assert_eq!(state.tab_manager.len(), 2);
    assert_eq!(notice(&state), "nothing new to open");
}

// ── Settings ──────────────────────────────────────────────────────────────────

#[test]
fn a_setting_is_saved_only_with_the_users_key() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
local save = { save = true }
trail.on_enter_dir(function() trail.set_config("sort_by", "time", save) end)
trail.register_action("save", function() trail.set_config("sort_by", "size", save) end)
"#,
    );
    let file = dir.path().join("trail.toml");
    fs::write(&file, "# mine\n[navigation]\nsort_by = \"name\"\n").unwrap();
    state.settings.file = Some(file.clone());

    settle(&mut state, &tx);
    assert!(notice(&state).contains("needs a key"), "{}", notice(&state));
    assert!(fs::read_to_string(&file).unwrap().contains("\"name\""));

    press(&mut state, &tx, ":set show_version true\n");
    run_action(&mut state, &tx, "save", "");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("# mine") && text.contains("\"size\""),
        "{text}"
    );
    assert!(
        !text.contains("show_version"),
        "that one is the user's: {text}"
    );
    assert_eq!(state.settings.changes().len(), 1);
    assert!(
        notice(&state).contains("plugin test saved navigation.sort_by = size"),
        "{}",
        notice(&state)
    );
}

/// A state with one plugin, `opt`, whose config file is `<options>/opt.toml`.
fn with_options(dir: &Path, options: &Path, source: &str) -> Result<AppState, String> {
    let mut state = AppState::new(dir.to_owned()).unwrap();
    let mut engine = PluginEngine::new().unwrap();
    engine.set_options_dir(options.to_owned());
    engine
        .load_plugin_str("opt", source)
        .map_err(|e| e.to_string())?;
    state.plugin_engine = Some(engine);
    Ok(state)
}

const OPTIONS: &str = r#"
local options = trail.options{ remote = "drive:", level = 5, list = {}, net = { port = 80 } }
trail.register_action("show", function()
    return options.remote .. " " .. options.level .. " " .. #options.list .. " " .. options.net.port
end)
trail.register_action("save", function()
    trail.save_options{ level = 9, list = { "a", "b" }, net = { port = 81 } }
end)
"#;

#[test]
fn a_plugins_own_settings_are_read_over_its_defaults_and_saved() {
    let dir = fixture();
    let options = dir.path().join("plugins");
    let file = options.join("opt.toml");
    let (tx, _rx) = workers::channel();

    let mut state = with_options(dir.path(), &options, OPTIONS).unwrap();
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), "drive: 5 0 80");
    assert!(
        !file.exists(),
        "nothing is written until something is saved"
    );

    fs::create_dir(&options).unwrap();
    fs::write(
        &file,
        "# where to\nremote = \"photos:\" # note\n\n# how hard\nlevel = 3 # low\n",
    )
    .unwrap();
    let mut state = with_options(dir.path(), &options, OPTIONS).unwrap();
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), "photos: 3 0 80");
    run_action(&mut state, &tx, "save", "");
    let text = fs::read_to_string(&file).unwrap();
    for kept in [
        "# where to",
        "\"photos:\" # note",
        "# how hard",
        "level = 9 # low",
    ] {
        assert!(text.contains(kept), "{kept} is missing: {text}");
    }

    let mut state = with_options(dir.path(), &options, OPTIONS).unwrap();
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), "photos: 9 2 81");
}

#[test]
fn mistakes_in_a_plugins_settings_are_said() {
    let dir = fixture();
    let options = dir.path().join("plugins");
    fs::create_dir(&options).unwrap();
    let file = options.join("opt.toml");
    let (tx, _rx) = workers::channel();

    fs::write(&file, "levle = 1\nremote = 7\n[net]\nprot = 1\n").unwrap();
    let mut state = with_options(dir.path(), &options, OPTIONS).unwrap();
    settle(&mut state, &tx);
    let said = notice(&state);
    for problem in [
        "unknown key `levle`",
        "`remote` should be a string",
        "`net.prot`",
    ] {
        assert!(said.contains(problem), "{problem}: {said}");
    }
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), "drive: 5 0 80");

    fs::write(&file, "remote = \"x\"\nlevel = = 2\n").unwrap();
    let error = with_options(dir.path(), &options, OPTIONS).unwrap_err();
    assert!(
        error.contains("opt.toml") && error.contains("line 2"),
        "{error}"
    );
}

// ── Terminal panel ────────────────────────────────────────────────────────────

/// A state whose panel shells are `cmd.exe` or `/bin/sh`, with one plugin.
fn with_panel(dir: &Path, source: &str) -> (AppState, mpsc::Sender<WorkerMsg>) {
    let mut state = with_plugin(dir, source);
    let command: &[&str] = if cfg!(windows) {
        &["cmd.exe", "/Q"]
    } else {
        &["/bin/sh"]
    };
    state.config.terminal.profile = vec![trail::config::TerminalProfile {
        name: "sh".to_owned(),
        command: command.iter().map(|s| (*s).to_owned()).collect(),
    }];
    let (tx, rx) = workers::channel();
    // Leaked so that the shells' threads can go on reporting.
    std::mem::forget(rx);
    state.terminal.attach(tx.clone());
    (state, tx)
}

const PANEL: &str = r#"
local id
trail.on_fs_change(function() trail.term_open{ focus = true } end)
trail.register_action("open", function(command)
    id = trail.term_open{ command = command, cwd = "sub", focus = false }
end)
trail.register_action("focus", function() trail.term_show{ focus = true } end)
trail.register_action("close", function() trail.term_close(id) end)
trail.register_action("close_first", function()
    trail.term_close(trail.terminal().shells[1].id)
end)
trail.register_action("show", function()
    local t = trail.terminal()
    local first = t.shells[1]
    return #t.shells .. " " .. tostring(t.focused) .. " " .. (first and first.plugin or "user")
        .. " " .. tostring(first and first.id == id)
end)
"#;

#[test]
fn a_plugin_runs_a_command_in_a_shell_of_its_own() {
    let dir = fixture();
    let (mut state, tx) = with_panel(dir.path(), PANEL);
    run_action(&mut state, &tx, "open", "echo made> here.txt");
    run_action(&mut state, &tx, "show", "");
    assert_eq!(notice(&state), "1 false test true");

    let made = dir.path().join("sub/here.txt");
    let started = Instant::now();
    while !made.exists() {
        assert!(started.elapsed().as_secs() < 30, "the command never ran");
        std::thread::sleep(Duration::from_millis(50));
    }
    state.config.terminal.confirm_close = "never".to_owned();
    run_action(&mut state, &tx, "close", "");
    assert!(state.terminal.sessions().is_empty());
}

#[test]
fn a_command_with_a_line_break_in_it_is_refused() {
    let dir = fixture();
    let (mut state, tx) = with_panel(dir.path(), PANEL);
    run_action(&mut state, &tx, "open", "echo one\recho two");
    assert!(notice(&state).contains("one line"), "{}", notice(&state));
    assert!(state.terminal.sessions().is_empty());
}

#[test]
fn only_the_users_key_moves_the_keyboard_to_a_shell() {
    let dir = fixture();
    let (mut state, tx) = with_panel(dir.path(), PANEL);
    fs_change(&mut state, &tx);
    assert_eq!(state.terminal.sessions().len(), 1);
    assert!(!state.terminal.shell_focused(), "asked for from a hook");

    run_action(&mut state, &tx, "focus", "");
    assert!(state.terminal.shell_focused());
    fs_change(&mut state, &tx);
    assert_eq!(state.terminal.sessions().len(), 1, "the user is typing");
    assert!(notice(&state).contains("typed in"), "{}", notice(&state));
    state.terminal.close_active();
}

#[test]
fn a_plugin_closes_only_its_own_shells() {
    let dir = fixture();
    let (mut state, tx) = with_panel(dir.path(), PANEL);
    let config = state.config.terminal.clone();
    state.terminal.new_shell(&config, None, dir.path()).unwrap();
    state.terminal.release_keyboard();
    run_action(&mut state, &tx, "close_first", "");
    assert!(
        notice(&state).contains("only the plugin"),
        "{}",
        notice(&state)
    );
    assert_eq!(state.terminal.sessions().len(), 1);

    // Its own, with a question to answer first.
    run_action(&mut state, &tx, "open", "");
    state.config.terminal.confirm_close = "always".to_owned();
    run_action(&mut state, &tx, "close", "");
    assert!(state.terminal.pending().is_some());
    trail::terminal::handle_key(&mut state, &key('y'));
    assert_eq!(state.terminal.sessions().len(), 1);
    assert_eq!(state.terminal.sessions()[0].owner(), None);
    state.terminal.close_active();
}

#[test]
fn the_panel_is_heard() {
    let dir = fixture();
    let (mut state, tx) = with_panel(
        dir.path(),
        r#"
trail.on_terminal(function(t)
    trail.set_status(tostring(t.visible) .. " " .. tostring(t.focused) .. " " .. #t.shells)
end)
"#,
    );
    settle(&mut state, &tx);
    assert_eq!(
        status(&state),
        None,
        "the panel Trail starts with is no news"
    );
    let config = state.config.terminal.clone();
    state.terminal.new_shell(&config, None, dir.path()).unwrap();
    settle(&mut state, &tx);
    assert_eq!(status(&state).as_deref(), Some("true true 1"));
    state.terminal.close_active();
    settle(&mut state, &tx);
    assert_eq!(status(&state).as_deref(), Some("false false 0"));
}

// ── Leaving a trace ───────────────────────────────────────────────────────────

#[test]
fn plugins_add_to_the_title_and_the_exit_summary() {
    let dir = fixture();
    let (tx, _rx) = workers::channel();
    let mut state = with_plugin(
        dir.path(),
        r#"
trail.register_action("go", function()
    trail.set_title("2 uploads")
    trail.set_summary("2 uploaded")
end)
trail.register_action("done", function() trail.set_title(nil) end)
trail.on_quit(function(quit)
    trail.set_summary("cancelled " .. tostring(quit.cancelled) .. " in " ..
        trail.cwd().path:match("[^/\\]+$"), { warning = true })
    trail.navigate("sub")
end)
"#,
    );
    run_action(&mut state, &tx, "go", "");
    assert_eq!(state.plugins.title_suffix(), " · 2 uploads");
    assert_eq!(state.plugins.summaries().next().unwrap().text, "2 uploaded");
    run_action(&mut state, &tx, "done", "");
    assert_eq!(state.plugins.title_suffix(), "");

    let before = state.cwd.clone();
    trail::plugin::host::quit(&mut state, true);
    assert_eq!(state.cwd, before, "there is no session left to change");
    let report = trail::summary::SessionReport::from_state(&state, true, false);
    assert_eq!(report.plugins.len(), 1);
    assert!(report.plugins[0].warning);
    let name = before.file_name().unwrap().to_string_lossy();
    assert_eq!(report.plugins[0].text, format!("cancelled true in {name}"));
}
