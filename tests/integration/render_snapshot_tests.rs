//! Render tests for the three-panel layout, using `ratatui::backend::TestBackend`.
//!
//! Each test renders an `AppState` fixture through `ui::render` and asserts on
//! what came out: a substring, a cursor position, a count of occurrences. There
//! are no golden files — a whole-frame snapshot would fail on every deliberate
//! layout change and say nothing about which property broke, so each test names
//! the one thing it is protecting instead. `insta` stays a dev-dependency for the
//! day a full-frame comparison earns its keep.

use std::fs;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::TempDir;

use trail::app::sort::{SortBy, SortSettings};
use trail::app::state::AppState;
use trail::preview;
use trail::preview::provider::{PreviewContent, PreviewCtx, PreviewOutcome, PreviewRegistry};
use trail::workers::WorkerMsg;

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Creates a deterministic temp directory for rendering tests.
///
/// Layout:
/// ```text
/// <tmp>/
///   alpha_dir/
///   b_file.txt   ("hello world")
/// ```
fn make_fixture_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::create_dir(dir.path().join("alpha_dir")).unwrap();
    fs::write(dir.path().join("b_file.txt"), b"hello world\n").unwrap();
    dir
}

/// Initialises state, runs the preview registry, then renders into a
/// `TestBackend` of `width × height` and returns the buffer content as a string.
async fn render_to_string(state: &mut AppState, width: u16, height: u16) -> String {
    let mut registry = PreviewRegistry::new();
    preview::register_defaults(&mut registry);

    // Compute preview for the current selection.
    if let Some(entry) = state.selected_entry().cloned() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let ctx = PreviewCtx {
            show_hidden: state.show_hidden,
            worker_tx: tx,
            generation: state.preview.generation,
            text_sync_threshold_bytes: state.config.general.text_sync_threshold_kb * 1024,
            max_preview_lines: state.config.preview.max_lines,
            image_area: None,
        };
        let content = match registry.preview_for(&entry, &ctx) {
            PreviewOutcome::Ready(c) => c,
            PreviewOutcome::Deferred => {
                if let Ok(Some(WorkerMsg::Preview { content, .. })) =
                    tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv()).await
                {
                    content
                } else {
                    PreviewContent::Loading
                }
            }
        };
        state.preview.content = content;
        state.preview.for_path = entry.path.clone();
    }

    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("TestBackend terminal");

    trail::ui::render(&mut terminal, state).expect("render failed");

    // Convert the terminal buffer to a string for snapshot comparison.
    let buf = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..height {
        for x in 0..width {
            out.push_str(buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
        }
        out.push('\n');
    }
    out
}

// ── Tests ─────────────────────────────────────────────────────────────────────

/// Navigation Mode with a two-entry directory: the nav panel should list both
/// entries (dir first, then file), and the status bar should show "NORMAL".
#[tokio::test]
async fn navigation_mode_renders_listing() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        !rendered.trim().is_empty(),
        "render output must not be empty"
    );

    // "NORMAL" mode badge must be present in the status bar.
    assert!(
        rendered.contains("NORMAL"),
        "status bar must show NORMAL mode badge"
    );

    // The navigation panel must contain the directory entry.
    assert!(
        rendered.contains("alpha_dir"),
        "nav panel must show alpha_dir"
    );

    // The navigation panel must contain the file entry.
    assert!(
        rendered.contains("b_file.txt"),
        "nav panel must show b_file.txt"
    );
}

/// When the selected entry is a directory, the preview panel should show the
/// directory summary (counts), not text content.
#[tokio::test]
async fn directory_preview_shown_for_dir_selection() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // Selection starts at 0 → alpha_dir (a directory).
    assert_eq!(state.selected, 0);

    let rendered = render_to_string(&mut state, 100, 30).await;

    // Directory preview should show "dirs" or "files" summary text.
    assert!(
        rendered.contains("dirs") || rendered.contains("files"),
        "directory preview panel must contain dir/file count summary"
    );
}

/// When the selected entry is a text file, the preview panel should show the
/// file content with line numbers.
#[tokio::test]
async fn text_preview_shown_for_file_selection() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // Move to b_file.txt (index 1, after alpha_dir).
    state.move_down();
    assert_eq!(state.selected, 1);

    let rendered = render_to_string(&mut state, 100, 30).await;

    // The text preview should contain the file contents.
    assert!(
        rendered.contains("hello"),
        "text preview panel must contain file content"
    );
    // Line number column must be present.
    assert!(
        rendered.contains('1'),
        "text preview must include line numbers"
    );
}

