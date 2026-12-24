//! Displays (feature `displays`): ways to draw a shape of data, which know nothing of where it comes from.
//!
//! | Display | What it takes |
//! |---|---|
//! | [`Number`] | one amount, with words beside it |
//! | [`Meters`] | amounts out of so much, in line with each other |
//! | [`Slots`] | so many places, each free or held by somebody |
//! | [`Chart`] | an amount for each step of time |
//! | [`Parts`] | a whole and its parts |
//! | [`Rows`] | rows of properties, in columns that give way |
//!
//! What holds for all of them:
//!
//! - A reference to one is a ratatui [`Widget`](ratatui::widgets::Widget). It keeps no state, and paints only the cells it
//!   uses, so an app may paint over them (a fade) or under them (a wash).
//! - `height` is how many lines the full form takes at a width. In a lower or narrower place it draws a smaller form.
//! - `None` is what isn't known. It is never drawn as nothing, and little is never drawn as nothing.
//! - With styles that have no foreground (`NO_COLOR`) shades and shapes tell apart what colours otherwise do.

mod chart;
mod meters;
mod number;
mod parts;
mod rows;
mod slots;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub use chart::Chart;
pub use meters::{Meter, Meters, Stand};
pub use number::Number;
pub use parts::{Part, Parts};
pub use rows::{Cell, Column, Kind, Rows};
pub use slots::{Held, Slots};

const UNKNOWN: &str = "not known";
const NONE: &str = "none";
/// No text counts as wider, so that a row of them can be summed.
const MOST: usize = 4096;

/// The styles of what a display draws by itself. What stands for the app's own data (a job, a part, an alarm) brings its
/// own style. The default is the terminal's own sixteen colours, which suit a light and a dark ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tones {
    /// The answer: a number, the newest step of a chart.
    pub strong: Style,
    /// Values and words.
    pub text: Style,
    /// Names beside values, notes, older steps.
    pub dim: Style,
    /// What is empty or free, scales and lines.
    pub faint: Style,
    /// The words for what isn't known.
    pub unknown: Style,
}

impl Default for Tones {
    fn default() -> Tones {
        let grey = Style::new().fg(Color::DarkGray);
        Tones { dim: grey, faint: grey, unknown: Style::new().fg(Color::Yellow), ..Tones::plain() }
    }
}

impl Tones {
    /// No colour at all, for `NO_COLOR`.
    pub fn plain() -> Tones {
        let none = Style::new();
        Tones { strong: none, text: none, dim: none, faint: none, unknown: none }
    }
}

/// Paints in cells counted from the corner of an area, and nothing outside it.
struct Pen<'a> {
    buf: &'a mut Buffer,
    area: Rect,
}

impl Pen<'_> {
    fn put(&mut self, x: u16, y: u16, text: &str, style: Style) -> u16 {
        let (at_x, at_y) = (self.area.x.saturating_add(x), self.area.y.saturating_add(y));
        let seen = self.area.intersection(self.buf.area);
        if at_y < seen.bottom() && at_x < seen.right() {
            self.buf.set_stringn(at_x, at_y, text, usize::from(seen.right() - at_x), style);
        }
        x.saturating_add(cells(text))
    }

    fn right(&mut self, right: u16, y: u16, text: &str, style: Style) {
        self.put(right.saturating_sub(cells(text)), y, text, style);
    }
}

fn cells(text: &str) -> u16 {
    text.width().min(MOST) as u16
}

/// `text` in so many cells, with `…` for what is left out.
fn cut(text: &str, width: u16) -> String {
    let text = text.replace(char::is_control, "\u{fffd}");
    if cells(&text) <= width {
        return text;
    }
    let mut out = String::new();
    for grapheme in text.graphemes(true) {
        if cells(&out) + cells(grapheme) + 1 > width {
            break;
        }
        out.push_str(grapheme);
    }
    if width > 0 {
        out.push('…');
    }
    out
}
