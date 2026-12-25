use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{NONE, Pen, Tones, UNKNOWN, cells, cut, cut_figure, word};

/// How a thing stands with one step.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Step<'a> {
    #[default]
    Ahead,
    /// Over, with how long it took in words, `None` where that isn't known. It may stand after the step where the thing is
    /// now, for one that went back.
    Done(Option<Cow<'a, str>>),
    /// The thing is here, and something goes on.
    Here,
    /// The thing is here and waits for somebody.
    Stopped,
    Skipped,
    Failed,
    Unknown,
}

impl<'a> Step<'a> {
    pub fn done(took: impl Into<Cow<'a, str>>) -> Self {
        Step::Done(Some(took.into()))
    }
}

/// Something that moves through the steps.
#[derive(Debug, Clone)]
pub struct Thing<'a> {
    name: Cow<'a, str>,
    said: Cow<'a, str>,
    steps: Vec<Step<'a>>,
    alarm: Option<Style>,
}

impl<'a> Thing<'a> {
    /// `said` tells in words where it is now. `steps` are in the order of the columns, and those left out are ahead.
    pub fn new(
        name: impl Into<Cow<'a, str>>,
        said: impl Into<Cow<'a, str>>,
        steps: impl IntoIterator<Item = Step<'a>>,
    ) -> Self {
        Thing { name: name.into(), said: said.into(), steps: steps.into_iter().collect(), alarm: None }
    }

    /// Something is wrong with it, or it has been there for too long: its words and blocks take `style`, and a block that
    /// hasn't failed has a `!`.
    pub fn alarm(mut self, style: Style) -> Self {
        self.alarm = Some(style);
        self
    }
}

/// Things that each move through the same steps: a column for each step, what is over as a line with the times under it,
/// and where the thing is now as a block. A narrow place has the name and the words over and under the line.
///
/// Where the columns have no room, their names give way to the short ones, and then the steps that nothing is at to how many
/// they are. A low place has one line for each thing, without words and times.
#[derive(Debug, Clone)]
pub struct Stages<'a> {
    names: Vec<(&'a str, &'a str)>,
    things: Option<Vec<Thing<'a>>>,
    tones: Tones,
}

impl<'a> Stages<'a> {
    /// The name of each step with a short form of it, best of five cells or fewer. `None` for things that aren't known.
    pub fn new(names: impl Into<Vec<(&'a str, &'a str)>>, things: impl Into<Option<Vec<Thing<'a>>>>) -> Self {
        Stages { names: names.into(), things: things.into(), tones: Tones::default() }
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, width: u16) -> u16 {
        let count = self.count();
        let lines = count.saturating_mul(usize::from(self.lines(width)) + 1);
        if count == 0 { 1 } else { u16::try_from(lines).unwrap_or(u16::MAX) }
    }

    /// The cells of each thing's block when drawn in `area`, so that an app can move or fade it. `None` for a thing that has
    /// none there.
    pub fn blocks(&self, area: Rect) -> Vec<Option<Rect>> {
        let form = self.form(area);
        let block = |(nth, thing): (usize, &Thing)| {
            let front = thing.front().filter(|at| thing.steps[*at].is_block())?;
            let column = form.track.kept.iter().position(|step| *step == front)?;
            let y = form.line(nth)? + u16::from(form.lines == UNDER);
            let (x, y) = (area.x.saturating_add(form.track.at(column)), area.y.saturating_add(y));
            let block = Rect::new(x, y, form.track.wide, form.lines.min(2)).intersection(area);
            (!block.is_empty()).then_some(block)
        };
        self.things.iter().flatten().enumerate().map(block).collect()
    }

    fn count(&self) -> usize {
        self.things.as_ref().map_or(0, Vec::len)
    }

    /// The lines of each thing where nothing has to give way.
    fn lines(&self, width: u16) -> u16 {
        let is_beside = width >= LEAST_BESIDE && self.track(width, true).is_whole;
        if is_beside { BESIDE } else { UNDER }
    }