/// After navigating into a subdirectory, the nav panel title and status bar
/// must reflect the new cwd.
#[tokio::test]
async fn entering_dir_updates_cwd_display() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let subdir = dir.path().join("alpha_dir");
    state.enter_dir(subdir).unwrap();

    let rendered = render_to_string(&mut state, 300, 30).await;

    assert!(
        rendered.contains("alpha_dir"),
        "status bar / nav panel title must reflect the entered directory"
    );
}

/// Hidden files are not visible by default; toggling show_hidden causes
/// them to appear.
#[tokio::test]
async fn hidden_files_visible_after_toggle() {
    let dir = make_fixture_dir();
    // Add a hidden file.
    fs::write(dir.path().join(".secret"), b"").unwrap();

    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // Hidden file should NOT appear before toggle.
    let before = render_to_string(&mut state, 100, 30).await;
    assert!(
        !before.contains(".secret"),
        "hidden file must not appear before toggle_hidden"
    );

    // Toggle hidden files on.
    state.toggle_hidden().unwrap();
    let after = render_to_string(&mut state, 100, 30).await;
    assert!(
        after.contains(".secret"),
        "hidden file must appear after toggle_hidden"
    );
}

/// Entry count in the status bar must match visible_count().
#[tokio::test]
async fn status_bar_shows_entry_count() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let count = state.visible_count();
    let rendered = render_to_string(&mut state, 100, 30).await;

    assert!(
        rendered.contains(&count.to_string()),
        "status bar must display the visible entry count ({count})"
    );
}

// ── Preview scrolling ─────────────────────────────────────────────────────────

/// Number of interior rows the preview pane has in an 80×24 terminal: 24 rows
/// less the status bar, less the panel's top and bottom borders.
const PREVIEW_ROWS: usize = 21;

/// Creates a directory holding one 200-line text file, each line tagged with its
/// own number so the rendered output says exactly which lines are on screen.
fn make_long_file_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let body: String = (1..=200).map(|i| format!("L{i:04} marker\n")).collect();
    fs::write(dir.path().join("long.txt"), body).unwrap();
    dir
}

#[tokio::test]
async fn preview_starts_at_the_first_line() {
    let dir = make_long_file_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        rendered.contains("L0001 marker"),
        "an unscrolled preview starts at line 1:\n{rendered}"
    );
    assert!(
        rendered.contains(&format!("L{PREVIEW_ROWS:04} marker")),
        "the pane's last row shows the last line that fits:\n{rendered}"
    );
    assert!(
        !rendered.contains(&format!("L{:04} marker", PREVIEW_ROWS + 1)),
        "nothing past the pane's height is drawn:\n{rendered}"
    );
}

/// The preview pane is scrolled by slicing the loaded lines, and the line
/// numbers must keep counting from the file's start — a scrolled preview that
/// restarts its numbering at 1 is the regression this guards.
#[tokio::test]
async fn scrolled_preview_shows_later_lines_with_their_own_numbers() {
    let dir = make_long_file_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.preview.scroll = 40;

    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        rendered.contains("41  L0041 marker"),
        "line 41 must be drawn, numbered 41:\n{rendered}"
    );
    assert!(
        !rendered.contains("L0001 marker"),
        "the first screenful must have scrolled away:\n{rendered}"
    );
    // first–last/total, with last = 40 + 21 rows.
    assert!(
        rendered.contains("41–61/200"),
        "the footer must report the visible range:\n{rendered}"
    );
}

/// Lines wider than the pane wrap onto extra rows. Scrolling to the end must
/// still bring the file's last line on screen, and the footer must not claim
/// more lines than are drawn — the regression was a limit counted in lines, so
/// the final wrapped lines sat below the pane's edge, out of reach.
#[tokio::test]
async fn scrolling_to_the_end_shows_the_last_line_when_lines_wrap() {
    let dir = tempfile::tempdir().expect("tempdir");
    let body: String = (1..=200)
        .map(|i| format!("L{i:04} {} END{i:04}\n", "word ".repeat(15)))
        .collect();
    fs::write(dir.path().join("wrapped.txt"), body).unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // The first frame records the pane's size; the jump needs it.
    render_to_string(&mut state, 80, 24).await;
    state.scroll_preview_to_edge(true);
    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        rendered.contains("END0200"),
        "the last line must be reachable, end and all:\n{rendered}"
    );
    assert!(
        rendered.contains("–200/200"),
        "the footer must end at the last line:\n{rendered}"
    );
    let first = state.preview.scroll + 1;
    assert!(
        !rendered.contains(&format!("{first}–{}/200", first + PREVIEW_ROWS - 1)),
        "wrapped lines take extra rows, so fewer than {PREVIEW_ROWS} fit:\n{rendered}"
    );
}

