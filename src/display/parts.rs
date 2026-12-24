use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{NONE, Pen, Tones, UNKNOWN, cells, cut_figure, known, sum, word};

/// One part of a whole.
#[derive(Debug, Clone)]
pub struct Part<'a> {
    name: Cow<'a, str>,
    said: Cow<'a, str>,
    size: Option<f64>,
    shaded: Option<f64>,
    style: Option<Style>,
}

impl<'a> Part<'a> {
    /// `said` is its size in words. One of nothing is left out; one that isn't known is named without a place in the bar,
    /// and `said` has to say so.
    pub fn new(name: impl Into<Cow<'a, str>>, said: impl Into<Cow<'a, str>>, size: impl Into<Option<f64>>) -> Self {
        Part { name: name.into(), said: said.into(), size: known(size), shaded: Some(0.0), style: None }
    }

    /// How much of its size is of a second kind, as what could be given back. Where that isn't known its bar ends in `?`.
    pub fn shaded(mut self, size: impl Into<Option<f64>>) -> Self {
        self.shaded = known(size);
        self
    }

    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

/// A whole as a bar of its parts, and under it their names in the same order. In a low place the last names give
/// way to how many they are. One line has names alone, as has a width without a cell for each part.
#[derive(Debug, Clone)]
pub struct Parts<'a> {
    all: Option<Vec<Part<'a>>>,
    tones: Tones,
}

impl<'a> Parts<'a> {
    pub fn new(all: impl IntoIterator<Item = Part<'a>>) -> Self {
        let all = all.into_iter().filter(|part| part.size != Some(0.0)).collect();
        Parts { all: Some(all), tones: Tones::default() }
    }

    /// A whole of which not even the parts are known.
    pub fn unknown() -> Self {
        Parts { all: None, tones: Tones::default() }
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, width: u16) -> u16 {
        let all = self.all.as_deref().unwrap_or_default();
        let names = legend(all, width).last().map_or(1, |last| last.1 + 1);
        names + u16::from(shares(all, width).is_some())
    }
}

const APART: u16 = 3;

/// The column, line and words of each part's name.
fn legend(all: &[Part], width: u16) -> Vec<(u16, u16, String)> {
    let (mut x, mut y) = (0, 0);
    let place = |part: &Part| {
        let said = cut_figure(&format!("{} {}", part.name, part.said), width.saturating_sub(2));
        let wide = 2 + cells(&said);
        if x > 0 && x + wide > width {
            (x, y) = (0, y + 1);
        }
        let at = (x, y, said);
        x += wide + APART;
        at
    };
    all.iter().map(place).collect()
}

/// The cells of each part, one at least with a gap after it. `None` where the width has none for each.
fn shares(all: &[Part], width: u16) -> Option<Vec<u16>> {
    let count = all.iter().filter(|part| part.size.is_some()).count();
    if count == 0 || count * 2 - 1 > usize::from(width) {
        return None;
    }
    let wide = width - (count as u16 - 1);
    let whole: f64 = all.iter().filter_map(|part| part.size).sum();
    let share = |size: f64| ((size / whole * f64::from(wide)).round() as u16).max(1);
    let mut shares: Vec<u16> = all.iter().map(|part| part.size.map_or(0, share)).collect();
    for _ in wide..sum(shares.iter().copied()) {
        if let Some(widest) = shares.iter_mut().max() {
            *widest -= 1;
        }
    }
    Some(shares)
}

impl Widget for &Parts<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut pen = Pen { buf, area };
        let Tones { strong, text, dim, unknown, .. } = self.tones;
        let Some(all) = &self.all else {
            pen.put(0, 0, word(UNKNOWN, area.width), unknown);
            return;
        };
        if all.is_empty() {
            pen.put(0, 0, word(NONE, area.width), dim);
            return;
        }
        let tone = |part: &Part| part.style.unwrap_or(strong);
        let shares = shares(all, area.width).filter(|_| area.height > 1);
        let first = u16::from(shares.is_some());
        let mut x = 0;
        for (part, cells) in all.iter().zip(shares.unwrap_or_default()) {
            let Some(size) = part.size else { continue };
            let (shaded, glyph) = match part.shaded {
                Some(0.0) => (0, ""),
                Some(shaded) => ((shaded / size * f64::from(cells)).round().max(1.0) as u16, "▒"),
                None => (1, "?"),
            };
            let shaded = shaded.min(cells);
            x = pen.put(x, 0, &"█".repeat((cells - shaded).into()), tone(part));
            x = pen.put(x, 0, &glyph.repeat(shaded.into()), tone(part)) + 1;
        }
        let mut legend = legend(all, area.width);
        let lines = area.height.saturating_sub(first);
        legend.retain(|(_, y, _)| *y < lines);
        let mut more = (0, 0, String::new());
        while legend.len() < all.len() {
            let said = format!("+{}", all.len() - legend.len());
            let (x, y) = legend.last().map_or((0, 0), |(x, y, said)| (x + 2 + cells(said) + APART, *y));
            if x + cells(&said) <= area.width || legend.is_empty() {
                more = (x, y, said);
                break;
            }
            if y + 1 < lines {
                more = (0, y + 1, said);
                break;
            }
            legend.pop();
        }
        for (part, (x, y, said)) in all.iter().zip(&legend) {
            pen.put(*x, first + y, "■", tone(part));
            pen.put(x + 2, first + y, said, text);
        }
        pen.put(more.0, first + more.1, &more.2, dim);
    }
}
