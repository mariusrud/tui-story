use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::Span;
use ratatui::widgets::Widget;

use super::{Pen, Tones, UNKNOWN, cells, cut, cut_figure};

const DIGITS: [[&str; 3]; 10] = [
    ["█▀█", "█ █", "▀▀▀"],
    ["▄█ ", " █ ", "▀▀▀"],
    ["▀▀█", "█▀▀", "▀▀▀"],
    ["▀▀█", "▀▀█", "▀▀▀"],
    ["█ █", "▀▀█", "  ▀"],
    ["█▀▀", "▀▀█", "▀▀▀"],
    ["█▀▀", "█▀█", "▀▀▀"],
    ["▀▀█", "  █", "  ▀"],
    ["█▀█", "█▀█", "▀▀▀"],
    ["█▀█", "▀▀█", "▀▀▀"],
];
const QUESTION: [&str; 3] = ["▀▀█", " ▀▀", " ▀ "];
/// A digit with the gap after it.
const DIGIT: u16 = 4;
const LEAST_WORDS: u16 = 12;

/// One amount with words beside it: large digits three lines high, or in a line where the place is lower or narrower.
#[derive(Debug, Clone)]
pub struct Number<'a> {
    value: Option<u64>,
    words: Cow<'a, str>,
    of: Option<u64>,
    note: Span<'a>,
    tones: Tones,
}

impl<'a> Number<'a> {
    /// `words` say what is counted ("workers free"). For `None` they are followed by "not known".
    pub fn new(value: impl Into<Option<u64>>, words: impl Into<Cow<'a, str>>) -> Self {
        let (value, words) = (value.into(), words.into());
        Number { value, words, of: None, note: Span::default(), tones: Tones::default() }
    }

    /// How many there are in all.
    pub fn of(mut self, all: u64) -> Self {
        self.of = Some(all);
        self
    }

    /// What follows from it, or why it isn't known. Without a style of its own it is dim.
    pub fn note(mut self, note: impl Into<Span<'a>>) -> Self {
        self.note = note.into();
        self
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, width: u16) -> u16 {
        if self.is_large(width) { 3 } else { 1 + u16::from(!self.note.content.is_empty()) }
    }

    fn figure(&self) -> Vec<[&'static str; 3]> {
        match self.value {
            Some(value) => value.to_string().bytes().map(|digit| DIGITS[usize::from(digit - b'0')]).collect(),
            None => vec![QUESTION],
        }
    }

    fn is_large(&self, width: u16) -> bool {
        self.figure().len() as u16 * DIGIT + 1 + LEAST_WORDS <= width
    }
}

impl Widget for &Number<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Tones { strong, dim, unknown, .. } = self.tones;
        let mut pen = Pen { buf, area };
        let is_large = area.height >= 3 && self.is_large(area.width);
        let mut words = self.words.to_string();
        let mut note = self.note.content.to_string();
        let tone = if self.value.is_some() { strong } else { unknown };
        let (mut x, mut words_x) = (0, 0);
        match self.value {
            None => {
                let whole = format!("{words}: {UNKNOWN}");
                words = if is_large || cells(&whole) <= area.width { whole } else { format!("? {words}") };
            }
            Some(_) if is_large => {
                let of = self.of.map(|all| format!("of {all}"));
                note = of.into_iter().chain([note]).filter(|said| !said.is_empty()).collect::<Vec<_>>().join(". ");
            }
            Some(value) => {
                let whole = value.to_string();
                let value = cut_figure(&whole, area.width);
                words_x = pen.put(0, 0, &value, strong.add_modifier(Modifier::BOLD)) + 1;
                words = self.of.map_or_else(String::new, |all| format!("of {all} ")) + &words;
                if value != whole {
                    words.clear();
                }
            }
        }
        if is_large {
            for shape in self.figure() {
                for (y, part) in (0..).zip(shape) {
                    pen.put(x, y, part, tone);
                }
                x += DIGIT;
            }
            x += 1;
            words_x = x;
        }
        pen.put(words_x, 0, &cut_figure(&words, area.width.saturating_sub(words_x)), tone);
        let room = area.width.saturating_sub(x);
        let (first, rest) = if is_large { split(&note, room) } else { (&*note, "") };
        let style = dim.patch(self.note.style);
        pen.put(x, 1, &cut_figure(first, room), style);
        pen.put(x, 2, &cut(rest, room), style);
    }
}

/// The words of `text` that fit in so many cells, and the others.
fn split(text: &str, width: u16) -> (&str, &str) {
    if cells(text) <= width {
        return (text, "");
    }
    let fits = text.match_indices(' ').take_while(|(at, _)| cells(&text[..*at]) <= width).last();
    fits.map_or((text, ""), |(at, _)| (&text[..at], &text[at + 1..]))
}