#[tokio::test]
async fn preview_that_fits_has_no_position_footer() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // Select b_file.txt (one line) rather than the directory.
    state.move_down();

    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        rendered.contains("hello world"),
        "the file's content must be previewed:\n{rendered}"
    );
    assert!(
        !rendered.contains("1–1/1"),
        "content that fits needs no position footer:\n{rendered}"
    );
}

/// A preview cut short by `[preview] max_lines` must say so: the footer's `+`
/// is the only thing standing between the reader and a pane that looks like a
/// whole file but isn't.
#[tokio::test]
async fn truncated_preview_is_marked_in_the_footer() {
    let dir = make_long_file_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.preview.truncated = true;

    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        rendered.contains("1–21/200+"),
        "a truncated preview must carry the '+' marker:\n{rendered}"
    );
}

// ── Status bar ────────────────────────────────────────────────────────────────

/// Renders `state` and returns both the buffer text and where the cursor ended
/// up, which is the only way to observe that Command Mode asked for one.
async fn render_with_cursor(
    state: &mut AppState,
    width: u16,
    height: u16,
) -> (String, Option<(u16, u16)>) {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("TestBackend terminal");
    trail::ui::render(&mut terminal, state).expect("render failed");

    let cursor = terminal.get_cursor_position().ok().map(|p| (p.x, p.y));
    let buf = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..height {
        for x in 0..width {
            out.push_str(buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
        }
        out.push('\n');
    }
    (out, cursor)
}

/// The bug this guards: Command Mode tracked an insertion point that nothing
/// drew, so editing anywhere but the end of the line was blind.
#[tokio::test]
async fn command_mode_puts_the_cursor_at_the_insertion_point() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.mode = trail::app::mode::Mode::Command {
        buffer: "mkdir notes".to_owned(),
        cursor: 5, // just after "mkdir"
        history_index: None,
    };

    let (rendered, cursor) = render_with_cursor(&mut state, 80, 24).await;

    assert!(
        rendered.contains(":mkdir notes"),
        "the command line must show the prompt and the buffer:\n{rendered}"
    );
    // Column 0 is the ':' prompt, so byte 5 of the buffer is column 6, on the
    // last row of the frame.
    assert_eq!(cursor, Some((6, 23)));
}

/// The search box shows where typing goes: after `/a` of `/ab` once `←` moved
/// back one character.
#[tokio::test]
async fn search_mode_puts_the_cursor_at_the_insertion_point() {
    use trail::actions::{apply, Action};
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    apply(Action::EnterSearch, &mut state).unwrap();
    apply(Action::SearchAppendChar('a'), &mut state).unwrap();
    apply(Action::SearchAppendChar('b'), &mut state).unwrap();
    apply(Action::SearchCursorLeft, &mut state).unwrap();

    let (rendered, cursor) = render_with_cursor(&mut state, 100, 24).await;

    let last = rendered.lines().last().unwrap();
    let at = last
        .find("/ab")
        .unwrap_or_else(|| panic!("the query is shown:\n{rendered}"));
    let slash = u16::try_from(last[..at].chars().count()).unwrap();
    assert_eq!(cursor, Some((slash + 2, 23)), "{last}");
}

/// A command longer than the terminal has to scroll, not disappear: the tail is
/// what the user is typing.
#[tokio::test]
async fn a_long_command_scrolls_to_keep_the_end_visible() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let long = format!("mv {}", "d".repeat(60));
    state.mode = trail::app::mode::Mode::Command {
        cursor: long.len(),
        buffer: long,
        history_index: None,
    };

    let (rendered, cursor) = render_with_cursor(&mut state, 40, 24).await;

    assert!(
        rendered.contains(&"d".repeat(38)),
        "the end of the command must be on screen:\n{rendered}"
    );
    assert!(
        !rendered.contains(":mv"),
        "the start has scrolled off, so the prompt is gone too:\n{rendered}"
    );
    assert_eq!(cursor, Some((39, 23)), "the cursor sits in the last column");
}

