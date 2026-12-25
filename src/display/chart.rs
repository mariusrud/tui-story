use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::{NONE, Pen, Tones, UNKNOWN, cells, known, sum, word};

/// An amount for each step of time as columns, the newest at the right. As high as its place: one line of it is columns
/// alone, without scale and ends.
#[derive(Debug, Clone)]
pub struct Chart<'a> {
    steps: Vec<Option<f64>>,
    part: Option<(Vec<Option<f64>>, Style)>,
    full: Option<(f64, Style)>,
    follow: bool,
    shape: Shape,
    ends: Option<(Line<'a>, Line<'a>)>,
    tones: Tones,
}

impl<'a> Chart<'a> {
    /// The oldest first, however long a step is. A step that isn't known is dotted, one of nothing has a foot. Where not
    /// all have room, the oldest go.
    pub fn new(steps: impl IntoIterator<Item = Option<f64>>) -> Self {
        let steps = steps.into_iter().map(known).collect();
        Chart { steps, part: None, full: None, follow: false, shape: Shape::Cells, ends: None, tones: Tones::default() }
    }

    /// How much of each step is of another kind (the failed of the runs), at the foot of its column, or `?` for a step where
    /// that isn't known or not given. However little, it
    /// shows, so where both kinds share a cell the column reaches the top of that cell.
    pub fn part(mut self, part: impl IntoIterator<Item = impl Into<Option<f64>>>, style: Style) -> Self {
        self.part = Some((part.into_iter().map(known).collect(), style));
        self
    }

    /// A line where it is full, and the style of what goes beyond (`▲` in a chart of one line without colour). The scale is then twice full, up to four times where a
    /// column is that high, or beyond with [`Chart::follow`].
    pub fn full(mut self, at: f64, beyond: Style) -> Self {
        self.full = (at > 0.0 && at.is_finite()).then_some((at, beyond));
        self
    }

    /// Shares the width out among the steps, which otherwise take a cell each: columns of one width, and what is left over
    /// in the gaps. Where not each gap has a cell there are none.
    pub fn spread(mut self) -> Self {
        self.shape = Shape::Spread;
        self
    }

    /// Fills the width from the first step on: until there is a step for each cell, each is as wide as the others, to within a
    /// cell, and without gaps ([`Chart::columns`]). Of this and [`Chart::spread`] the last one holds.
    pub fn fill(mut self) -> Self {
        self.shape = Shape::Fill;
        self
    }

    /// Lets the scale of a chart with a [`Chart::full`] go as high as its peak ([`Chart::top`]), where it otherwise ends at
    /// four times full.
    pub fn follow(mut self) -> Self {
        self.follow = true;
        self
    }

    /// For an app that draws a chart of its own as [`Chart::fill`] does: how many steps before the newest each column shows,
    /// from the right, where `count` steps share `width` columns.
    pub fn columns(width: u16, count: usize) -> impl Iterator<Item = usize> {
        let (all, count) = (usize::from(width), count.min(width.into()));
        (0..if count > 0 { all } else { 0 }).map(move |column| count - 1 - (all - 1 - column) * count / all)
    }

    /// For an app that draws a chart of its own as [`Chart::follow`] does: how many times full the top of the scale is, for a
    /// peak so many times full. It is 2, 3, 4, 6, 8, 12 and so on, so that a peak that climbs seldom changes the scale.
    pub fn top(peak: f64) -> u32 {
        tops().find(|top| f64::from(*top) >= peak).unwrap_or(MOST)
    }

    /// What stands under the oldest and the newest step. The oldest's goes with its step where not all have room
    /// ([`Chart::shown`]). Where both don't fit, the newest's gives way.
    pub fn ends(mut self, oldest: impl Into<Line<'a>>, newest: impl Into<Line<'a>>) -> Self {
        self.ends = Some((oldest.into(), newest.into()));
        self
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    /// How many steps, the newest of all, have room in a chart `width` wide that has a scale. Given only those, a chart is
    /// whole, and an app can say how far back it goes.
    pub fn shown(&self, width: u16) -> usize {
        self.side(width, true).1.into()
    }

    /// The width of the scale, and how many steps have room beside it.
    fn side(&self, width: u16, may_scale: bool) -> (u16, u16) {
        let count = self.steps.len().min(width.into()) as u16;
        let widest = match self.full {
            Some((full, _)) => {
                let most = if self.follow { Chart::top(self.peak(count) / full).max(4) } else { 4 };
                let times = [1].into_iter().chain(tops().take_while(|top| *top <= most));
                times.map(|times| cells(&figure(full * f64::from(times)))).max().unwrap_or(0)
            }
            None => cells(&figure(self.peak(count))),
        };
        let has_scale = may_scale && self.is_known() && width >= sum([widest, 1, LEAST]);
        let side = if has_scale { widest + 1 } else { 0 };
        (side, count.min(width - side))
    }

    fn peak(&self, count: u16) -> f64 {
        let shown = &self.steps[self.steps.len() - usize::from(count)..];
        shown.iter().flatten().copied().fold(0.0, f64::max)
    }

    fn is_known(&self) -> bool {
        self.steps.iter().any(Option::is_some)
    }

    /// The height it looks best at. It fills any.
    pub fn height(&self, _width: u16) -> u16 {
        6 + u16::from(self.ends.is_some())
    }
}

/// How the steps share the width.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// A cell each.
    Cells,
    Spread,
    Fill,
}

