//! UI rendering: draws the three-panel layout (nav, preview, status bar), and
//! the terminal panel beneath the first two when it is open.
//!
//! Corresponds to the architecture doc's UI thread rendering responsibility.
//! `render()` is the single entry point called once per tick when `state.dirty`
//! is set. The function is generic over the backend ([`EraseCells`]) so that
//! tests can pass a `TestBackend` without a real terminal.

mod messages_panel;
pub mod nav_panel;
mod preview_panel;
mod status_bar;
mod tab_panel;
mod terminal_panel;
mod theme;

pub use tab_panel::MIN_ROWS as TAB_PANEL_MIN_ROWS;

/// The colour a `[theme]` value names, for text printed outside the TUI, such
/// as the exit summary's warnings. An unknown name reads as the terminal's
/// default, as it does on screen.
pub fn theme_colour(value: &str) -> ratatui::style::Color {
    theme::parse_color(value)
}

use ratatui::backend::{Backend, CrosstermBackend, TestBackend};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Constraint, Direction, Layout, Position, Rect};
use ratatui::Terminal;
use std::io::{self, Write};

/// A backend that can blank a run of cells in place, which is how an image is
/// erased without touching the cells beside it.
///
/// [`render`] needs it: erasing to the end of the line (`EL`) also blanked the
/// preview's right border on every image row, which blinked.
pub trait EraseCells: Backend {
    /// Blanks `width` cells from the cursor rightwards, leaving the cursor where
    /// it is: `ECH`. Like `EL`, a real erase, so it removes an image placement.
    ///
    /// # Errors
    /// Whatever writing to the terminal fails with.
    fn erase_cells(&mut self, width: u16) -> io::Result<()>;

    /// Writes `sequence` as it is at the cursor and flushes it: an image held
    /// back from the frame (see [`hold_back_image`]). Does nothing by default,
    /// which is right for a test backend that draws no images.
    ///
    /// # Errors
    /// Whatever writing to the terminal fails with.
    fn write_sequence(&mut self, _sequence: &str) -> io::Result<()> {
        Ok(())
    }
}

impl<W: Write> EraseCells for CrosstermBackend<W> {
    fn erase_cells(&mut self, width: u16) -> io::Result<()> {
        if width == 0 {
            return Ok(());
        }
        write!(self, "\x1b[{width}X")
    }

    fn write_sequence(&mut self, sequence: &str) -> io::Result<()> {
        self.write_all(sequence.as_bytes())?;
        Write::flush(self)
    }
}

/// Blanks the cells in the test buffer, so tests see what a terminal would.
impl EraseCells for TestBackend {
    fn erase_cells(&mut self, width: u16) -> io::Result<()> {
        let Position { x, y } = self.get_cursor_position()?;
        let blank = Cell::default();
        let right = x.saturating_add(width).min(self.size()?.width);
        self.draw((x..right).map(|column| (column, y, &blank)))?;
        // `draw` moves the cursor along; ECH does not.
        self.set_cursor_position(Position { x, y })
    }
}

use crate::app::mode::Mode;
use crate::app::state::{AppState, PreviewSlot, ScreenMemory};
use crate::preview::provider::PreviewContent;

/// Where each panel goes this frame.
#[derive(Debug, Clone, Copy)]
struct Panes {
    nav: Rect,
    preview: Rect,
    /// `None` while the terminal panel is closed.
    terminal: Option<Rect>,
    /// `None` while the tab panel is closed, or there is no room to draw it.
    tabs: Option<Rect>,
    status: Rect,
    /// False while a maximized terminal panel, or a tab panel that has reached
    /// the top, leaves no room for the file list and the preview, which are then
    /// not drawn at all.
    files_shown: bool,
    /// Rows for the file list and preview before the tab panel takes any.
    file_area_rows: u16,
}

