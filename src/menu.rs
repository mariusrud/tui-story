//! The Enter menu (feature `menu`, spec story 22): the context menu on whatever Enter was pressed
//! on. Each row is an action of the app's table, shown with its menu label and first key, and that key
//! chooses the row inside the menu. [`Menu`] is the state and keys, with no drawing; [`draw`] is the
//! default drawing.

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::draw::{frame, popup};
use crate::keys::{Row, Universal};
use crate::list::{self, List, Step};
use crate::theme::Theme;

/// What a key did to the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey<A> {
    /// Still open.
    Stay,
    /// Run this action on the menu's item; the menu is done.
    Chose(A),
    /// Closed (`esc`, or the parent key `h`/`←`).
    Close,
    /// Quit the app.
    Quit,
}

/// An open menu: its title (the item it is on), its rows (`None` a separator) and the cursor.
#[derive(Debug, Clone)]
pub struct Menu<A> {
    pub title: String,
    rows: Vec<Option<A>>,
    list: List,
}

impl<A: Copy + PartialEq> Menu<A> {
    /// A menu of `rows` in order, `None` a separator; the cursor on the first action. The app leaves
    /// out rows that don't apply to the item.
    pub fn new(title: impl Into<String>, rows: Vec<Option<A>>) -> Menu<A> {
        let gaps: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.is_none()).map(|(i, _)| i).collect();
        let list = List::new(rows.len()).with_gaps(&gaps).closing(&[Universal::Parent]);
        Menu { title: title.into(), rows, list }
    }

    pub fn rows(&self) -> &[Option<A>] {
        &self.rows
    }

    /// The highlighted action.
    pub fn selected(&self) -> Option<A> {
        self.list.selected().and_then(|i| self.rows[i])
    }

    /// A key: the list's moves, Enter chooses the highlighted row, a row's own key chooses that row
    /// when `live` says it applies, `esc` and the parent key close, the quit keys quit.
    pub fn key(&mut self, table: &[Row<A>], k: KeyEvent, live: impl Fn(A) -> bool) -> MenuKey<A> {
        let rows = &self.rows;
        match self.list.key(table, k, |a| live(a) && rows.contains(&Some(a))) {
            Step::Pick(i) => self.rows[i].filter(|&a| live(a)).map_or(MenuKey::Stay, MenuKey::Chose),
            Step::Other(a) => MenuKey::Chose(a),
            Step::Close => MenuKey::Close,
            Step::Quit => MenuKey::Quit,
            Step::Moved | Step::Nothing => MenuKey::Stay,
        }
    }
}

/// The default drawing: a centred box titled with the item, each row's label on the left and its
/// key on the right in the theme's key style, separators as rules, the cursor's row in the selected
/// style. Returns the cursor's row, where the terminal cursor may go.
pub fn draw<A: Copy + PartialEq>(
    f: &mut Frame,
    area: Rect,
    menu: &mut Menu<A>,
    table: &[Row<A>],
    theme: &Theme,
) -> Option<Position> {
    let row_of = |a: A| table.iter().find(|r| r.action == a);
    let cells: Vec<Option<(&str, String)>> = menu
        .rows
        .iter()
        .map(|r| {
            r.map(|a| {
                let row = row_of(a);
                let label = row.map_or("", |r| r.menu_label());
                let key = row.and_then(|r| r.keys().next()).map(|k| k.to_string()).unwrap_or_default();
                (label, key)
            })
        })
        .collect();
    let widest = cells.iter().flatten().map(|(l, k)| l.width() + k.width() + 6).max().unwrap_or(10);
    let w = widest.max(menu.title.width() + 6).max(24) as u16;
    let r = popup(area, w, menu.rows.len() as u16 + 2);
    let inner = frame(f, r, &menu.title, theme);
    let iw = inner.width as usize;
    let lines: Vec<Line> = cells
        .into_iter()
        .map(|c| match c {
            Some((label, key)) => {
                let pad = iw.saturating_sub(label.width() + key.width() + 2);
                Line::from(vec![
                    Span::styled(format!(" {label}{}", " ".repeat(pad)), theme.text),
                    Span::styled(key, theme.key),
                    Span::raw(" "),
                ])
            }
            None => Line::styled("─".repeat(iw), theme.dim),
        })
        .collect();
    list::draw_lines(f, inner, &mut menu.list, lines, theme);
    let top = menu.list.window(inner.height as usize).start;
    menu.list.selected().map(|i| Position::new(inner.x, inner.y + (i - top) as u16))
}
