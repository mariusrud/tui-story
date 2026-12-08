//! The key bar (feature `keybar`, spec stories 19 and 20): one row of at most [`MAX`] keys, the 7
//! that matter where you are, then `? keys`; `b` hides it. [`hints`] and [`KeyBar`] are the state
//! and keys, with no drawing; [`draw`] is the default drawing.

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::keys::{Row, Universal, lookup};
use crate::theme::Theme;

/// The most keys the bar shows: 7 and `? keys`.
pub const MAX: usize = 8;

/// One key on the bar and what it does here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub key: String,
    pub what: String,
}

impl Hint {
    /// A key the table doesn't hold: a dialog's or a field's own (`enter` save, `esc` cancel).
    pub fn raw(key: impl Into<String>, what: impl Into<String>) -> Hint {
        Hint { key: key.into(), what: what.into() }
    }
}

/// The bar for where you are: of the actions in `wanted` (most useful first, each with what it
/// does here), the first 7 that are live and have a key in `table`, then `? keys` if help is live.
/// A key is named by its row's first key.
pub fn hints<A: Copy + PartialEq>(table: &[Row<A>], live: impl Fn(A) -> bool, wanted: &[(A, &str)]) -> Vec<Hint> {
    let first = |a: A| table.iter().find(|r| r.action == a).and_then(|r| r.keys().next());
    let mut out: Vec<Hint> = wanted
        .iter()
        .filter(|(a, _)| live(*a))
        .filter_map(|&(a, what)| first(a).map(|k| Hint::raw(k.to_string(), what)))
        .take(MAX - 1)
        .collect();
    if let Some(help) = table.iter().find(|r| r.verb == Some(Universal::Help)).filter(|r| live(r.action))
        && let Some(k) = help.keys().next()
    {
        out.push(Hint::raw(k.to_string(), "keys"));
    }
    out
}

/// Whether the bar is shown. Shown until `b` hides it; an app that remembers the choice across runs
/// saves [`KeyBar::shown`] and restores it with [`KeyBar::show`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBar {
    shown: bool,
}

impl Default for KeyBar {
    fn default() -> KeyBar {
        KeyBar { shown: true }
    }
}

impl KeyBar {
    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn show(&mut self, on: bool) {
        self.shown = on;
    }

    pub fn toggle(&mut self) {
        self.shown = !self.shown;
    }

    /// The rows the bar takes in a layout: 1 shown, 0 hidden.
    pub fn height(&self) -> u16 {
        u16::from(self.shown)
    }

    /// Toggles the bar if `k` is the table's live key-bar verb (`b`); true if it was.
    pub fn key<A: Copy + PartialEq>(&mut self, table: &[Row<A>], k: KeyEvent, live: impl Fn(A) -> bool) -> bool {
        let Some(a) = lookup(table, k, live) else { return false };
        let ours = table.iter().any(|r| r.verb == Some(Universal::KeyBar) && r.action == a);
        if ours {
            self.toggle();
        }
        ours
    }
}

/// The default drawing: up to [`MAX`] hints, each key in the theme's key style and what it does in
/// its dim style. Where they don't fit the width, the least useful go first (from the end, before
/// the last, which is `? keys` when help is live), so no hint is cut in half.
pub fn draw(f: &mut Frame, area: Rect, hints: &[Hint], theme: &Theme) {
    let mut shown: Vec<&Hint> = hints.iter().take(MAX).collect();
    let width = |hs: &[&Hint]| hs.iter().map(|h| h.key.width() + h.what.width() + 4).sum::<usize>();
    while shown.len() > 1 && width(&shown) > usize::from(area.width) + 3 {
        shown.remove(shown.len() - 2);
    }
    let mut spans = Vec::new();
    for h in shown {
        spans.push(Span::styled(h.key.clone(), theme.key));
        spans.push(Span::styled(format!(" {}   ", h.what), theme.dim));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