impl Panes {
    /// Lays the panels out in `area`.
    ///
    /// Separate from the draw because the preview's position has to be known
    /// before it: the screen can only be cleared between frames.
    fn new(area: Rect, state: &AppState) -> Panes {
        let outer = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(1),    // main area (nav + preview)
                Constraint::Length(1), // status bar
            ])
            .split(area);

        let terminal_rows = state.terminal.is_visible().then(|| {
            crate::terminal::panel_rows(
                outer[0].height,
                state.config.terminal.height,
                state.terminal.is_maximized(),
            )
        });
        // The tab panel's rows come off the file area only. An open terminal
        // panel moves up and keeps its size: if it gave up rows too, every `t`
        // would resize its shells and reflow their output.
        let file_area_rows = outer[0]
            .height
            .saturating_sub(terminal_rows.unwrap_or_default());
        let tab_rows = matches!(state.mode, Mode::Tabs { .. })
            .then(|| tab_panel::rows(state.tab_manager.len(), file_area_rows))
            .flatten();

        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(terminal_rows.unwrap_or_default()),
                Constraint::Length(tab_rows.unwrap_or_default()),
            ])
            .split(outer[0]);
        let main = split[0];

        let inner = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(40), // navigation panel
                Constraint::Percentage(60), // preview panel
            ])
            .split(main);

        Panes {
            nav: inner[0],
            preview: inner[1],
            terminal: terminal_rows.map(|_| split[1]),
            tabs: tab_rows.map(|_| split[2]),
            status: outer[1],
            files_shown: main.height > 0,
            file_area_rows,
        }
    }
}

/// Records where the current image is about to be drawn, returning whether the
/// screen must be cleared first because it moved or has only just arrived.
///
/// See [`crate::preview::graphics::ImagePreview::placed_at`] for why. Half-blocks
/// repaint every cell they use, so they never ask for a clear.
fn image_needs_clear(slot: &mut PreviewSlot, pane: Option<Rect>) -> bool {
    let PreviewContent::Image(image) = &mut slot.content else {
        return false;
    };
    let moved = pane.is_some() && image.placed_at != pane;
    image.placed_at = pane;
    moved && image.draws_over_cells
}

