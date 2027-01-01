//! The terminal panel, driven the way a user drives it: keys in, a rendered
//! frame out, against a real shell.
//!
//! What these cannot show is how it *feels* in a real terminal — ConPTY's
//! resizing, Windows Terminal delivering `Ctrl+.` — which needs a manual pass.

use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

use trail::app::state::AppState;
use trail::terminal::{self, KeyOutcome};

const WIDTH: u16 = 100;
const HEIGHT: u16 = 30;

fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

fn toggle() -> KeyEvent {
    key(KeyCode::Char('.'), KeyModifiers::CONTROL)
}

fn focus() -> KeyEvent {
    key(KeyCode::F(12), KeyModifiers::NONE)
}

/// A state in a scratch directory, with every panel shell running `cmd.exe`
/// (Windows) or `/bin/sh`, so the test does not depend on the machine's
/// PowerShell setup.
fn state_with_shell_profile(dir: &std::path::Path) -> AppState {
    let mut config = trail::config::load(None).unwrap();
    let command = if cfg!(windows) {
        vec!["cmd.exe".to_owned(), "/Q".to_owned()]
    } else {
        vec!["/bin/sh".to_owned()]
    };
    config.terminal.profile = vec![trail::config::TerminalProfile {
        name: "sh".to_owned(),
        command,
    }];
    let mut state = AppState::with_config(dir.to_owned(), config).unwrap();
    let (tx, rx) = tokio::sync::mpsc::channel(64);
    // The receiver is leaked so the session threads' sends succeed; these
    // tests read the screen directly rather than waiting on messages.
    std::mem::forget(rx);
    state.terminal.attach(tx);
    state
}

fn render(state: &mut AppState) -> String {
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();
    trail::ui::render(&mut terminal, state).unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            out.push_str(buf.cell((x, y)).map_or(" ", |c| c.symbol()));
        }
        out.push('\n');
    }
    out
}

fn type_line(state: &mut AppState, line: &str) {
    for ch in line.chars() {
        let outcome = terminal::handle_key(state, &key(KeyCode::Char(ch), KeyModifiers::NONE));
        assert_eq!(outcome, KeyOutcome::Handled);
    }
    terminal::handle_key(state, &key(KeyCode::Enter, KeyModifiers::NONE));
}

/// Renders until `needle` appears, or fails after a generous timeout — a cold
/// shell on a loaded CI machine can take seconds to print its first prompt.
fn render_until(state: &mut AppState, needle: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let frame = render(state);
        if frame.contains(needle) {
            return frame;
        }
        assert!(Instant::now() < deadline, "never saw {needle:?}:\n{frame}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_toggle_key_opens_a_shell_that_runs_commands() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = state_with_shell_profile(dir.path());

    assert_eq!(
        terminal::handle_key(&mut state, &toggle()),
        KeyOutcome::Handled
    );
    assert!(state.terminal.is_visible());
    assert!(state.terminal.shell_focused());

    let frame = render(&mut state);
    assert!(frame.contains("1:sh"), "tab strip:\n{frame}");
    assert!(frame.contains("TERMINAL"), "status badge:\n{frame}");

    type_line(&mut state, "echo trail-panel-marker");
    // The output is a line of its own. Not a count of copies: typed before the
    // first prompt, the echoed command can have the prompt printed inside it.
    let is_output =
        |line: &str| line.trim_matches(|c| c == '│' || c == ' ') == "trail-panel-marker";
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let frame = render(&mut state);
        if frame.lines().any(is_output) {
            break;
        }
        assert!(Instant::now() < deadline, "no command output:\n{frame}");
        std::thread::sleep(Duration::from_millis(50));
    }

    // The toggle key hides it again, and the shell keeps running.
    terminal::handle_key(&mut state, &toggle());
    assert!(!state.terminal.is_visible());
    assert_eq!(state.terminal.sessions().len(), 1);
    assert!(!render(&mut state).contains("1:sh"));
}