/// A message gets the counters' room as well, and says so when it still does
/// not fit — a silently cut error reads as an error about half a path.
#[tokio::test]
async fn a_long_error_is_elided_rather_than_cut() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.set_error("mv → destination already exists and cannot be overwritten here");

    let rendered = render_to_string(&mut state, 80, 24).await;

    assert!(
        rendered.contains("Error: mv → destination already exists"),
        "the message must have the room the counters were using:\n{rendered}"
    );
    assert!(
        rendered.contains('…'),
        "what does not fit must be marked as dropped:\n{rendered}"
    );
    assert!(
        !rendered.contains("items"),
        "the counters stand aside for a transient message:\n{rendered}"
    );
}

/// The bug this guards: `Tab` and `Shift-Tab` changed the focused tab with
/// nothing on screen to say so, which is indistinguishable from a dead key.
#[tokio::test]
async fn the_focused_tab_is_shown_once_there_is_more_than_one() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    let rendered = render_to_string(&mut state, 80, 24).await;
    assert!(
        !rendered.contains("[1/1]"),
        "one tab needs no indicator; the path wants the room:\n{rendered}"
    );

    state.open_tab(None).unwrap();
    let rendered = render_to_string(&mut state, 80, 24).await;
    assert!(
        rendered.contains("[2/2]"),
        "the second tab must be identified:\n{rendered}"
    );

    trail::actions::apply(trail::actions::Action::SwitchTabPrev, &mut state).unwrap();
    let rendered = render_to_string(&mut state, 80, 24).await;
    assert!(
        rendered.contains("[1/2]"),
        "switching back must be visible:\n{rendered}"
    );
}

/// A switch with one tab open is a no-op, so it says so instead of looking like
/// a binding that does not work.
#[tokio::test]
async fn switching_with_one_tab_explains_itself() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    trail::actions::apply(trail::actions::Action::SwitchTabNext, &mut state).unwrap();

    let rendered = render_to_string(&mut state, 80, 24).await;
    assert!(
        rendered.contains("only one tab open"),
        "the no-op must be explained:\n{rendered}"
    );
    assert!(state.error_text().is_none(), "it is a hint, not a failure");
}

/// The bug this guards: the full path was drawn twice — once as the nav panel's
/// border title and once in the status bar — so the title's width went on a
/// second copy of what was already on screen.
#[tokio::test]
async fn the_full_path_is_drawn_once_and_the_title_names_the_directory() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let subdir = state.cwd.join("alpha_dir");
    state.enter_dir(subdir).unwrap();

    // Wide enough that the panel's share is not what truncates the path.
    let rendered = render_to_string(&mut state, 300, 30).await;
    let full_path = state.status.cwd_display.clone();

    assert_eq!(
        rendered.matches(&full_path).count(),
        1,
        "the full path is drawn once — on the navigation panel's bottom border \
         since v1.8.3, and nowhere else:\n{rendered}"
    );
    assert!(
        rendered.contains("╭ alpha_dir "),
        "the panel title should name the directory:\n{rendered}"
    );
}

#[tokio::test]
async fn the_path_survives_command_mode() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let full_path = state.status.cwd_display.clone();

    // The regression this guards: the path used to live in the status bar's
    // left section, and `status_bar::draw` returns before laying its sections
    // out in Command Mode — so the path vanished exactly while a `:mv`
    // destination was being typed relative to it.
    state.mode = trail::app::mode::Mode::Command {
        buffer: "mv ".to_owned(),
        cursor: 3,
        history_index: None,
    };

    let rendered = render_to_string(&mut state, 300, 30).await;
    assert!(
        rendered.contains(&full_path),
        "the path must still be on screen while a command is typed:\n{rendered}"
    );
    assert!(
        rendered.contains(":mv"),
        "and the command line must still own the status bar:\n{rendered}"
    );
}

#[tokio::test]
async fn a_path_too_deep_for_the_panel_keeps_its_tail() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let subdir = state.cwd.join("alpha_dir");
    state.enter_dir(subdir).unwrap();

    // 40% of 40 columns is 16 — a temp path does not fit, so it is cut from the
    // front. The end is the part that answers "where am I".
    let rendered = render_to_string(&mut state, 40, 24).await;
    assert!(
        rendered.contains('…'),
        "a path that does not fit should be marked as cut:\n{rendered}"
    );
    assert!(
        rendered.contains("alpha_dir"),
        "the directory you are in must survive the cut:\n{rendered}"
    );
}

