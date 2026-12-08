//! What the default drawings of the overlays share: a centred box with a border and a title.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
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

/// [`frame`], with an overlay's own keys on its bottom border: each key in the theme's key style and
/// what it does in its dim style.
pub fn frame_with_keys(f: &mut Frame, r: Rect, title: &str, keys: &[(&str, &str)], theme: &Theme) -> Rect {
    let inner = frame(f, r, title, theme);
    let mut spans = vec![Span::raw(" ")];
    for (i, (k, what)) in keys.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", theme.dim));
        }
        spans.push(Span::styled(k.to_string(), theme.key));
        spans.push(Span::styled(format!(" {what}"), theme.dim));
    }
    spans.push(Span::raw(" "));
    let bottom = Rect { x: r.x + 1, y: r.bottom().saturating_sub(1), width: r.width.saturating_sub(2), height: 1 };
    if r.height >= 2 {
        f.render_widget(Line::from(spans), bottom);
    }
    inner
}

/// The width [`frame_with_keys`] needs to show `keys` whole.
pub fn keys_width(keys: &[(&str, &str)]) -> usize {
    use unicode_width::UnicodeWidthStr;
    keys.iter().map(|(k, w)| k.width() + w.width() + 3).sum::<usize>() + 2
}

/// A field's [`View`](crate::field::View) as spans in `base`, its selected columns in the theme's
/// selected style over it: how any app draws a [`Field`](crate::Field) with its selection showing.
pub fn field_spans(v: &crate::field::View, base: ratatui::style::Style, theme: &Theme) -> Vec<Span<'static>> {
    use unicode_segmentation::UnicodeSegmentation;
    use unicode_width::UnicodeWidthStr;
    let mut col = 0;
    v.text
        .graphemes(true)
        .map(|g| {
            let selected = v.selected.as_ref().is_some_and(|s| s.contains(&col));
            col += g.width();
            Span::styled(g.to_string(), if selected { base.patch(theme.selected) } else { base })
        })
        .collect()
}
