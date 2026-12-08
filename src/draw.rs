//! What the default drawings of the overlays share: a centred box with a border and a title.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Span;
use ratatui::widgets::{Block, Borders, Clear};

use crate::theme::Theme;

/// A `w`×`h` box centred in `area`, no bigger than it.
pub fn popup(area: Rect, w: u16, h: u16) -> Rect {
    let (w, h) = (w.min(area.width), h.min(area.height));
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

/// Clears `r` and draws its border and title in the theme; returns the inside.
pub fn frame(f: &mut Frame, r: Rect, title: &str, theme: &Theme) -> Rect {
    f.render_widget(Clear, r);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border)
        .title(Span::styled(format!(" {title} "), theme.title));
    let inner = block.inner(r);
    f.render_widget(block, r);
    inner
}
