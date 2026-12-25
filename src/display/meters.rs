use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{MOST, NONE, Pen, Tones, cells, cut, cut_figure, known, sum, word};

/// An amount out of so much.
#[derive(Debug, Clone)]
pub struct Meter<'a> {
    name: Cow<'a, str>,
    said: Cow<'a, str>,
    share: Option<f64>,
    style: Option<Style>,
    most: u16,
}

impl<'a> Meter<'a> {
    /// `said` is the amount in words ("21/36 GB"), `share` how much of the whole it is, up to 1. One above 1 is full.
    /// Without a share there is no bar: `said` has to say why ("not known").
    pub fn new(name: impl Into<Cow<'a, str>>, said: impl Into<Cow<'a, str>>, share: impl Into<Option<f64>>) -> Self {
        Meter { name: name.into(), said: said.into(), share: known(share), style: None, most: 0 }
    }

    /// A style for the amount and the filled part of its bar, as for one that runs short.
    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

/// How [`Meters`] stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stand {
    /// As many in a row as have room, else one under the other.
    #[default]
    ByRoom,
    /// All in one row, or in one line where the bars have no room under them.
    SideBySide,
    Stacked,
}

/// Any number of meters, in line with each other. In a low place they share one line, where the bars give way first and then
/// whole meters, those with a style of their own last.
#[derive(Debug, Clone)]
pub struct Meters<'a> {
    all: Vec<Meter<'a>>,
    stand: Stand,
    widths: Vec<(Cow<'a, str>, u16)>,
    tones: Tones,
}

impl<'a> Meters<'a> {
    pub fn new(all: impl IntoIterator<Item = Meter<'a>>) -> Self {
        let all = all.into_iter().collect();
        Meters { all, stand: Stand::default(), widths: Vec::new(), tones: Tones::default() }
    }

    pub fn stand(mut self, stand: Stand) -> Self {
        self.stand = stand;
        self
    }

    /// The most cells that the amount of each meter takes, by the meter's name ("not known" counts too), so that nothing
    /// moves while the amounts change. Several sets with the same widths, one under the other, stand in the same form with
    /// their bars in line, also where one of them lacks some of the meters: in one row where that has room, each meter in a
    /// column of its own, evenly or as near to each other as it takes. For that each set has its meters in the order of the
    /// widths, and none that they don't name. In that row an amount that is wider after all takes the room that is free up to
    /// the next column, and is cut where that isn't enough. Where a low place leaves one line, or side by side a narrow one,
    /// each set fills it by itself.
    pub fn widths(mut self, widths: impl IntoIterator<Item = (impl Into<Cow<'a, str>>, u16)>) -> Self {
        self.widths = widths.into_iter().map(|(name, most)| (name.into(), most.min(MOST as u16))).collect();
        for one in &mut self.all {
            one.most = self.widths.iter().find(|(name, _)| *name == one.name).map_or(0, |(_, most)| *most);
        }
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
            Form::Columns => 2,
            Form::Line => 1,
        }
    }

    /// The first form that fits, of those that share the width out evenly.
    fn form(&self, width: u16, height: u16) -> Form {
        let count = if self.all.is_empty() { 0 } else { self.all.len().max(self.widths.len()) as u16 };
        let even = || (1..=count).filter(|each| count.is_multiple_of(*each));
        let words = self.all.iter().map(Meter::words).chain(self.stated()).max().unwrap_or(0);
        let (_, _, bar) = self.columns();
        let under = even().rev().filter(|each| (*each > 1 || count == 1) && width / each >= (words + 2).max(BAR + 2));
        let beside = even().filter(|each| *each == 1 || width / each >= bar + LEAST_BAR + APART).map(Form::Beside);
        let mut forms: Vec<Form> = match self.stand {
            Stand::ByRoom => under.map(Form::Under).take(1).chain(beside).collect(),
            Stand::SideBySide => under.filter(|each| *each == count).map(Form::Under).collect(),
            Stand::Stacked => vec![Form::Beside(1)],
        };
        if self.stand != Stand::Stacked && self.shared(width).is_some() {
            forms.insert(0, Form::Columns);
        }
        forms.retain(|form| self.rows(*form) <= height);
        forms.first().copied().unwrap_or(Form::Line)
    }

    /// Where the amounts begin, how wide they are, and where the bars beside them begin.
    fn columns(&self) -> (u16, u16, u16) {
        let all = self.all.iter().map(|one| (cells(&one.name), one.said_cells()));
        let all = all.chain(self.widths.iter().map(|(name, most)| (cells(name), *most)));
        let (name, said) = all.fold((6, 0), |(name, said), one| (one.0.max(name), one.1.max(said)));
        let name = name + 1;
        (name, said, name + said + 2)
    }

    /// The cells of each name with its amount at its widest.
    fn stated(&self) -> impl Iterator<Item = u16> {
        self.widths.iter().map(|(name, most)| sum([cells(name), 1, *most]))
    }