    fn form(&self, area: Rect) -> Form {
        let (count, high) = (self.count(), usize::from(area.height));
        let lines = self.lines(area.width);
        let least = 1 + count * usize::from(lines);
        if high < least {
            let head = u16::from(high > 2 || count < high);
            let room = high - usize::from(head);
            let shown = if count <= room { count } else { room.saturating_sub(1) };
            return Form { track: self.track(area.width, true), head, lines: 1, gap: 0, shown };
        }
        let gap = u16::from(high + 1 >= least + count);
        Form { track: self.track(area.width, lines == BESIDE), head: 1, lines, gap, shown: count }
    }

    fn track(&self, width: u16, is_beside: bool) -> Track {
        let things = || self.things.iter().flatten();
        let count = things().map(|thing| thing.steps.len()).fold(self.names.len(), usize::max);
        let mut is_taken = vec![false; count];
        things().filter_map(Thing::front).for_each(|at| is_taken[at] = true);
        let start = if is_beside { (width / 3).min(44) + 1 } else { 0 };
        let room = width.saturating_sub(start);
        let step = |kept: usize| {
            let more = if kept < count { cells(&format!("+{}", count - kept)) } else { 0 };
            room.saturating_sub(more) / u16::try_from(kept).unwrap_or(u16::MAX).max(1)
        };
        let least = self.names.iter().map(|(_, short)| cells(short)).max().unwrap_or(0).clamp(1, WIDEST) + 1;
        let mut kept: Vec<usize> = (0..count).collect();
        while !kept.is_empty() && step(kept.len()) < least {
            let last = (step(kept.len()) < 2).then(|| kept.len() - 1);
            let Some(goes) = kept.iter().rposition(|at| !is_taken[*at]).or(last) else { break };
            kept.remove(goes);
        }
        let step = step(kept.len());
        let start = if kept.is_empty() { 0 } else { start };
        let named = if is_beside && start > 0 { start - 1 } else { width };
        let is_whole = kept.len() == count && step >= least;
        Track { named, start, step, wide: step.saturating_sub(1).clamp(1, WIDEST), kept, count, is_whole }
    }

    fn head(&self, pen: &mut Pen, track: &Track) {
        let is_wide = self.names.iter().all(|(name, _)| cells(name) < track.step);
        for (column, step) in track.kept.iter().enumerate() {
            let (name, short) = self.names.get(*step).copied().unwrap_or_default();
            let name = cut(if is_wide { name } else { short }, track.step - 1);
            pen.put(track.at(column), 0, &name, self.tones.dim);
        }
        if track.kept.len() < track.count {
            let more = format!("+{}", track.count - track.kept.len());
            let more = if cells(&more) > pen.area.width { cut("…", pen.area.width) } else { more };
            pen.put(track.at(track.kept.len()), 0, &more, self.tones.dim);
        }
    }

    fn upper(&self, pen: &mut Pen, track: &Track, y: u16, thing: &Thing, is_alone: bool) {
        let Tones { strong, dim, faint, unknown, .. } = self.tones;
        let front = thing.front();
        let is_past = |step: usize| front.is_some_and(|front| step < front);
        for (column, nth) in track.kept.iter().enumerate() {
            let (x, step) = (track.at(column), thing.step(*nth));
            let line = if is_alone && *step == Step::Skipped { "╌" } else { "━" };
            if is_past(*nth) {
                pen.put(x, y, &line.repeat(track.step.into()), faint);
            }
            let wide = usize::from(track.wide);
            let block = match step {
                Step::Here => "█".repeat(wide),
                Step::Unknown => {
                    pen.put(x, y, "?", unknown);
                    continue;
                }
                Step::Stopped | Step::Failed if wide < 3 => "▯".repeat(wide),
                Step::Stopped | Step::Failed => format!("▛{}▜", "▀".repeat(wide - 2)),
                _ if is_past(*nth) => continue,
                _ if front == Some(*nth) => {
                    pen.put(x, y, &line.repeat(wide), faint);
                    continue;
                }
                Step::Skipped => continue,
                _ => {
                    pen.put(x, y, "·", faint);
                    continue;
                }
            };
            let style = thing.alarm.unwrap_or(if *step == Step::Stopped { dim } else { strong });
            pen.put(x, y, &block, style);
            let mark = if *step == Step::Failed { Some("✕") } else { thing.alarm.map(|_| "!") };
            if let Some(mark) = mark {
                pen.put(x + track.wide / 2, y, mark, style);
            }
        }
    }