#[test]
fn the_focus_key_hands_the_keyboard_back_to_the_file_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    let mut state = state_with_shell_profile(dir.path());

    // From hidden, the focus key opens the panel rather than doing nothing.
    terminal::handle_key(&mut state, &focus());
    assert!(state.terminal.shell_focused());
    // While the shell has the keyboard, `j` is the shell's.
    let j = key(KeyCode::Char('j'), KeyModifiers::NONE);
    assert_eq!(terminal::handle_key(&mut state, &j), KeyOutcome::Handled);

    terminal::handle_key(&mut state, &focus());
    assert!(state.terminal.is_visible(), "the panel stays open");
    assert!(!state.terminal.shell_focused());
    assert_eq!(terminal::handle_key(&mut state, &j), KeyOutcome::NotMine);
    assert!(!render(&mut state).contains("TERMINAL"));
}

#[test]
fn several_shells_switch_and_close() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = state_with_shell_profile(dir.path());

    terminal::run_command(&mut state, terminal::TermCommand::New(None));
    terminal::run_command(&mut state, terminal::TermCommand::New(Some("sh".into())));
    assert_eq!(state.terminal.sessions().len(), 2);
    assert_eq!(state.terminal.active(), 1);
    let frame = render(&mut state);
    assert!(frame.contains("1:sh") && frame.contains("2:sh"), "{frame}");

    let next = key(KeyCode::PageDown, KeyModifiers::ALT | KeyModifiers::SHIFT);
    terminal::handle_key(&mut state, &next);
    assert_eq!(state.terminal.active(), 0, "wraps around");

    terminal::run_command(&mut state, terminal::TermCommand::Select(2));
    assert_eq!(state.terminal.active(), 1);

    terminal::run_command(&mut state, terminal::TermCommand::New(Some("nope".into())));
    assert!(render(&mut state).contains("no terminal profile 'nope'"));

    state.config.terminal.confirm_close = "never".into();
    terminal::run_command(&mut state, terminal::TermCommand::Close);
    terminal::run_command(&mut state, terminal::TermCommand::Close);
    assert!(state.terminal.sessions().is_empty());
    assert!(
        !state.terminal.is_visible(),
        "the last close hides the panel"
    );
}

#[test]
fn maximize_takes_the_whole_screen_and_restores() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("visible-file.txt"), "x").unwrap();
    let mut state = state_with_shell_profile(dir.path());
    terminal::handle_key(&mut state, &toggle());

    assert!(render(&mut state).contains("visible-file.txt"));
    terminal::run_command(&mut state, terminal::TermCommand::Max);
    assert!(!render(&mut state).contains("visible-file.txt"));
    terminal::run_command(&mut state, terminal::TermCommand::Max);
    assert!(render(&mut state).contains("visible-file.txt"));
}

#[test]
fn quitting_with_shells_open_asks_when_told_to() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = state_with_shell_profile(dir.path());

    // No shells: nothing to ask about, whatever the setting.
    state.config.terminal.confirm_quit = "always".into();
    assert!(terminal::allow_quit(&mut state, false));

    terminal::handle_key(&mut state, &toggle());
    render_until(&mut state, "1:sh");
    assert!(!terminal::allow_quit(&mut state, false));
    assert!(render(&mut state).contains("Quit and close 1 shell?"));

    // `n` answers no, and every other key waits for an answer.
    let x = key(KeyCode::Char('x'), KeyModifiers::NONE);
    assert_eq!(terminal::handle_key(&mut state, &x), KeyOutcome::Handled);
    assert!(state.terminal.pending().is_some());
    let n = key(KeyCode::Char('n'), KeyModifiers::NONE);
    terminal::handle_key(&mut state, &n);
    assert!(state.terminal.pending().is_none());

    // `y` answers yes, and Ctrl+C's quit stays a cancel.
    assert!(!terminal::allow_quit(&mut state, true));
    let y = key(KeyCode::Char('y'), KeyModifiers::NONE);
    assert_eq!(
        terminal::handle_key(&mut state, &y),
        KeyOutcome::Quit { cancel: true }
    );

    state.config.terminal.confirm_quit = "never".into();
    assert!(terminal::allow_quit(&mut state, false));
}