    /// Where each meter begins and how much room it has, in the one line that all sets with the same widths share. None where that
    /// has no room, or a meter no place in it.
    fn shared(&self, width: u16) -> Option<Vec<(u16, u16)>> {
        let widths: Vec<u16> = self.stated().map(|wide| wide.max(BAR)).collect();
        let gaps = (widths.len() as u16).checked_sub(1).filter(|gaps| *gaps > 0 && !self.all.is_empty())?;
        // One cell apart will do, as only amounts at their widest come that near to the next.
        let apart = Some(width.checked_sub(sum(widths.iter().copied()))? / gaps).filter(|apart| *apart > 0)?;
        let even = Some(width / (gaps + 1)).filter(|even| widths.iter().all(|wide| wide + 2 <= *even));
        let mut next = 0_u16;
        let mut columns = self.widths.iter().zip(widths).enumerate().map(|(nth, ((name, _), wide))| {
            let x = next;
            next = x.saturating_add(even.unwrap_or(wide + apart));
            (name, x, if nth == usize::from(gaps) { width - x } else { next - x - 1 })
        });
        let places = self.all.iter().map(|one| columns.find(|(name, ..)| **name == one.name));
        places.map(|place| place.map(|(_, x, wide)| (x, wide))).collect()
    }

    /// Those that one line has room for, by their place, and what counts the others.
    fn in_line(&self, width: u16) -> (Vec<usize>, String) {
        let count = self.all.len();
        let wide = |shown: &[usize]| sum(shown.iter().map(|nth| self.all[*nth].words().saturating_add(2)));
        let more = |shown: usize| if shown < count { format!("+{}", count - shown) } else { String::new() };
        let fits = |shown: &[usize]| {
            let more = cells(&more(shown.len()));
            wide(shown).saturating_add(more) <= if more > 0 { width } else { width.saturating_add(2) }
        };
        let mut shown: Vec<usize> = (0..count).collect();
        if !fits(&shown) {
            shown.sort_by_key(|nth| self.all[*nth].style.is_none());
            let order = std::mem::take(&mut shown);
            for nth in &order {
                shown.push(*nth);
                if !fits(&shown) {
                    shown.pop();
                }
            }
            if shown.is_empty() {
                shown.push(order[0]);
            }
            shown.sort_unstable();
        }
        let more = more(shown.len());
        (shown, more)
    }
}

impl Meter<'_> {
    fn words(&self) -> u16 {
        sum([cells(&self.name), 1, self.said_cells()])
    }

    fn said_cells(&self) -> u16 {
        cells(&self.said).max(self.most)
    }
}

#[derive(Clone, Copy)]
enum Form {
    /// So many to a row, each bar under its amount.
    Under(u16),
    /// So many to a row, each bar beside its amount.
    Beside(u16),
    /// All in one row, in the columns of all sets with the same widths.
    Columns,
    Line,
}

const BAR: u16 = 10;
const LEAST_BAR: u16 = 4;
const SHORT_BAR: u16 = 5;
const APART: u16 = 3;
const LEAST_NAME: u16 = 4;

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
        if self.all.is_empty() {
            pen.put(0, 0, word(NONE, area.width), dim);
            return;
        }
        let words = |pen: &mut Pen, (x, y): (u16, u16), said_x: u16, wide: u16, one: &Meter| {
            let said = one.said_cells();
            let name = cut(&one.name, wide.saturating_sub(said + 1).max(wide.min(LEAST_NAME)));
            let after = pen.put(x, y, &name, dim) + 1;
            let said_x = said_x.min((x + wide).saturating_sub(said)).max(after);
            pen.put(said_x, y, &cut_figure(&one.said, (x + wide).saturating_sub(said_x)), tone(one))
        };
        let under = |pen: &mut Pen, (x, y): (u16, u16), wide: u16, one: &Meter| {
            words(pen, (x, y), 0, wide, one);
            bar(pen, x, y + 1, BAR.min(wide), one);
        };
        let (each, high) = match self.form(area.width, area.height) {
            Form::Under(each) => (each, 3),
            Form::Beside(each) => (each, 1),
            Form::Columns => {
                for (one, (x, wide)) in self.all.iter().zip(self.shared(area.width).unwrap_or_default()) {
                    under(&mut pen, (x, 0), wide, one);
                }
                return;
            }
            Form::Line => {
                let (shown, more) = self.in_line(area.width);
                let bars = (SHORT_BAR + 1).saturating_mul(shown.len() as u16);
                let wide = sum(shown.iter().map(|nth| self.all[*nth].words().saturating_add(2)));
                let has_bars = more.is_empty() && wide.saturating_add(bars) <= area.width.saturating_add(2);
                let end = area.width.saturating_sub(if more.is_empty() { 0 } else { cells(&more) + 1 });
                let mut x = 0;
                for one in shown.iter().map(|nth| &self.all[*nth]) {
                    x = words(&mut pen, (x, 0), 0, end.saturating_sub(x), one);
                    x += one.said_cells() - cells(&one.said);
                    if has_bars && one.share.is_some() {
                        bar(&mut pen, x + 1, 0, SHORT_BAR, one);
                        x += SHORT_BAR + 1;
                    }
                    x += 2;
                }
                pen.put(x.min(end + 1), 0, &more, dim);
                return;
            }
        };
        let (said_x, _, bar_x) = self.columns();
        let column = area.width / each;
        for (nth, one) in (0..).zip(&self.all) {
            let (x, y) = (nth % each * column, nth / each * high);
            if high > 1 {
                under(&mut pen, (x, y), column, one);
                continue;
            }
            let apart = if each > 1 { APART } else { 0 };
            words(&mut pen, (x, y), x + said_x, column.saturating_sub(apart), one);
            let room = column.saturating_sub(bar_x + apart).min(BAR);
            if room >= LEAST_BAR {
                bar(&mut pen, x + bar_x, y, room, one);
            }
        }
    }
}