/// The delete prompt says what to press, and how many items go once the
/// background count is in.
#[tokio::test]
async fn the_delete_prompt_shows_the_item_count_once_known() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    trail::actions::apply(trail::actions::Action::BeginDelete, &mut state).unwrap();

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("Recycle 'alpha_dir'? y / n"),
        "before the count arrives:\n{rendered}"
    );

    // The first confirmation is generation 1.
    assert!(state.deletions.counted(1, 3000));
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("Recycle 'alpha_dir' — 3 000 items? y / n"),
        "with the count:\n{rendered}"
    );
}

/// The delete prompt names the outcome rather than just the act: with a recycle
/// bin in play, "Delete" and "Recycle" are different promises.
#[tokio::test]
async fn the_delete_prompt_says_where_the_entry_is_going() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.pending_delete = true;

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("Recycle 'alpha_dir'?"),
        "the default sends it to the recycle bin:\n{rendered}"
    );

    state.config.set_value("delete_mode", "permanent").unwrap();
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("Delete 'alpha_dir'?"),
        "a permanent delete must not read as recoverable:\n{rendered}"
    );
}

// ── Previews that cannot show everything ─────────────────────────────────────

/// A preview stopped by a limit says so in words, naming the limit — the
/// footer's `+` alone was easy to miss.
#[tokio::test]
async fn a_preview_stopped_by_max_lines_names_the_limit() {
    let dir = make_long_file_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("max_lines", "50").unwrap();
    // render_to_string applies the content but not the flag the worker sends.
    state.preview.truncated = true;

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("preview limit: first 50 lines · max_lines"),
        "{rendered}"
    );
    assert!(
        rendered.contains("/50+"),
        "the footer keeps its `+`:\n{rendered}"
    );
}

#[tokio::test]
async fn a_preview_stopped_by_the_byte_ceiling_names_it() {
    let dir = make_long_file_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.preview.truncated = true;

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("preview limit: first 256 KB"),
        "{rendered}"
    );
}

#[tokio::test]
async fn a_whole_preview_carries_no_limit_notice() {
    let dir = make_long_file_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(!rendered.contains("preview limit"), "{rendered}");
}

/// An empty file and a file that cannot be shown used to draw the same blank
/// pane.
#[tokio::test]
async fn an_empty_file_says_it_is_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("nothing.txt"), b"").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(rendered.contains("(empty file)"), "{rendered}");
}

#[tokio::test]
async fn an_ansi_encoded_file_is_shown() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("notas.txt"), b"caf\xe9 con leche\n").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(rendered.contains("café con leche"), "{rendered}");
}

// ── The version indicator ─────────────────────────────────────────────────────

/// The version Trail was built as, spelled the way the badge spells it.
fn expected_version_badge() -> String {
    format!("v{}", trail::version::VERSION)
}

#[tokio::test]
async fn the_version_is_hidden_by_default() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        !rendered.contains(&expected_version_badge()),
        "show_version defaults off, so the frame must be unchanged:\n{rendered}"
    );
}

#[tokio::test]
async fn the_version_appears_when_switched_on() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("show_version", "true").unwrap();

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains(&expected_version_badge()),
        "expected {} on the preview border:\n{rendered}",
        expected_version_badge()
    );
}

#[tokio::test]
async fn the_file_name_keeps_the_border_when_the_version_will_not_fit() {
    let dir = tempfile::tempdir().expect("tempdir");
    // A name long enough that it and the version cannot share the border.
    // ratatui clips overlapping titles rather than reflowing them, so the
    // version has to stand down or the two overwrite each other.
    let name = "a-really-quite-long-file-name-that-fills-the-border.txt";
    fs::write(dir.path().join(name), b"hello\n").unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("show_version", "true").unwrap();

    let rendered = render_to_string(&mut state, 80, 24).await;
    assert!(
        !rendered.contains(&expected_version_badge()),
        "the file name is what the pane is about:\n{rendered}"
    );
    assert!(
        rendered.contains("a-really-quite-long"),
        "the name must survive:\n{rendered}"
    );
}

#[tokio::test]
async fn the_version_survives_command_mode() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("show_version", "true").unwrap();
    state.mode = trail::app::mode::Mode::Command {
        buffer: "mv somewhere".to_owned(),
        cursor: 12,
        history_index: None,
    };

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains(&expected_version_badge()),
        "a border is not the status bar; Command Mode must not cover it:\n{rendered}"
    );
}

// ── The sort badge ────────────────────────────────────────────────────────────