#[test]
fn an_idle_shell_does_not_hold_up_a_quit_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = state_with_shell_profile(dir.path());
    terminal::handle_key(&mut state, &toggle());
    // Wait for the prompt, so the shell is idle rather than still starting.
    render_until(&mut state, &prompt_marker(dir.path()));
    assert_eq!(state.config.terminal.confirm_quit, "when_busy");
    assert!(terminal::allow_quit(&mut state, false));
}

/// Something every prompt of the test shell contains once it is ready.
fn prompt_marker(dir: &std::path::Path) -> String {
    if cfg!(windows) {
        // cmd's prompt is the directory followed by `>`; the end of the path is
        // enough, and avoids how a long temp path wraps.
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        format!("{name}>")
    } else {
        "$".to_owned()
    }
}

/// A picture the terminal draws reserves cells ratatui will not repaint, and it
/// need not reach all of them: Trail assumes a cell size, and real cells are
/// often larger. So closing the panel must erase the screen, or the panel's old
/// cells stay visible in the gap beside the image. A `TestBackend` shows this
/// directly, because it keeps whatever the skipped cells last held.
#[test]
fn closing_the_panel_leaves_nothing_of_it_around_an_image() {
    use trail::preview::graphics::{self, ImagePreview};
    use trail::preview::provider::PreviewContent;

    let dir = tempfile::tempdir().unwrap();
    let mut state = state_with_shell_profile(dir.path());
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();

    let _guard = crate::graphics_lock();

    // Tall enough at 7x14 cells to reserve the rows the panel is about to use.
    graphics::configure("iterm2", (7, 14));
    let source = image::RgbImage::from_pixel(400, 400, image::Rgb([200, 30, 30])).into();
    state.preview.content = PreviewContent::Image(ImagePreview::new(
        graphics::build(source).unwrap(),
        String::new(),
    ));
    trail::ui::render(&mut terminal, &mut state).unwrap();

    terminal::handle_key(&mut state, &toggle());
    trail::ui::render(&mut terminal, &mut state).unwrap();
    // The panel's square corner, as opposed to the panes' rounded ones.
    let panel_row = |terminal: &Terminal<TestBackend>| {
        (0..HEIGHT).find(|&y| terminal.backend().buffer()[(0, y)].symbol() == "\u{250c}")
    };
    let top = panel_row(&terminal).expect("the panel is drawn");

    terminal::handle_key(&mut state, &toggle());
    trail::ui::render(&mut terminal, &mut state).unwrap();
    assert_eq!(panel_row(&terminal), None, "the panel is closed");

    let buf = terminal.backend().buffer();
    let leftovers: String = (0..WIDTH).map(|x| buf[(x, top)].symbol()).collect();
    assert!(
        !leftovers.contains('\u{2500}'),
        "the panel's border survived its closing: {leftovers}"
    );

    graphics::configure("auto", graphics::AUTO_CELL_SIZE);
}

/// Delegates to a [`TestBackend`] and counts whole-screen clears, which are what
/// flashed the file list and status bar whenever an image moved or went away.
/// It also records every erase as `(column, row, width)`, to check that only the
/// image's cells are erased and not the preview's border.
struct ClearCounter {
    inner: TestBackend,
    full_clears: usize,
    cursor: ratatui::layout::Position,
    erased: Vec<(u16, u16, u16)>,
}

impl trail::ui::EraseCells for ClearCounter {
    fn erase_cells(&mut self, width: u16) -> std::io::Result<()> {
        self.erased.push((self.cursor.x, self.cursor.y, width));
        self.inner.erase_cells(width)
    }
}

