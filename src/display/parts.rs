use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{NONE, Pen, Tones, cells, cut};

/// One part of a whole.
#[derive(Debug, Clone)]
pub struct Part<'a> {
    name: Cow<'a, str>,
    said: Cow<'a, str>,
    size: Option<f64>,
    shaded: f64,
    style: Option<Style>,
}

impl<'a> Part<'a> {
    /// `said` is its size in words. One of nothing is left out; one that isn't known is named without a place in the bar,
    /// and `said` has to say so.
    pub fn new(name: impl Into<Cow<'a, str>>, said: impl Into<Cow<'a, str>>, size: impl Into<Option<f64>>) -> Self {
        Part { name: name.into(), said: said.into(), size: size.into(), shaded: 0.0, style: None }
    }

    /// How much of its size is of a second kind, as what could be given back.
    pub fn shaded(mut self, size: f64) -> Self {
        self.shaded = size;
        self
    }

    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

/// A whole as a bar of its parts, and under it their names in the same order. In a low place the last names give
/// way to how many they are, and one line has names alone.
#[derive(Debug, Clone)]
pub struct Parts<'a> {
    all: Vec<Part<'a>>,
    tones: Tones,
}

impl<'a> Parts<'a> {
    pub fn new(all: impl IntoIterator<Item = Part<'a>>) -> Self {
        Parts { all: all.into_iter().filter(|part| part.size != Some(0.0)).collect(), tones: Tones::default() }
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, width: u16) -> u16 {
        1 + self.legend(width).last().map_or(0, |last| last.1 + 1)
    }

    /// The column, line and words of each part's name.
    fn legend(&self, width: u16) -> Vec<(u16, u16, String)> {
        let (mut x, mut y) = (0, 0);
        let place = |part: &Part| {
            let said = cut(&format!("{} {}", part.name, part.said), width.saturating_sub(2));
            let wide = 2 + cells(&said);
            if x > 0 && x + wide > width {
                (x, y) = (0, y + 1);
            }
            let at = (x, y, said);
            x += wide + APART;
            at
        };
        self.all.iter().map(place).collect()
    }

    /// The cells of each part, one at least.
    fn shares(&self, width: u16) -> Vec<u16> {
        let known = self.all.iter().filter(|part| part.size.is_some()).count() as u16;
        let wide = width.saturating_sub(known.saturating_sub(1));
        let whole: f64 = self.all.iter().filter_map(|part| part.size).sum();
        let share = |size: f64| (size / whole * f64::from(wide)).round() as u16;
        let mut shares: Vec<u16> = self.all.iter().map(|part| part.size.map_or(0, |size| share(size).max(1))).collect();
        for _ in wide..shares.iter().sum() {
            if let Some(widest) = shares.iter_mut().max() {
                *widest = (*widest).saturating_sub(1);
            }
        }
        shares
    }
}

const APART: u16 = 3;

impl Widget for &Parts<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut pen = Pen { buf, area };
        if self.all.is_empty() {
            pen.put(0, 0, NONE, self.tones.dim);
            return;
        }
        let tone = |part: &Part| part.style.unwrap_or(self.tones.strong);
        let has_bar = area.height > 1;
        if has_bar {
            let mut x = 0;
            for (part, cells) in self.all.iter().zip(self.shares(area.width)) {
                let Some(size) = part.size.filter(|_| cells > 0) else { continue };
                let shaded = (part.shaded / size * f64::from(cells)).round() as u16;
                let shaded = shaded.max(u16::from(part.shaded > 0.0)).min(cells);
                x = pen.put(x, 0, &"█".repeat((cells - shaded).into()), tone(part));
                x = pen.put(x, 0, &"▒".repeat(shaded.into()), tone(part)) + 1;
            }
        }
        let first = u16::from(has_bar);
        let mut legend = self.legend(area.width);
        let lines = area.height.saturating_sub(first);
        legend.retain(|(_, y, _)| *y < lines);
        let mut more = String::new();
        while legend.len() < self.all.len() && !legend.is_empty() {
            more = format!("+{}", self.all.len() - legend.len());
            let (x, _, said) = &legend[legend.len() - 1];
            if legend.len() == 1 || x + 2 + cells(said) + APART + cells(&more) <= area.width {
                break;
            }
            legend.pop();
        }
        let mut after = (0, 0);
        for (part, (x, y, said)) in self.all.iter().zip(&legend) {
            pen.put(*x, first + y, "■", tone(part));
            after = (pen.put(x + 2, first + y, said, self.tones.text) + APART, first + y);
        }
        pen.put(after.0.min(area.width.saturating_sub(cells(&more))), after.1, &more, self.tones.dim);
    }
}
