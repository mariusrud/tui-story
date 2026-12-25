use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{NONE, Pen, Tones, UNKNOWN, cells, cut, word};

/// How a thing stands with one step.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Step<'a> {
    /// Not gone through, also where the thing is at a later one.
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
/// they are. Those where something failed, stopped or has an alarm are the last to go. A low place has one line for each thing, without words and times.
#[derive(Debug, Clone)]
pub struct Stages<'a> {
    names: Vec<[Cow<'a, str>; 2]>,
    things: Option<Vec<Thing<'a>>>,
    tones: Tones,
}

impl<'a> Stages<'a> {
    /// The name of each step with a short form of it, best of five cells or fewer. `None` for things that aren't known.
    pub fn new<N: Into<Cow<'a, str>>>(
        names: impl IntoIterator<Item = (N, N)>,
        things: impl Into<Option<Vec<Thing<'a>>>>,
    ) -> Self {
        let names = names.into_iter().map(|(name, short)| [name.into(), short.into()]).collect();
        Stages { names, things: things.into(), tones: Tones::default() }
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
        let is_beside = width >= LEAST_BESIDE && self.track(width, true, true).is_whole;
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
            return Form { track: self.track(area.width, true, head > 0), head, lines: 1, gap: 0, shown };
        }
        let gap = u16::from(high + 1 >= least + count);
        Form { track: self.track(area.width, lines == BESIDE, true), head: 1, lines, gap, shown: count }
    }

    fn track(&self, width: u16, is_beside: bool, has_head: bool) -> Track {
        let things = || self.things.iter().flatten();
        let count = things().map(|thing| thing.steps.len()).fold(self.names.len(), usize::max);
        let mut ranks = vec![0; count];
        for thing in things() {
            for (nth, step) in thing.steps.iter().enumerate() {
                ranks[nth] = ranks[nth].max(if matches!(step, Step::Stopped | Step::Failed) { 2 } else { 0 });
            }
            if let Some(front) = thing.front() {
                ranks[front] = ranks[front].max(if thing.alarm.is_some() { 2 } else { 1 });
            }
        }
        let start = if is_beside { (width / 3).min(44) + 1 } else { 0 };
        let more = |kept: usize| if kept < count { format!("+{}", count - kept) } else { String::new() };
        let step = |kept: usize| {
            let room = width.saturating_sub(start).saturating_sub(cells(&more(kept)));
            room / u16::try_from(kept).unwrap_or(u16::MAX).max(1)
        };
        let widest = self.names.iter().map(|[_, short]| cells(short)).max().unwrap_or(0);
        let least = widest.clamp(LEAST - 1, WIDEST) + 1;
        let mut kept: Vec<usize> = (0..count).collect();
        while !kept.is_empty() && step(kept.len()) < least {
            let goes = (0..kept.len()).rev().min_by_key(|at| ranks[kept[*at]]).unwrap_or(0);
            if ranks[kept[goes]] > 0 && step(kept.len()) >= LEAST {
                break;
            }
            kept.remove(goes);
        }
        let (step, more) = (step(kept.len()), more(kept.len()));
        let (named, start) = match (kept.is_empty(), is_beside) {
            (true, _) if has_head => (width, 0),
            (true, _) => (width.saturating_sub(cells(&more) + 1), width.saturating_sub(cells(&more))),
            (false, true) => (start - 1, start),
            (false, false) => (width, 0),
        };
        let is_whole = kept.len() == count && step >= least;
        Track { named, start, step, wide: step.saturating_sub(1).min(WIDEST), kept, more, is_whole }
    }

    fn head(&self, pen: &mut Pen, track: &Track) {
        let is_wide = self.names.iter().all(|[name, _]| cells(name) < track.step);
        for (column, step) in track.kept.iter().enumerate() {
            let Some([name, short]) = self.names.get(*step) else { continue };
            let name = cut(if is_wide { name } else { short }, track.step - 1);
            pen.put(track.at(column), 0, &name, self.tones.dim);
        }
        self.more(pen, track, 0);
    }

    /// How many steps gave way, after the last that is left.
    fn more(&self, pen: &mut Pen, track: &Track, y: u16) {
        let said = if cells(&track.more) > pen.area.width { "…" } else { &track.more };
        pen.put(track.at(track.kept.len()), y, said, self.tones.dim);
    }

    fn upper(&self, pen: &mut Pen, track: &Track, y: u16, thing: &Thing, is_alone: bool) {
        let Tones { faint, unknown, .. } = self.tones;
        let front = thing.front();
        let wide = usize::from(track.wide);
        for (column, nth) in track.kept.iter().enumerate() {
            let (x, step) = (track.at(column), thing.step(*nth));
            let line = if is_alone && *step == Step::Skipped { "╌" } else { "━" };
            let is_past = front.is_some_and(|front| *nth < front);
            if is_past && *step != Step::Ahead {
                pen.put(x, y, &line.repeat(track.step.into()), faint);
            }
            match step {
                Step::Unknown => pen.put(x, y, "?", unknown),
                Step::Ahead => pen.put(x, y, "·", faint),
                Step::Here | Step::Stopped | Step::Failed => {
                    let block = match step {
                        Step::Here => "█".repeat(wide),
                        _ if wide < 3 => "▯".repeat(wide),
                        _ => format!("▛{}▜", "▀".repeat(wide - 2)),
                    };
                    pen.put(x, y, &block, self.tone(thing, step));
                    let mark = if *step == Step::Failed { "✕" } else { thing.alarm.map_or("", |_| "!") };
                    pen.put(x + track.wide / 2, y, mark, self.tone(thing, step))
                }
                _ if front == Some(*nth) => pen.put(x, y, &line.repeat(wide), faint),
                Step::Done(_) if !is_past => pen.put(x, y, if is_alone { "━" } else { "·" }, faint),
                Step::Done(_) | Step::Skipped => x,
            };
        }
    }

    fn tone(&self, thing: &Thing, step: &Step) -> Style {
        thing.alarm.unwrap_or(if *step == Step::Stopped { self.tones.dim } else { self.tones.strong })
    }

    fn lower(&self, pen: &mut Pen, track: &Track, y: u16, thing: &Thing) {
        let Tones { dim, unknown, .. } = self.tones;
        for (column, nth) in track.kept.iter().enumerate() {
            let (x, step) = (track.at(column), thing.step(*nth));
            match step {
                Step::Done(Some(took)) if !took.is_empty() => pen.put(x, y, &cut_amounts(took, track.step - 1), dim),
                Step::Done(_) => pen.put(x, y, "?", unknown),
                step if step.is_block() => pen.put(x, y, &"▀".repeat(track.wide.into()), self.tone(thing, step)),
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
    /// How many steps gave way, in words.
    more: String,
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
/// The least cells of a column: a block of one couldn't show both what it is and an alarm.
const LEAST: u16 = 3;

/// As [`cut`], but an amount in several words ("1h 30m", "1 250 ms") is whole or not there.
fn cut_amounts(text: &str, width: u16) -> String {
    let short = cut(text, width);
    let Some(kept) = short.strip_suffix('…').filter(|_| cells(text) > width).map(|kept| kept.chars().count()) else {
        return short;
    };
    let has_digit = |word: &str| word.contains(|c: char| c.is_ascii_digit());
    let mut words = text.split(' ').peekable();
    let mut from = 0;
    while let Some(word) = words.next() {
        let (mut end, mut last) = (from + word.chars().count(), word);
        // A figure goes on with the word after it, which may be its unit, and with every figure after that.
        while has_digit(word)
            && let Some(next) =
                words.next_if(|next| has_digit(next) || has_digit(last) && !last.contains(char::is_alphabetic))
        {
            (end, last) = (end + 1 + next.chars().count(), next);
        }
        let shown: String = short.chars().take(kept).skip(from).collect();
        if from < kept && kept < end && has_digit(&shown) {
            return short.chars().take(from).collect::<String>().trim_end().to_string() + "…";
        }
        from = end + 1;
    }
    short
}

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
            if form.head == 0 {
                self.more(&mut pen, track, y);
            }
            if form.lines > 1 {
                self.lower(&mut pen, track, upper + 1, thing);
                let said = cut_amounts(&thing.said, track.named);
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