impl ratatui::backend::Backend for ClearCounter {
    fn draw<'a, I>(&mut self, content: I) -> std::io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>,
    {
        self.inner.draw(content)
    }
    fn hide_cursor(&mut self) -> std::io::Result<()> {
        self.inner.hide_cursor()
    }
    fn show_cursor(&mut self) -> std::io::Result<()> {
        self.inner.show_cursor()
    }
    fn get_cursor_position(&mut self) -> std::io::Result<ratatui::layout::Position> {
        self.inner.get_cursor_position()
    }
    fn set_cursor_position<P: Into<ratatui::layout::Position>>(
        &mut self,
        position: P,
    ) -> std::io::Result<()> {
        let position = position.into();
        self.cursor = position;
        self.inner.set_cursor_position(position)
    }
    fn clear(&mut self) -> std::io::Result<()> {
        self.full_clears += 1;
        self.inner.clear()
    }
    fn clear_region(&mut self, clear_type: ratatui::backend::ClearType) -> std::io::Result<()> {
        if clear_type == ratatui::backend::ClearType::All {
            self.full_clears += 1;
        }
        self.inner.clear_region(clear_type)
    }
    fn size(&self) -> std::io::Result<ratatui::layout::Size> {
        self.inner.size()
    }
    fn window_size(&mut self) -> std::io::Result<ratatui::backend::WindowSize> {
        self.inner.window_size()
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Opening the panel moves the image, and replacing the image with text removes
/// it. Both erase only the preview: the file list and the status bar are never
/// cleared, and nothing of the image or the panel is left behind.
#[test]
fn an_image_moving_or_going_never_clears_the_whole_screen() {
    use trail::preview::graphics::{self, ImagePreview};
    use trail::preview::provider::PreviewContent;

    let dir = tempfile::tempdir().unwrap();
    let mut state = state_with_shell_profile(dir.path());
    let backend = ClearCounter {
        inner: TestBackend::new(WIDTH, HEIGHT),
        full_clears: 0,
        cursor: ratatui::layout::Position::default(),
        erased: Vec::new(),
    };
    let mut terminal = Terminal::new(backend).unwrap();

    let _guard = crate::graphics_lock();
    graphics::configure("iterm2", (7, 14));
    let source = image::RgbImage::from_pixel(400, 400, image::Rgb([200, 30, 30])).into();
    state.preview.content = PreviewContent::Image(ImagePreview::new(
        graphics::build(source).unwrap(),
        String::new(),
    ));
    trail::ui::render(&mut terminal, &mut state).unwrap();
    let first_frame_clears = terminal.backend().full_clears;

    terminal::handle_key(&mut state, &toggle());
    trail::ui::render(&mut terminal, &mut state).unwrap();
    terminal::handle_key(&mut state, &toggle());
    trail::ui::render(&mut terminal, &mut state).unwrap();
    state.preview.content = PreviewContent::Text(vec!["plain text".to_owned()]);
    trail::ui::render(&mut terminal, &mut state).unwrap();
    graphics::configure("auto", graphics::AUTO_CELL_SIZE);

    assert_eq!(
        terminal.backend().full_clears,
        first_frame_clears,
        "an image moving or going cleared the whole screen"
    );
    // The preview's top border, with its title and version badge, is row 0, and
    // its right border is the last column, since the preview is the rightmost pane.
    let erased = &terminal.backend().erased;
    assert!(!erased.is_empty(), "the image's cells were erased");
    assert!(
        erased.iter().all(|&(_, row, _)| row != 0),
        "the preview's top border was erased with the image: {erased:?}"
    );
    assert!(
        erased.iter().all(|&(x, _, width)| x + width < WIDTH),
        "the preview's right border was erased with the image: {erased:?}"
    );
    let buf = terminal.backend().inner.buffer();
    let screen: String = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .map(|(x, y)| buf[(x, y)].symbol())
        .collect();
    assert!(screen.contains("plain text"), "the text preview is drawn");
    assert!(
        !screen.contains('\x1b') && !screen.contains('\u{250c}'),
        "the image or the panel was left on screen"
    );
}