/// The most times full that a scale goes to.
const MOST: u32 = 1 << 20;

fn tops() -> impl Iterator<Item = u32> {
    (1..=20).flat_map(|power| [1 << power, 3 << (power - 1)]).take_while(|top| *top <= MOST)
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
    match value {
        0.0 => "0".into(),
        ..0.001 | 1e7.. => format!("{value:.1e}"),
        ..1.0 => {
            let places = (1.0 - value.log10().floor()) as usize;
            format!("{value:.places$}").trim_end_matches('0').trim_end_matches('.').into()
        }
        _ if value >= 10.0 || value.fract() == 0.0 => format!("{value:.0}"),
        _ => format!("{value:.1}"),
    }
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
        if self.steps.is_empty() {
            pen.put(0, 0, word(NONE, area.width), dim);
            return;
        }
        let is_known = self.is_known();
        let (side, count) = self.side(area.width, high > 1);
        let has_scale = side > 0;
        let wide = area.width - side;
        let peak = self.peak(count);
        let top = match self.full {
            Some((full, _)) if self.follow => full * f64::from(Chart::top(peak / full)),
            Some((full, _)) => full * (peak / full).ceil().clamp(2.0, 4.0),
            None if peak > 0.0 => peak,
            None => 1.0,
        };
        let (from, right) = (side, area.width);
        let filled: Vec<usize> = match self.shape {
            Shape::Fill => Chart::columns(wide, count.into()).collect(),
            _ => Vec::new(),
        };
        let bar = if self.shape == Shape::Spread { ((wide + 1) / count.max(1)).saturating_sub(1) } else { 0 };
        // Where a step begins and how wide it is, by how many steps from the newest, which stands at the right edge.
        let place = |back: u16| match bar {
            _ if self.shape == Shape::Fill => {
                let before = |back: u16| filled.partition_point(|step| *step < usize::from(back)) as u16;
                let end = before(back + 1);
                (right - end, end - before(back))
            }
            0 => (right - 1 - back, 1),
            _ => (right - bar - (u32::from(back) * u32::from(wide - bar) / u32::from(count.max(2) - 1)) as u16, bar),
        };

        let steps = f64::from(high) * 8.0;
        let eighths = |value: f64| ((value / top * steps).ceil() as u32).min(u32::from(high) * 8);
        let full = self.full.map(|(full, _)| (full / top * steps).round() as u32);
        if !is_known {
            pen.put(0, 0, word(UNKNOWN, area.width), unknown);
        }
        if has_scale {
            let line = full.map(|full| (high - 1 - (full / 8) as u16, full % 8));
            if let (Some((y, rest)), Some((full, _))) = (line, self.full) {
                let mark = match rest {
                    0..=2 => "▁",
                    3..=5 => "─",
                    _ => "▔",
                };
                pen.put(from, y, &mark.repeat(wide.into()), faint);
                pen.right(from - 1, y, &figure(full), dim);
            }
            if line.is_none_or(|(y, _)| y > 0) {
                pen.right(from - 1, 0, &figure(top), faint);
            }
        }
        let first = self.steps.len() - usize::from(count);
        for (nth, step) in self.steps.iter().enumerate().skip(first) {
            let is_newest = nth + 1 == self.steps.len();
            let (x, cells) = place((self.steps.len() - nth - 1) as u16);
            let cells = usize::from(cells);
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
            let part = self.part.as_ref().map(|(part, style)| (part.get(nth).copied().flatten(), *style));
            let is_part_unknown = matches!(part, Some((None, _)));
            let (part, part_style) = part.map_or((0.0, dim), |(part, style)| (part.unwrap_or(0.0), style));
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
            if is_part_unknown {
                let y = if top > 8 { high - 1 } else { high.saturating_sub(2) };
                pen.put(x, y, &"?".repeat(cells), unknown);
            } else if let Some(style) = beyond.filter(|style| high == 1 && style.fg.is_none()) {
                pen.put(x, 0, &"▲".repeat(cells), style);
            }
        }
        if let Some((oldest, newest)) = ends {
            let (left, wide) = (oldest.width() as u16, newest.width() as u16);
            let room = right.saturating_sub(sum([left, 1, wide]));
            let from = if self.shape != Shape::Cells && count > 0 { place(count - 1).0.min(room.max(from)) } else { 0 };
            let mut put = |x: u16, line: &Line, cells: u16| {
                let place = Rect::new(area.x + x, area.y + high, cells, 1).intersection(pen.buf.area);
                line.clone().style(dim.patch(line.style)).render(place, pen.buf);
            };
            let is_whole = usize::from(count) == self.steps.len();
            if is_whole {
                put(from, oldest, left.min(area.width - from));
            }
            if wide <= right && (!is_whole || sum([from, left, 1, wide]) <= right) {
                put(right - wide, newest, wide);
            }
        }
    }
}
