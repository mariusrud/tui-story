use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{Pen, Tones, cells, cut};

/// An amount out of so much.
#[derive(Debug, Clone)]
pub struct Meter<'a> {
    name: Cow<'a, str>,
    said: Cow<'a, str>,
    share: Option<f64>,
    style: Option<Style>,
}

impl<'a> Meter<'a> {
    /// `said` is the amount in words ("21/36 GB"), `share` how much of the whole it is, up to 1. Without a share there is
    /// no bar: `said` has to say why ("not known").
    pub fn new(name: impl Into<Cow<'a, str>>, said: impl Into<Cow<'a, str>>, share: impl Into<Option<f64>>) -> Self {
        Meter { name: name.into(), said: said.into(), share: share.into(), style: None }
    }

    /// A style for the amount and the filled part of its bar, as for one that runs short.
    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

/// How [`Meters`] stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stand {
    /// As many in a row as have room, else one under the other.
    #[default]
    ByRoom,
    /// All in one row, or in one line where the bars have no room under them.
    SideBySide,
    Stacked,
}

/// Any number of meters, in line with each other. In a low place they share one line, where the bars give way first and then
/// whole meters.
#[derive(Debug, Clone)]
pub struct Meters<'a> {
    all: Vec<Meter<'a>>,
    stand: Stand,
    tones: Tones,
}

impl<'a> Meters<'a> {
    pub fn new(all: impl IntoIterator<Item = Meter<'a>>) -> Self {
        Meters { all: all.into_iter().collect(), stand: Stand::default(), tones: Tones::default() }
    }

    pub fn stand(mut self, stand: Stand) -> Self {
        self.stand = stand;
        self
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, width: u16) -> u16 {
        self.rows(self.form(width, u16::MAX))
    }

    fn rows(&self, form: Form) -> u16 {
        let rows = |each| (self.all.len() as u16).div_ceil(each);
        match form {
            Form::Under(each) => (rows(each) * 3).saturating_sub(1),
            Form::Beside(each) => rows(each),
            Form::Line => 1,
        }
    }

    /// The first form that fits, of those that share the width out evenly.
    fn form(&self, width: u16, height: u16) -> Form {
        let count = self.all.len() as u16;
        let even = || (1..=count).filter(|each| count.is_multiple_of(*each));
        let words = self.all.iter().map(Meter::words).max().unwrap_or(0);
        let (_, _, bar) = self.columns();
        let under = even().rev().filter(|each| (*each > 1 || count == 1) && width / each >= (words + 2).max(BAR + 2));
        let beside = even().filter(|each| *each == 1 || width / each >= bar + LEAST_BAR + APART).map(Form::Beside);
        let mut forms: Vec<Form> = match self.stand {
            Stand::ByRoom => under.map(Form::Under).take(1).chain(beside).collect(),
            Stand::SideBySide => under.filter(|each| *each == count).map(Form::Under).collect(),
            Stand::Stacked => vec![Form::Beside(1)],
        };
        forms.retain(|form| self.rows(*form) <= height);
        forms.first().copied().unwrap_or(Form::Line)
    }

    /// Where the amounts begin, how wide they are, and where the bars beside them begin.
    fn columns(&self) -> (u16, u16, u16) {
        let name = self.all.iter().map(|one| cells(&one.name)).max().unwrap_or(0).max(6) + 1;
        let said = self.all.iter().map(|one| cells(&one.said)).max().unwrap_or(0);
        (name, said, name + said + 2)
    }
}

impl Meter<'_> {
    fn words(&self) -> u16 {
        cells(&self.name) + 1 + cells(&self.said)
    }
}

#[derive(Clone, Copy)]
enum Form {
    /// So many to a row, each bar under its amount.
    Under(u16),
    /// So many to a row, each bar beside its amount.
    Beside(u16),
    Line,
}

const BAR: u16 = 10;
const LEAST_BAR: u16 = 4;
const SHORT_BAR: u16 = 5;
const APART: u16 = 3;

/// How many squares of `wide` are full.
pub(super) fn filled(share: f64, wide: u16) -> u16 {
    let full = (share.clamp(0.0, 1.0) * f64::from(wide)).round() as u16;
    full.max(u16::from(share > 0.0)).min(wide)
}

impl Widget for &Meters<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut pen = Pen { buf, area };
        let Tones { text, dim, faint, unknown, .. } = self.tones;
        let tone = |one: &Meter| one.style.unwrap_or(if one.share.is_some() { text } else { unknown });
        let bar = |pen: &mut Pen, x: u16, y: u16, wide: u16, one: &Meter| {
            let Some(share) = one.share else { return };
            let full = filled(share, wide);
            let x = pen.put(x, y, &"▪".repeat(full.into()), one.style.unwrap_or(dim));
            pen.put(x, y, &"▫".repeat((wide - full).into()), faint);
        };
        let form = self.form(area.width, area.height);
        let (said_x, _, bar_x) = self.columns();
        let words: u16 = self.all.iter().map(|one| one.words() + 2).sum();
        let has_bars = words + (SHORT_BAR + 1) * self.all.len() as u16 <= area.width + 2;
        let mut next = 0;
        for (nth, one) in (0..).zip(&self.all) {
            let (each, high) = match form {
                Form::Under(each) => (each, 3),
                Form::Beside(each) => (each, 1),
                Form::Line => (1, 0),
            };
            let column = area.width / each;
            let (x, y) = (nth % each * column, nth / each * high);
            let mut put = |x: u16, from: u16| {
                let room = |x: u16| (from + column).saturating_sub(x);
                let after = pen.put(from, y, &cut(&one.name, room(from)), dim);
                let x = x.max(after + 1);
                pen.put(x, y, &cut(&one.said, room(x)), tone(one))
            };
            match form {
                Form::Under(_) => {
                    put(x, x);
                    bar(&mut pen, x, y + 1, BAR.min(column), one);
                }
                Form::Beside(_) => {
                    put(x + said_x, x);
                    let apart = if each > 1 { APART } else { 0 };
                    let room = column.saturating_sub(bar_x + apart).min(BAR);
                    if room >= LEAST_BAR {
                        bar(&mut pen, x + bar_x, y, room, one);
                    }
                }
                Form::Line if next + one.words() <= area.width || nth == 0 => {
                    next = put(next, next);
                    if has_bars && one.share.is_some() {
                        bar(&mut pen, next + 1, y, SHORT_BAR, one);
                        next += SHORT_BAR + 1;
                    }
                    next += 2;
                }
                Form::Line => {}
            }
        }
    }
}
