use std::ops::Range;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::meters::filled;
use super::{NONE, Tones, UNKNOWN, cells, cut, cut_figure, known, sum, word};

/// What a column holds, by which it is aligned and given room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A mark of one cell, which has to tell by its shape what it tells by its colour.
    Status,
    /// Words, cut where they are too long.
    Text,
    /// A small square for each place, or their number where the squares don't fit.
    Slots,
    /// An amount beside those of the other rows. It takes the width that the other columns leave.
    Bar,
    /// An amount out of so much.
    Meter,
    /// A figure, at the right of its column.
    Amount,
    /// How long or when, at the right of its column.
    Time,
}

/// A property that the rows show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    kind: Kind,
    rank: u8,
}

impl Column {
    /// The columns of the lowest `rank` give way first, and of one rank the rightmost. One always stays.
    pub fn new(kind: Kind, rank: u8) -> Column {
        Column { kind, rank }
    }
}

/// What a row has in one column.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub enum Cell<'a> {
    /// The row has no such thing.
    #[default]
    Nothing,
    Unknown,
    Said(Span<'a>),
    /// Full squares and hollow ones, for [`Kind::Slots`].
    Slots {
        full: u32,
        hollow: u32,
        style: Style,
    },
    /// For [`Kind::Bar`]: the longest of the column fills it.
    Bar(f64, Style),
    /// For [`Kind::Meter`]: a share up to 1.
    Meter(f64, Style),
}

impl<'a> Cell<'a> {
    pub fn said(said: impl Into<Span<'a>>) -> Self {
        Cell::Said(said.into())
    }
}

/// Rows of properties, a line each, in columns that share out the width and give way where it is short.
///
/// Which row is chosen is not its matter: [`crate::list::draw_lines`] draws [`Rows::lines`] with the cursor of a
/// [`crate::list::List`]. As a widget it draws the first rows, and where it has two lines or more,
/// the last says how many others there are.
#[derive(Debug, Clone)]
pub struct Rows<'a> {
    columns: Vec<Column>,
    rows: Option<Vec<Vec<Cell<'a>>>>,
    tones: Tones,
}

impl<'a> Rows<'a> {
    /// The columns in their order, and for each row a cell for each of them.
    pub fn new(columns: impl Into<Vec<Column>>, rows: impl Into<Option<Vec<Vec<Cell<'a>>>>>) -> Self {
        let mut rows = rows.into();
        for cell in rows.iter_mut().flatten().flatten() {
            if let Cell::Bar(amount, _) | Cell::Meter(amount, _) = cell
                && known(*amount).is_none()
            {
                *cell = Cell::Unknown;
            }
        }
        Rows { columns: columns.into(), rows, tones: Tones::default() }
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, _width: u16) -> u16 {
        self.rows.as_ref().map_or(1, |rows| rows.len().clamp(1, u16::MAX.into()) as u16)
    }

    /// The cells of each column in a line `width` wide, `None` for one that gave way.
    pub fn places(&self, width: u16) -> Vec<Option<Range<u16>>> {
        let rooms: Vec<(u16, u16)> = (0..self.columns.len()).map(|nth| self.room(nth)).collect();
        let mut kept: Vec<usize> = (0..self.columns.len()).collect();
        let is_status = |nth: usize| self.columns[nth].kind == Kind::Status;
        let gaps = |kept: &[usize]| kept.len().saturating_sub(1) as u16 * GAP;
        while kept.len() > 1 && sum(kept.iter().map(|nth| rooms[*nth].0)).saturating_add(gaps(&kept)) > width {
            let first = (0..kept.len()).min_by_key(|at| (self.columns[kept[*at]].rank, std::cmp::Reverse(*at)));
            kept.remove(first.unwrap_or(0));
        }
        let mut wide: Vec<u16> = rooms.iter().map(|room| room.0).collect();
        let mut spare = width.saturating_sub(sum(kept.iter().map(|nth| wide[*nth])).saturating_add(gaps(&kept)));
        let order = |nth: &usize| match self.columns[*nth].kind {
            Kind::Slots => 0,
            Kind::Text => 2,
            _ => 1,
        };
        let mut by_need = kept.clone();
        by_need.sort_by_key(order);
        for nth in by_need {
            let more = rooms[nth].1.saturating_sub(wide[nth]);
            let more = match self.columns[nth].kind {
                Kind::Slots if more > spare => 0,
                _ => more.min(spare),
            };
            wide[nth] += more;
            spare -= more;
        }
        if let Some(bar) = kept.iter().find(|nth| self.columns[**nth].kind == Kind::Bar) {
            wide[*bar] += std::mem::take(&mut spare);
        }
        let shared = kept.iter().rev().skip(1).filter(|nth| !is_status(**nth)).count() as u16;
        let mut places = vec![None; self.columns.len()];
        let mut x = 0;
        for (at, nth) in kept.iter().enumerate() {
            let is_last = at + 1 == kept.len();
            if is_last && at > 0 {
                match self.columns[*nth].kind {
                    Kind::Text => wide[*nth] = width - x,
                    Kind::Amount | Kind::Time => x = width - wide[*nth],
                    _ => {}
                }
            }
            places[*nth] = Some(x.min(width)..(x + wide[*nth]).min(width));
            let more = if is_status(*nth) { 0 } else { spare.checked_div(shared).unwrap_or(0) };
            x += wide[*nth] + GAP + more;
        }
        places
    }

