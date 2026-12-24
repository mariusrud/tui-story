use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::{Pen, Tones, UNKNOWN, cells};

/// An amount for each step of time as columns, the newest at the right. As high as its place: one line of it is columns
/// alone, without scale and ends.
#[derive(Debug, Clone)]
pub struct Chart<'a> {
    steps: Vec<Option<f64>>,
    part: Option<(Vec<f64>, Style)>,
    full: Option<(f64, Style)>,
    spread: bool,
    ends: Option<(Line<'a>, Line<'a>)>,
    tones: Tones,
}

impl<'a> Chart<'a> {
    /// The oldest first, however long a step is. A step that isn't known is dotted, one of nothing has a foot. Where not
    /// all have room, the oldest go.
    pub fn new(steps: impl IntoIterator<Item = Option<f64>>) -> Self {
        let steps = steps.into_iter().collect();
        Chart { steps, part: None, full: None, spread: false, ends: None, tones: Tones::default() }
    }

    /// How much of each step is of another kind (the failed of the runs), at the foot of its column. However little, it
    /// shows, so where both kinds share a cell the column reaches the top of that cell.
    pub fn part(mut self, part: impl IntoIterator<Item = f64>, style: Style) -> Self {
        self.part = Some((part.into_iter().collect(), style));
        self
    }

    /// A line where it is full, and the style of what goes beyond. The scale is then twice full, up to four times where a
    /// column is that high.
    pub fn full(mut self, at: f64, beyond: Style) -> Self {
        self.full = (at > 0.0).then_some((at, beyond));
        self
    }

    /// Shares the width out among the steps, which otherwise take a cell each.
    pub fn spread(mut self) -> Self {
        self.spread = true;
        self
    }

    /// What stands under the oldest and the newest step. Where both don't fit, the newest's gives way.
    pub fn ends(mut self, oldest: impl Into<Line<'a>>, newest: impl Into<Line<'a>>) -> Self {
        self.ends = Some((oldest.into(), newest.into()));
        self
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    /// The height it looks best at. It fills any.
    pub fn height(&self, _width: u16) -> u16 {
        6 + u16::from(self.ends.is_some())
    }
}

/// Eighths of a cell, from nothing to all of it.
const EIGHTHS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
/// The least width of the columns beside a scale.
const LEAST: u16 = 8;

/// A column in eighths of a cell: to where the part goes, from where it is beyond full, and its top.
struct Bar {
    part: u32,
    full: u32,
    top: u32,
    styles: [Style; 3],
}

impl Bar {
    fn style(&self, at: u32) -> Style {
        let [part, base, beyond] = self.styles;
        match at {
            _ if at < self.part => part,
            _ if at >= self.full => beyond,
            _ => base,
        }
    }

    /// What stands in the cell that begins at the eighth `foot`. It has two colours and none for what is left empty over
    /// them, so a column that ends a little beyond full ends at the line.
    fn cell(&self, foot: u32) -> Option<(&'static str, Style)> {
        let filled = self.top.checked_sub(foot).filter(|left| *left > 0)?.min(8);
        let low = self.style(foot);
        let is_part = foot < self.part;
        if is_part && low.fg.is_none() {
            return Some(("▒", low));
        }
        let split = (1..filled).find(|at| self.style(foot + at) != low);
        let Some(split) = split else { return Some((EIGHTHS[filled as usize], low)) };
        if !is_part && filled - split < (8 - split).div_ceil(2) {
            return Some((EIGHTHS[split as usize], low));
        }
        let glyph = EIGHTHS[split as usize];
        Some(match (low.fg, self.style(foot + split).fg) {
            (_, Some(high)) if high != Color::Reset => (glyph, low.bg(high)),
            // Only SGR 7 makes a ground of the terminal's own text colour: https://en.wikipedia.org/wiki/ANSI_escape_code#SGR
            (Some(part), _) if is_part => (glyph, low.fg(Color::Reset).bg(part).add_modifier(Modifier::REVERSED)),
            _ => (EIGHTHS[8], low),
        })
    }
}

fn figure(value: f64) -> String {
    if value >= 10.0 || value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") }
}

impl Widget for &Chart<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let mut pen = Pen { buf, area };
        let Tones { strong, dim, faint, unknown, .. } = self.tones;
        let ends = self.ends.as_ref().filter(|_| area.height > 1);
        let high = area.height - u16::from(ends.is_some());
        let count = self.steps.len().min(area.width.into()) as u16;

