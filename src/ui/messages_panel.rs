//! The `:messages` list: the session's last messages, newest at the bottom,
//! drawn over the navigation pane until the next key.
//!
//! Over the navigation pane rather than the preview, since an inline image in
//! the preview is drawn by the terminal above any text, and would hide it.

use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::messages;
use crate::app::state::{AppState, NoticeLevel};
use crate::preview::provider::sanitize;
use crate::ui::theme;

/// Draws the list over `area`, keeping the newest messages when it does not
/// all fit.
pub(super) fn draw(frame: &mut Frame, area: Rect, state: &AppState) {
    let styles = theme::resolve(&state.config.theme);
    let inner_rows = usize::from(area.height.saturating_sub(2));
    let total = state.messages.entries().len();
    let lines: Vec<Line> = state
        .messages
        .entries()
        .skip(total.saturating_sub(inner_rows))
        .map(|entry| {
            let style = match entry.level {
                NoticeLevel::Error => styles.error,
                NoticeLevel::Info => styles.normal,
            };
            Line::from(Span::styled(sanitize(&messages::line(entry)), style))
        })
        .collect();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(styles.border)
        .title(" messages — any key closes ");
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}
