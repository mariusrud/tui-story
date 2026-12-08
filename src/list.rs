//! The list overlay (feature `list`): the one cursor, scroll and close the Enter menu, help,
//! settings and jobs lists share (spec story 25). [`List`] is the state and its keys, with no
//! drawing; [`draw`] and [`draw_lines`] are the default drawing an app may use or replace.

use std::ops::Range;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::keys::{Exit, Row, Universal, exit, lookup, normalise};
use crate::theme::Theme;

/// What a key did to a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<A> {
    /// The cursor moved, or a moving key met an end.
    Moved,
    /// Enter on the row at this index.
    Pick(usize),
    /// Close the overlay (`esc`, or one of the overlay's own closing verbs).
    Close,
    /// Quit the app (the table's quit keys).
    Quit,
    /// A live key of the app's table the list doesn't use: the overlay's to handle.
    Other(A),
    /// A key that does nothing here.
    Nothing,
}

/// A cursor over `len` rows, some of which may be gaps (separators) it never rests on, and the
/// first row shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct List {
    len: usize,
    sel: usize,
    top: usize,
    /// The height last shown, for half-page moves.
    page: usize,
    gaps: Vec<usize>,
    closes: Vec<Universal>,
}

impl List {
    /// A list of `len` rows, the cursor on the first.
    pub fn new(len: usize) -> List {
        List { len, page: 10, ..List::default() }
    }

    /// Rows the cursor skips (a menu's separators).
    pub fn with_gaps(mut self, gaps: &[usize]) -> List {
        self.gaps = gaps.to_vec();
        self.sel = self.first().unwrap_or(0);
        self
    }

    /// Universal verbs that close this overlay besides `esc`: `?` for help, `h` for a menu.
    pub fn closing(mut self, verbs: &[Universal]) -> List {
        self.closes = verbs.to_vec();
        self
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The cursor's row, or none in an empty list.
    pub fn selected(&self) -> Option<usize> {
        (self.len > 0 && !self.gaps.contains(&self.sel)).then_some(self.sel)
    }

    /// Puts the cursor on row `i` (clamped to the list; a gap moves it to the next row).
    pub fn select(&mut self, i: usize) {
        self.sel = i.min(self.len.saturating_sub(1));
        if self.gaps.contains(&self.sel) {
            self.step(true, 1);
        }
    }

    /// The list changed length: the cursor stays where it was, inside the list.
    pub fn set_len(&mut self, len: usize) {
        self.len = len;
        self.select(self.sel);
    }

    fn stop(&self, i: usize) -> bool {
        i < self.len && !self.gaps.contains(&i)
    }

    fn first(&self) -> Option<usize> {
        (0..self.len).find(|&i| self.stop(i))
    }

    fn last(&self) -> Option<usize> {
        (0..self.len).rev().find(|&i| self.stop(i))
    }

    /// Moves `n` rows down (or up), counting only rows the cursor may rest on, stopping at the ends.
    fn step(&mut self, down: bool, n: usize) {
        for _ in 0..n {
            let next = if down {
                (self.sel + 1..self.len).find(|&i| self.stop(i))
            } else {
                (0..self.sel).rev().find(|&i| self.stop(i))
            };
            match next {
                Some(i) => self.sel = i,
                None => break,
            }
        }
    }

    /// One key, by the rule every list overlay shares: the quit/escape rule first
    /// ([`crate::keys::exit`]), then the contract's moves (`j`/`k`/arrows, `g`/`G`, Ctrl-D/U and any
    /// extra keys the table gives those verbs), Enter to pick, the overlay's own closing verbs, and
    /// anything else back as the table's live action.
    pub fn key<A: Copy>(&mut self, table: &[Row<A>], k: KeyEvent, live: impl Fn(A) -> bool) -> Step<A> {
        match exit(table, k, false) {
            Some(Exit::Quit) => return Step::Quit,
            Some(Exit::Close) => return Step::Close,
            None => {}
        }
        let mut key = normalise(k);
        key.mods.remove(KeyModifiers::SUPER);
        // The table's row first (it may add keys to a verb), else the contract's own verb.
        let verb = table.iter().find(|r| r.verb.is_some() && r.keys().any(|x| x == key)).and_then(|r| r.verb);
        let half = (self.page / 2).max(1);
        match verb.or_else(|| Universal::of(key)) {
            Some(Universal::Up) => self.step(false, 1),
            Some(Universal::Down) => self.step(true, 1),
            Some(Universal::HalfUp) => self.step(false, half),
            Some(Universal::HalfDown) => self.step(true, half),
            Some(Universal::Top) => self.sel = self.first().unwrap_or(0),
            Some(Universal::Bottom) => self.sel = self.last().unwrap_or(0),
            Some(Universal::Menu) => return self.selected().map_or(Step::Nothing, Step::Pick),
            Some(v) if self.closes.contains(&v) => return Step::Close,
            _ => return lookup(table, k, live).map_or(Step::Nothing, Step::Other),
        }
        Step::Moved
    }

    /// The rows that fit in `height`, scrolled so the cursor shows. Drawing calls it; it also sets
    /// what half a page is.
    pub fn window(&mut self, height: usize) -> Range<usize> {
        self.page = height.max(1);
        if self.sel < self.top {
            self.top = self.sel;
        } else if self.sel >= self.top + self.page {
            self.top = self.sel + 1 - self.page;
        }
        self.top = self.top.min(self.len.saturating_sub(self.page));
        self.top..(self.top + self.page).min(self.len)
    }
}

/// The default drawing of a list of plain rows: the rows that fit, the cursor's row in the theme's
/// selected style across the whole width, the rest in its text style.
pub fn draw<T: AsRef<str>>(f: &mut Frame, area: Rect, list: &mut List, rows: &[T], theme: &Theme) {
    let lines = rows.iter().map(|r| Line::styled(r.as_ref().to_string(), theme.text)).collect();
    draw_lines(f, area, list, lines, theme);
}

/// The default drawing of a list of already-styled lines (a menu row with its key in bold): the
/// cursor's row is patched with the theme's selected style and padded to the full width.
pub fn draw_lines(f: &mut Frame, area: Rect, list: &mut List, rows: Vec<Line<'_>>, theme: &Theme) {
    let window = list.window(area.height as usize);
    let sel = list.selected();
    let lines: Vec<Line> = rows
        .into_iter()
        .enumerate()
        .skip(window.start)
        .take(window.len())
        .map(|(i, line)| {
            if Some(i) == sel {
                let pad = (area.width as usize).saturating_sub(line.width());
                let mut line = line.patch_style(theme.selected);
                line.spans.push(" ".repeat(pad).into());
                line.style(theme.selected)
            } else {
                line
            }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}