    fn cells(&self, nth: usize) -> impl Iterator<Item = &Cell<'a>> {
        self.rows.iter().flatten().filter_map(move |row| row.get(nth))
    }

    /// The least cells of a column, and those it has where there is room.
    fn room(&self, nth: usize) -> (u16, u16) {
        let kind = self.columns[nth].kind;
        let widest = self.cells(nth).map(Cell::width).max().unwrap_or(0);
        match kind {
            Kind::Status => (widest.max(1), widest.max(1)),
            Kind::Text => (widest.min(LEAST_WORD), widest.max(12)),
            Kind::Slots => (self.cells(nth).map(|cell| cells(&cell.number())).max().unwrap_or(0), widest.max(8)),
            Kind::Bar | Kind::Meter => (4, 10),
            Kind::Amount => (widest, widest.max(4)),
            Kind::Time => (widest, widest.max(7)),
        }
    }

    /// Each row as a line `width` wide. Without rows one line says so, or that they aren't known.
    pub fn lines(&self, width: u16) -> Vec<Line<'static>> {
        let Some(rows) = &self.rows else { return vec![Line::styled(word(UNKNOWN, width), self.tones.unknown)] };
        if rows.is_empty() {
            return vec![Line::styled(word(NONE, width), self.tones.dim)];
        }
        let places = self.places(width);
        let widest = |nth: usize| self.cells(nth).map(Cell::width).max().unwrap_or(0);
        let longest = |nth: usize| {
            self.cells(nth)
                .fold(0.0, |most, cell| if let Cell::Bar(amount, _) = cell { amount.max(most) } else { most })
        };
        let columns: Vec<_> = places
            .into_iter()
            .enumerate()
            .filter_map(|(nth, place)| Some((nth, place?, widest(nth), longest(nth))))
            .collect();
        let line = |row: &Vec<Cell>| {
            let mut spans = Vec::new();
            let mut x = 0;
            for (nth, place, widest, longest) in &columns {
                let wide = place.end - place.start;
                let is_figure = matches!(self.columns[*nth].kind, Kind::Amount | Kind::Time);
                let drawn = |cell| self.drawn(cell, wide, (is_figure, *widest <= wide), *longest);
                let said = row.get(*nth).map_or_else(Vec::new, drawn);
                let used = said.iter().map(|span| span.width() as u16).sum::<u16>();
                let before = place.start.saturating_sub(x) + if is_figure { wide.saturating_sub(used) } else { 0 };
                spans.push(Span::raw(" ".repeat(before.into())));
                spans.extend(said);
                x += before + used;
            }
            Line::from(spans)
        };
        rows.iter().map(line).collect()
    }

    fn drawn(&self, cell: &Cell, wide: u16, (is_figure, is_whole): (bool, bool), longest: f64) -> Vec<Span<'static>> {
        let Tones { text, faint, unknown, .. } = self.tones;
        match cell {
            Cell::Nothing => Vec::new(),
            Cell::Unknown => vec![Span::styled(word(UNKNOWN, wide), unknown)],
            Cell::Said(said) => {
                let short = if is_figure { cut_figure(&said.content, wide) } else { cut(&said.content, wide) };
                vec![Span::styled(short, text.patch(said.style))]
            }
            Cell::Slots { style, .. } => {
                let said = if is_whole { cell.squares() } else { cut_figure(&cell.number(), wide) };
                vec![Span::styled(said, *style)]
            }
            Cell::Bar(amount, style) => {
                let filled = (amount / longest.max(f64::MIN_POSITIVE) * f64::from(wide)).ceil() as usize;
                vec![Span::styled("■".repeat(filled), *style)]
            }
            Cell::Meter(share, style) => {
                let full = filled(*share, wide);
                let empty = Span::styled("▫".repeat((wide - full).into()), faint);
                vec![Span::styled("▪".repeat(full.into()), *style), empty]
            }
        }
    }
}

impl Cell<'_> {
    /// The cells it would take whole. What isn't known and what fills its column make none wider.
    fn width(&self) -> u16 {
        match self {
            Cell::Said(said) => cells(&said.content),
            Cell::Slots { .. } => cells(&self.squares()),
            Cell::Unknown => 1,
            Cell::Nothing | Cell::Bar(..) | Cell::Meter(..) => 0,
        }
    }

    /// A gap after every second square, so that they can be counted at a glance. Their number where they are too many.
    fn squares(&self) -> String {
        let Cell::Slots { full, hollow, .. } = self else { return String::new() };
        let all = full.saturating_add(*hollow);
        if all > MOST_SQUARES {
            return self.number();
        }
        let square = |at: u32| {
            let gap = if at > 0 && at.is_multiple_of(2) { " " } else { "" };
            [gap, if at < *full { "▪" } else { "▫" }]
        };
        (0..all).flat_map(square).collect()
    }

    fn number(&self) -> String {
        match self {
            Cell::Slots { full, hollow: 0, .. } => full.to_string(),
            Cell::Slots { full, hollow, .. } => format!("{full}/{}", full.saturating_add(*hollow)),
            Cell::Unknown => "?".into(),
            _ => String::new(),
        }
    }
}

const GAP: u16 = 2;
const LEAST_WORD: u16 = 8;
const MOST_SQUARES: u32 = 24;

impl Widget for &Rows<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let high = usize::from(area.height);
        let mut lines = self.lines(area.width);
        if lines.len() > high && high > 1 {
            let more = format!("↓ {} more", lines.len() - (high - 1));
            let words = self.columns.iter().position(|column| column.kind != Kind::Status);
            let x = words.and_then(|nth| self.places(area.width)[nth].clone()).map_or(0, |place| place.start);
            lines.truncate(high - 1);
            lines.push(Line::styled(" ".repeat(x.into()) + &more, self.tones.dim));
        }
        Paragraph::new(lines).render(area.intersection(buf.area), buf);
    }
}