/// Draws all three panels into the terminal frame.
///
/// The layout splits the screen into a top region (nav + preview side by side)
/// and a bottom status bar. The top region is split 40/60 between the
/// navigation panel and the preview panel. An open terminal panel takes the
/// bottom `[terminal] height` percent of the top region, or all of it when
/// maximized — in which case the file list and preview are not drawn. An open tab
/// panel sits directly above the status bar, taking its rows from the file area.
///
/// This function does **not** clear `state.dirty`; the caller (`main.rs`)
/// is responsible for setting it to `false` after a successful render so
/// that the invariant is visible at the event-loop level.
///
/// Generic over the backend so that integration tests can use
/// `ratatui::backend::TestBackend` without a real terminal; any backend has to
/// implement [`EraseCells`] as well, to erase an image exactly.
///
/// Takes `state` mutably because an image preview owns encoder state that
/// `ratatui-image` re-encodes whenever the preview pane changes size.
pub fn render<B: EraseCells>(terminal: &mut Terminal<B>, state: &mut AppState) -> io::Result<()> {
    // An inline image is drawn by the *terminal*, not by ratatui: the protocol
    // sequence places a picture that the cell diff knows nothing about and
    // therefore cannot erase. Erasing the panes an image leaves or arrives in is
    // what keeps a placement from sitting under the next preview.
    //
    // Only the image's part of those panes. Clearing the whole screen for it, as v1.12.2 did, blanked
    // and repainted the file list and the status bar too, and that was the flash
    // on `.`, `R`, sorting and opening a panel while an image was showing.
    let size = terminal.size()?;
    let area = Rect::new(0, 0, size.width, size.height);
    let panes = Panes::new(area, state);
    let drawing_image = panes.files_shown
        && matches!(&state.preview.content, PreviewContent::Image(image) if image.draws_over_cells);
    let placed_anew = image_needs_clear(
        &mut state.preview,
        panes.files_shown.then_some(panes.preview),
    );
    let mut erase: Vec<Rect> = Vec::new();
    let previous = state.screen.image_pane;
    if placed_anew || (previous.is_some() && !drawing_image) {
        erase.extend(previous);
        if placed_anew && previous != Some(panes.preview) {
            erase.push(panes.preview);
        }
    }
    state.screen.image_pane = drawing_image.then_some(panes.preview);
    // Every cell is drawn again on a new size, or after a clear (ratatui then
    // has no last frame), so a held-back image must be sent again too.
    let redraws_all = state
        .screen
        .last_frame
        .as_ref()
        // `map_or`, not `is_none_or`, which is newer than the minimum Rust.
        .map_or(true, |frame| frame.area != area);
    if !erase.is_empty() {
        erase_panes(terminal, &mut state.screen, area, &erase)?;
    }
    let hold_back = holds_back_images();
    let mut held: Option<(Position, String)> = None;

    let completed = terminal.draw(|frame| {
        // Laid out again from the frame's own area. The size read above comes from
        // a separate query, and if the terminal was resized in between, a layout
        // made from it writes past the frame's buffer, which panics.
        let panes = Panes::new(frame.area(), state);
        state.file_area_rows = panes.file_area_rows;
        // The window shrank, or a shell was maximized, with the panel open.
        // Otherwise the keys would go on driving a selector nobody can see.
        if matches!(state.mode, Mode::Tabs { .. }) && panes.tabs.is_none() {
            state.mode = Mode::Navigation;
        }
        status_bar::draw(frame, panes.status, state);
        if let Some(panel) = panes.terminal {
            terminal_panel::draw(frame, panel, state);
        }
        if let Some(panel) = panes.tabs {
            tab_panel::draw(frame, panel, state);
        }
        if !panes.files_shown {
            return;
        }

        // The panel's scroll position is decided here rather than inside the
        // panel because it outlives the frame: the panel borrows `state` only
        // to read, and this is where the pane height is first known.
        let listed = state.filtered_count();
        let nav_offset = crate::app::scroll::NavScroll::update(
            &mut state.nav_scroll,
            &state.cwd,
            state.selected,
            listed,
            usize::from(panes.nav.height.saturating_sub(2)),
            state.config.navigation.scroll_margin,
        );
        nav_panel::draw(frame, panes.nav, state, nav_offset);
        // Drawn last: it borrows `state` mutably, so the read-only panels above
        // must have finished with it.
        preview_panel::draw(frame, panes.preview, state);
        if hold_back {
            held = hold_back_image(frame.buffer_mut(), preview_panel::image_area(panes.preview));
        }
        if state.messages_open {
            messages_panel::draw(frame, panes.nav, state);
        }
    })?;
    state.screen.last_frame = Some(remembered(completed.buffer));

    // The held-back image, in a write of its own after the frame, with the
    // cursor on its cell; and only when it is new, or was erased or redrawn.
    match held {
        Some((at, sequence)) => {
            let key = (at, hash_of(&sequence));
            if !erase.is_empty() || redraws_all || state.screen.image_sent != Some(key) {
                let backend = terminal.backend_mut();
                backend.set_cursor_position(at)?;
                backend.write_sequence(&sequence)?;
                state.screen.image_sent = Some(key);
            }
        }
        None => state.screen.image_sent = None,
    }
    Ok(())
}

/// Whether image sequences are held back from the frame and written after it:
/// on Windows, for the iTerm2 protocol.
///
/// Behind the Windows console layer (ConPTY), text is repainted from the
/// layer's own copy of the screen, but an image sequence it does not know is
/// passed straight through, at whatever spot its own cursor is on at that
/// moment. Sent in the middle of a frame, the image landed at the end of the
/// frame instead, in the bottom-right corner, most of the time
/// (`docs/upcoming_features.md` §2.28.6). Sent after the frame has been
/// flushed, with the cursor moved onto the image's cell first, the layer has
/// finished repainting and its cursor is where the image belongs.
fn holds_back_images() -> bool {
    cfg!(windows)
        && crate::preview::graphics::active() == crate::preview::graphics::ImageProtocol::Iterm2
}