#[tokio::test]
async fn the_panel_border_shows_the_current_sort() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // The default order, reported rather than assumed: name, ascending.
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("name↑"),
        "the default sort should be on the border:\n{rendered}"
    );
}

#[tokio::test]
async fn the_sort_badge_follows_the_sort() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: false,
        dirs_first: true,
    });
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("size↓"),
        "size sorts largest-first, so the arrow points down:\n{rendered}"
    );
    assert!(
        !rendered.contains("name↑"),
        "the previous badge must not linger:\n{rendered}"
    );

    // Reversing flips the arrow without changing the key.
    state.set_sort(SortSettings {
        by: SortBy::Size,
        reverse: true,
        dirs_first: true,
    });
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("size↑"),
        "reversed size should read as ascending:\n{rendered}"
    );
}

#[tokio::test]
async fn the_sort_badge_is_per_tab() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.set_sort(SortSettings {
        by: SortBy::Modified,
        reverse: false,
        dirs_first: true,
    });

    // A second tab, re-sorted: the badge must report the tab you are looking at.
    state.open_tab(None).unwrap();
    state.set_sort(SortSettings {
        by: SortBy::Name,
        reverse: false,
        dirs_first: true,
    });
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(rendered.contains("name↑"), "second tab:\n{rendered}");
    assert!(!rendered.contains("time↓"), "second tab:\n{rendered}");

    state.switch_tab_prev().unwrap();
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("time↓"),
        "switching back should restore the first tab's badge:\n{rendered}"
    );
}

#[tokio::test]
async fn the_directory_name_keeps_the_border_when_there_is_no_room() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    // 40% of 30 columns is 12 — the temp directory's own name already fills it,
    // so the badge has to stand down rather than overwrite the name.
    let rendered = render_to_string(&mut state, 30, 24).await;
    assert!(
        !rendered.contains("name↑"),
        "the badge should yield to the directory name:\n{rendered}"
    );
}

// ── The details column ────────────────────────────────────────────────────────

/// A directory with one file whose size is worth printing, so the column has
/// something unambiguous to show.
fn make_details_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::create_dir(dir.path().join("alpha_dir")).unwrap();
    fs::write(dir.path().join("b_file.txt"), vec![b'x'; 2000]).unwrap();
    dir
}

#[tokio::test]
async fn the_listing_shows_no_details_by_default() {
    let dir = make_details_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        !rendered.contains("2 kB"),
        "v1.7.2 rendered no details, and the default must not change that:\n{rendered}"
    );
}

#[tokio::test]
async fn the_details_column_shows_a_size_when_asked() {
    let dir = make_details_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("entry_details", "size").unwrap();

    let rendered = render_to_string(&mut state, 100, 24).await;
    assert!(
        rendered.contains("2 kB"),
        "the size belongs in the listing:\n{rendered}"
    );
    // A directory's byte length describes its directory record, so the column
    // declines to print one rather than printing something false.
    // `alpha_dir/` with the slash the listing appends — the bare name also
    // appears as the preview pane's border title, which is not this row.
    let dir_row = rendered
        .lines()
        .find(|l| l.contains("alpha_dir/"))
        .expect("the directory is listed");
    assert!(
        dir_row.contains('—'),
        "a directory gets the placeholder, not a size: {dir_row}"
    );
}

#[tokio::test]
async fn the_details_column_stands_down_when_the_panel_is_too_narrow() {
    let dir = make_details_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("entry_details", "both").unwrap();

    // 40% of 50 columns is 20, which leaves 16 for a row — less than `both`
    // needs plus a readable name. The name wins.
    let rendered = render_to_string(&mut state, 50, 24).await;
    assert!(
        !rendered.contains("2 kB"),
        "a crushed name is worse than no column:\n{rendered}"
    );
    assert!(
        rendered.contains("b_file"),
        "the name must survive the panel being narrow:\n{rendered}"
    );
}

#[tokio::test]
async fn both_details_fit_on_a_wide_panel() {
    let dir = make_details_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("entry_details", "both").unwrap();

    // 40% of 160 columns is 64 — room for the size, the full timestamp and a
    // name that is still worth reading.
    let rendered = render_to_string(&mut state, 160, 24).await;
    let row = rendered
        .lines()
        .find(|l| l.contains("b_file.txt"))
        .expect("the file is listed");
    assert!(row.contains("2 kB"), "size missing from: {row}");
    // `%Y-` of the formatted stamp; asserting the exact time would be asserting
    // on the clock.
    assert!(
        row.contains("20") && row.matches('-').count() >= 2,
        "a dated timestamp is missing from: {row}"
    );
}