    fn lower(&self, pen: &mut Pen, track: &Track, y: u16, thing: &Thing) {
        let Tones { strong, dim, unknown, .. } = self.tones;
        for (column, nth) in track.kept.iter().enumerate() {
            let (x, step) = (track.at(column), thing.step(*nth));
            match step {
                Step::Done(Some(took)) if !took.is_empty() => pen.put(x, y, &cut_figure(took, track.step - 1), dim),
                Step::Done(_) => pen.put(x, y, "?", unknown),
                step if step.is_block() => {
                    let style = thing.alarm.unwrap_or(if *step == Step::Stopped { dim } else { strong });
                    pen.put(x, y, &"▀".repeat(track.wide.into()), style)
                }
                _ => x,
            };
        }
    }
}

impl Step<'_> {
    fn is_block(&self) -> bool {
        matches!(self, Step::Here | Step::Stopped | Step::Failed)
    }
}

impl<'a> Thing<'a> {
    fn step(&self, nth: usize) -> &Step<'a> {
        self.steps.get(nth).unwrap_or(&Step::Ahead)
    }

    /// The step it is at, or the last that is over.
    fn front(&self) -> Option<usize> {
        let last = |is: fn(&Step) -> bool| self.steps.iter().rposition(is);
        last(|step| matches!(step, Step::Here | Step::Stopped))
            .or_else(|| last(|step| *step == Step::Failed))
            .or_else(|| last(|step| matches!(step, Step::Done(_) | Step::Skipped)))
    }
}

/// Where the columns stand: `step` cells for each that is kept, of which a block takes `wide`.
struct Track {
    named: u16,
    start: u16,
    step: u16,
    wide: u16,
    kept: Vec<usize>,
    count: usize,
    is_whole: bool,
}

impl Track {
    fn at(&self, column: usize) -> u16 {
        self.start + column as u16 * self.step
    }
}

struct Form {
    track: Track,
    head: u16,
    lines: u16,
    gap: u16,
    shown: usize,
}

impl Form {
    fn line(&self, nth: usize) -> Option<u16> {
        (nth < self.shown).then(|| self.head + nth as u16 * (self.lines + self.gap))
    }
}

/// The lines of a thing with its name beside its line, and over it.
const BESIDE: u16 = 2;
const UNDER: u16 = 4;
const LEAST_BESIDE: u16 = 59;
/// The most cells of a block.
const WIDEST: u16 = 5;

impl Widget for &Stages<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut pen = Pen { buf, area };
        let Tones { strong, dim, unknown, .. } = self.tones;
        let Some(things) = &self.things else {
            pen.put(0, 0, word(UNKNOWN, area.width), unknown);
            return;
        };
        if things.is_empty() {
            pen.put(0, 0, word(NONE, area.width), dim);
            return;
        }
        let form = self.form(area);
        let track = &form.track;
        if form.head > 0 {
            self.head(&mut pen, track);
        }
        for (nth, thing) in things.iter().enumerate().take(form.shown) {
            let Some(y) = form.line(nth) else { break };
            pen.put(0, y, &cut(&thing.name, track.named), strong);
            let upper = y + u16::from(form.lines == UNDER);
            self.upper(&mut pen, track, upper, thing, form.lines == 1);
            if form.lines > 1 {
                self.lower(&mut pen, track, upper + 1, thing);
                let said = cut_figure(&thing.said, track.named);
                pen.put(0, y + form.lines - 1, &said, thing.alarm.unwrap_or(dim));
            }
        }
        let more = things.len() - form.shown;
        if more > 0 {
            let said = [format!("↓ {more} more"), format!("+{more}"), "…".into()];
            let said = said.iter().find(|said| cells(said) <= area.width).map_or("", String::as_str);
            pen.put(0, form.head + form.shown as u16, said, dim);
        }
    }
}