/// Takes the image sequence out of `area` in `buffer`, leaving its cell
/// skipped so ratatui writes nothing there, and returns it with its position.
fn hold_back_image(buffer: &mut Buffer, area: Rect) -> Option<(Position, String)> {
    let area = area.intersection(buffer.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = buffer.cell_mut((x, y))?;
            if cell.symbol().starts_with('\x1b') {
                let sequence = cell.symbol().to_owned();
                cell.set_symbol(" ");
                cell.set_skip(true);
                return Some((Position { x, y }, sequence));
            }
        }
    }
    None
}

/// A cheap fingerprint of an image sequence, to tell whether it changed.
fn hash_of(sequence: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    sequence.hash(&mut hasher);
    hasher.finish()
}

/// Erases the image area of each preview pane in `panes` from the screen and makes
/// the next draw repaint it, leaving every other cell as it is.
///
/// Only [`preview_panel::image_area`] is erased: the pane's border, the titles on
/// it and the caption stay on screen, so nothing but the image blinks. Each row of
/// the area is erased across exactly its width ([`EraseCells`]); erasing to the end
/// of the line, as before, took the right border along. The erase has to be a real
/// one, like a full clear, since that is what removes an image placement; ratatui
/// never writes to the cells an image reserves.
///
/// ratatui then has to repaint what was erased, though its record of the last
/// frame says those cells already hold their content. That record is private, so
/// it is replaced: the renderer's own copy of the last frame, with the erased
/// cells blanked, becomes the frame ratatui diffs against. With no copy, or one
/// of another size, this falls back to clearing the screen.
fn erase_panes<B: EraseCells>(
    terminal: &mut Terminal<B>,
    memory: &mut ScreenMemory,
    area: Rect,
    panes: &[Rect],
) -> io::Result<()> {
    let Some(mut screen) = memory.last_frame.take().filter(|frame| frame.area == area) else {
        return terminal.clear();
    };
    let backend = terminal.backend_mut();
    for pane in panes {
        let pane = preview_panel::image_area(*pane).intersection(area);
        for y in pane.top()..pane.bottom() {
            backend.set_cursor_position(Position { x: pane.x, y })?;
            backend.erase_cells(pane.width)?;
            for x in pane.left()..pane.right() {
                screen[(x, y)].reset();
            }
        }
    }
    backend.flush()?;
    // The buffer about to be drawn into becomes this copy, and `swap_buffers`
    // makes it the one diffed against, handing over a cleared buffer to draw into.
    *terminal.current_buffer_mut() = screen;
    terminal.swap_buffers();
    Ok(())
}

/// A copy of a drawn frame, for [`erase_panes`], with every image sequence
/// replaced by a blank cell.
///
/// An image's sequence sits in one cell and can run to megabytes; the copy only
/// stands for what the screen holds outside the panes being erased, and an image
/// is always inside them.
fn remembered(frame: &Buffer) -> Buffer {
    let mut copy = Buffer::empty(frame.area);
    for (kept, cell) in copy.content.iter_mut().zip(&frame.content) {
        if !cell.symbol().starts_with('\x1b') {
            kept.clone_from(cell);
        }
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_back_image_leaves_its_cell_skipped() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 10));
        let sequence = "\x1b]1337;File=inline=1:AAAA\x07";
        if let Some(cell) = buffer.cell_mut((5, 3)) {
            cell.set_symbol(sequence);
        }

        let held = hold_back_image(&mut buffer, Rect::new(2, 1, 10, 6));

        assert_eq!(held, Some((Position { x: 5, y: 3 }, sequence.to_owned())));
        let cell = buffer.cell((5, 3)).unwrap();
        assert!(cell.skip, "ratatui must write nothing there");
        assert_eq!(cell.symbol(), " ");
        // Nothing to hold back outside the image area.
        assert_eq!(hold_back_image(&mut buffer, Rect::new(0, 0, 4, 4)), None);
    }
}