#[tokio::test]
async fn a_name_too_long_for_its_budget_is_elided_not_wrapped() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path()
            .join("a-very-long-file-name-that-will-not-fit.txt"),
        vec![b'x'; 2000],
    )
    .unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.set_value("entry_details", "size").unwrap();

    let rendered = render_to_string(&mut state, 80, 24).await;
    assert!(
        rendered.contains('…'),
        "a name that does not fit is marked as cut:\n{rendered}"
    );
    assert!(
        rendered.contains("2 kB"),
        "the column keeps its room even when the name overruns:\n{rendered}"
    );
    // One row per entry: a wrapped name would push the listing down and the
    // border out of place.
    let border_rows = rendered
        .lines()
        .filter(|l| l.contains('╰') || l.contains('╭'))
        .count();
    assert_eq!(border_rows, 2, "the panel border moved:\n{rendered}");
}

// ── Scroll margin ─────────────────────────────────────────────────────────────

/// A directory of `count` files named `f00`, `f01`, … so every row is findable.
fn make_many_files_dir(count: usize) -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for i in 0..count {
        fs::write(dir.path().join(format!("f{i:02}")), b"x").unwrap();
    }
    dir
}

/// Renders `state` into `terminal` and returns the row, counted from the nav
/// panel's first inner row, on which the selection marker is drawn.
fn selected_row(terminal: &mut Terminal<TestBackend>, state: &mut AppState) -> usize {
    trail::ui::render(terminal, state).expect("render failed");
    let buf = terminal.backend().buffer().clone();
    let area = buf.area;
    (0..area.height)
        .find(|&y| {
            let line: String = (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect();
            line.contains(">  f")
        })
        .map(|y| usize::from(y) - 1)
        .expect("a selected row is drawn")
}

/// The reported bug: once the selection was past the first screenful it was
/// drawn on the bottom row, and moving *up* scrolled the list under it rather
/// than moving it. With the offset persisted, moving up moves the selection.
#[test]
fn moving_up_from_deep_in_a_listing_moves_the_selection_not_the_list() {
    let dir = make_many_files_dir(60);
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    // 14 rows: 13 for the panels, 11 inside the nav panel's border.
    let mut terminal = Terminal::new(TestBackend::new(80, 14)).unwrap();
    selected_row(&mut terminal, &mut state);

    for _ in 0..40 {
        state.move_down();
        selected_row(&mut terminal, &mut state);
    }
    let low = selected_row(&mut terminal, &mut state);
    assert_eq!(low, 10 - 3, "stops the default margin short of the bottom");

    state.move_up();
    assert_eq!(
        selected_row(&mut terminal, &mut state),
        low - 1,
        "moving up moves the selection up a row"
    );
}

#[test]
fn the_last_entry_reaches_the_bottom_row_despite_the_margin() {
    let dir = make_many_files_dir(60);
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let mut terminal = Terminal::new(TestBackend::new(80, 14)).unwrap();
    state.jump_bottom();
    assert_eq!(selected_row(&mut terminal, &mut state), 10);
}

#[test]
fn a_zero_scroll_margin_lets_the_selection_ride_the_edge() {
    let dir = make_many_files_dir(60);
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.config.navigation.scroll_margin = 0;
    let mut terminal = Terminal::new(TestBackend::new(80, 14)).unwrap();
    for _ in 0..30 {
        state.move_down();
        selected_row(&mut terminal, &mut state);
    }
    assert_eq!(selected_row(&mut terminal, &mut state), 10);
}

// ── Marks ─────────────────────────────────────────────────────────────────────

/// A marked entry carries `*` where an unmarked one has a blank, and the status
/// bar counts the marks — they are usually out of sight once the user has
/// moved on to where they will be pasted.
#[tokio::test]
async fn marked_entries_are_starred_and_counted() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    for entry in state.entries.clone() {
        state.marks.toggle(&entry.path);
    }

    let out = render_to_string(&mut state, 100, 12).await;
    assert!(out.contains("*alpha_dir/"), "{out}");
    assert!(out.contains("*b_file.txt"), "{out}");
    assert!(out.contains("2 marked"), "{out}");
}

#[tokio::test]
async fn nothing_marked_draws_no_star_and_no_count() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    let out = render_to_string(&mut state, 100, 12).await;
    assert!(!out.contains("*alpha_dir"), "{out}");
    assert!(!out.contains("marked"), "{out}");
}