        let peak = |count: u16| {
            let shown = &self.steps[self.steps.len() - usize::from(count)..];
            shown.iter().flatten().copied().fold(0.0, f64::max)
        };
        let widest = match self.full {
            Some((full, _)) => (1..=4).map(|times| cells(&figure(full * f64::from(times)))).max().unwrap_or(0),
            None => cells(&figure(peak(count))),
        };
        let is_known = self.steps.iter().any(Option::is_some);
        let has_scale = high > 1 && is_known && area.width >= widest + 1 + LEAST;
        let side = if has_scale { widest + 1 } else { 0 };
        let wide = area.width - side;
        let count = count.min(wide);
        let peak = peak(count);
        let top = match self.full {
            Some((full, _)) => full * (peak / full).ceil().clamp(2.0, 4.0),
            None if peak > 0.0 => peak,
            None => 1.0,
        };
        let pitch = if self.spread { ((wide + 1) / count.max(1)).max(1) } else { 1 };
        let gap = u16::from(pitch > 1);
        let used = if self.spread && count > 0 { pitch * count - gap } else { wide };
        let (from, right) = (side, side + used);

        let steps = f64::from(high) * 8.0;
        let eighths = |value: f64| ((value / top * steps).ceil() as u32).min(u32::from(high) * 8);
        let full = self.full.map(|(full, _)| (full / top * steps).round() as u32);
        if !is_known {
            pen.put(0, 0, UNKNOWN, unknown);
        }
        if has_scale {
            let line = full.map(|full| (high - 1 - (full / 8) as u16, full % 8));
            if let (Some((y, rest)), Some((full, _))) = (line, self.full) {
                let mark = match rest {
                    0..=2 => "▁",
                    3..=5 => "─",
                    _ => "▔",
                };
                pen.put(from, y, &mark.repeat(used.into()), faint);
                pen.right(from - 1, y, &figure(full), dim);
            }
            if line.is_none_or(|(y, _)| y > 0) {
                pen.right(from - 1, 0, &figure(top), faint);
            }
        }
        let first = self.steps.len() - usize::from(count);
        for (nth, step) in self.steps.iter().enumerate().skip(first) {
            let is_newest = nth + 1 == self.steps.len();
            let x = right + gap - pitch * (self.steps.len() - nth) as u16;
            let cells = usize::from(pitch - gap);
            let Some(value) = *step else {
                if is_known {
                    pen.put(x, high - 1, &"·".repeat(cells), faint);
                }
                continue;
            };
            if value <= 0.0 {
                pen.put(x, high - 1, &EIGHTHS[1].repeat(cells), faint);
                continue;
            }
            let part = self.part.as_ref().and_then(|(part, style)| Some((*part.get(nth)?, *style)));
            let (part, part_style) = part.filter(|(part, _)| *part > 0.0).unwrap_or((0.0, dim));
            let beyond = self.full.filter(|(full, _)| value > *full).map(|(_, style)| style);
            let top = eighths(value).max(2);
            let bar = Bar {
                part: if part > 0.0 { eighths(part).clamp(1, top) } else { 0 },
                full: beyond.and(if high > 1 { full } else { Some(0) }).unwrap_or(u32::MAX),
                top,
                styles: [part_style, if is_newest { strong } else { dim }, beyond.unwrap_or(dim)],
            };
            for row in 0..high {
                let Some((glyph, style)) = bar.cell(u32::from(row) * 8) else { break };
                pen.put(x, high - 1 - row, &glyph.repeat(cells), style);
            }
        }
        if let Some((oldest, newest)) = ends {
            let from = if self.spread { from } else { 0 };
            let (left, wide) = (oldest.width() as u16, newest.width() as u16);
            let mut put = |x: u16, line: &Line, cells: u16| {
                let place = Rect::new(area.x + x, area.y + high, cells, 1).intersection(pen.buf.area);
                line.clone().style(dim.patch(line.style)).render(place, pen.buf);
            };
            put(from, oldest, left.min(area.width - from));
            if from + left + 1 + wide <= right {
                put(right - wide, newest, wide);
            }
        }
    }
}