/// With marks, `dd` deletes the marks, so its prompt counts them rather than
/// naming the selection.
#[tokio::test]
async fn the_delete_prompt_counts_the_marks() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    for entry in state.entries.clone() {
        state.marks.toggle(&entry.path);
    }
    state.pending_delete = true;

    let out = render_to_string(&mut state, 100, 12).await;
    assert!(out.contains("Recycle 2 marked?"), "{out}");
}

/// Visual mode says so in the badge, counts the range, and does not count it
/// as marked until it is committed.
#[tokio::test]
async fn visual_mode_shows_its_badge_and_the_range_size() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    trail::actions::apply(trail::actions::Action::EnterVisual, &mut state).unwrap();
    trail::actions::apply(trail::actions::Action::MoveDown, &mut state).unwrap();

    let out = render_to_string(&mut state, 100, 12).await;
    assert!(out.contains("VISUAL"), "{out}");
    assert!(out.contains("2 selected"), "{out}");
    assert!(!out.contains("marked"), "{out}");
}

/// A half-typed sequence is shown, so `g` waiting for its second `g` no longer
/// looks like a keystroke that was swallowed.
#[tokio::test]
async fn a_pending_prefix_is_shown_in_the_status_bar() {
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();
    state.pending_nav_key = Some('g');

    let out = render_to_string(&mut state, 100, 12).await;
    assert!(out.contains("g…"), "{out}");
}

/// `gi` swaps the status bar for the git view; `Esc` closes it and keeps marks.
#[tokio::test]
async fn the_git_view_replaces_the_status_bar_until_esc() {
    use trail::actions::{apply, Action};
    let dir = make_fixture_dir();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    apply(Action::ToggleGitView, &mut state).unwrap();
    // The lookup runs on the blocking pool, as it does before each frame.
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    state.git_view.attach(tx);
    trail::app::git_view::GitView::ensure(&mut state);
    let answer = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv())
        .await
        .expect("the lookup answers")
        .expect("the channel stays open");
    let trail::workers::WorkerMsg::GitEntry { path, history } = answer else {
        panic!("expected a GitEntry, got {answer:?}");
    };
    // A temp folder can sit inside a repository on a developer's machine.
    let outside = history == trail::workers::git_log::EntryHistory::NotRepository;
    state.git_view.answered(path, history);
    let rendered = render_to_string(&mut state, 120, 24).await;
    if outside {
        assert!(
            rendered.contains("not a git repository"),
            "outside a repository:\n{rendered}"
        );
    }

    // As when the git worker reports: its state arrives, and what was looked
    // up is forgotten.
    state.git = Some(trail::app::state::GitDirState {
        branch: "main".to_owned(),
        is_dirty: true,
    });
    state.git_view.forget();
    let rendered = render_to_string(&mut state, 120, 24).await;
    assert!(
        rendered.contains("unchanged · main · changes"),
        "inside one, before the lookup answers:\n{rendered}"
    );
    assert!(
        !rendered.contains(" items"),
        "the item count gives way:\n{rendered}"
    );

    apply(Action::ToggleMark, &mut state).unwrap();
    apply(Action::ClearMarks, &mut state).unwrap();
    assert!(!state.git_view.is_on(), "Esc closes the view");
    assert_eq!(state.marks.len(), 1, "and leaves the marks alone");
}

/// One step down off a wrapped first line moves one row: the line's number
/// (on its first row) goes, its end stays on screen.
#[tokio::test]
async fn one_step_scrolls_one_row_of_a_wrapped_line() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut body = format!("START {} TAILMARK\n", "word ".repeat(30));
    body.push_str(&(2..=200).map(|i| format!("short{i}\n")).collect::<String>());
    fs::write(dir.path().join("wrapped.txt"), body).unwrap();
    let mut state = AppState::new(dir.path().to_owned()).unwrap();

    render_to_string(&mut state, 80, 24).await;
    state.scroll_preview_lines(1);
    let rendered = render_to_string(&mut state, 80, 24).await;

    assert_eq!(state.preview.scroll, 0, "still on the first line");
    assert_eq!(state.preview.scroll_row, 1);
    assert!(
        !rendered.contains("START"),
        "its first row is off:\n{rendered}"
    );
    assert!(
        rendered.contains("TAILMARK"),
        "its end is still on:\n{rendered}"
    );
}
