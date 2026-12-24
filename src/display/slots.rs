use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{NONE, Pen, Tones, cells, cut, word};

/// Somebody who holds places.
#[derive(Debug, Clone)]
pub struct Held<'a> {
    name: Cow<'a, str>,
    count: u32,
    style: Style,
}

impl<'a> Held<'a> {
    /// Without a foreground in `style` the places are shaded, each holder's unlike those beside it.
    pub fn new(name: impl Into<Cow<'a, str>>, count: u32, style: Style) -> Self {
        Held { name: name.into(), count, style }
    }
}

/// So many places as squares, each free or held, with the names of the holders under them. Where the squares have no room,
/// one line has a small one for each.
#[derive(Debug, Clone)]
pub struct Slots<'a> {
    size: u32,
    free: Option<u32>,
    held: Vec<Held<'a>>,
    tones: Tones,
}

impl<'a> Slots<'a> {
    /// `held` in the order they stand. What of `size` is then neither held nor free is held by somebody without a name, or,
    /// where `free` is `None`, not known. Every place that is held is drawn, though they be more than `size`.
    pub fn new(size: u32, free: impl Into<Option<u32>>, held: impl IntoIterator<Item = Held<'a>>) -> Self {
        Slots { size, free: free.into(), held: held.into_iter().collect(), tones: Tones::default() }
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = tones;
        self
    }

    pub fn height(&self, width: u16) -> u16 {
        self.places(width).map_or(1, |places| places.last().map_or(1, |(.., row)| (row + 1) * ROW))
    }

    fn groups(&self) -> Vec<Group<'_>> {
        let Tones { dim, faint, unknown, .. } = self.tones;
        let held = self.held.iter().fold(0, |all: u32, held| all.saturating_add(held.count));
        let mut left = self.size.max(held);
        let mut take = |count: u32| {
            let taken = count.min(left);
            left -= taken;
            taken
        };
        let is_plain = |style: Style| style.fg.is_none();
        let mut groups = Vec::new();
        for (nth, held) in self.held.iter().enumerate() {
            let shade = if is_plain(held.style) { nth % 3 } else { 0 };
            let (top, small) = [("███", "▪"), ("▓▓▓", "■"), ("▒▒▒", "▮")][shade];
            let look = Look { top, small, style: held.style };
            groups.push(Group { name: &held.name, count: take(held.count), look });
        }
        let free = take(self.free.unwrap_or(0));
        let other = match self.free {
            Some(_) if is_plain(dim) => Look { top: "░░░", small: "░", style: dim },
            Some(_) => Look { top: "███", small: "▪", style: dim },
            None => Look { top: "▛?▜", small: "?", style: unknown },
        };
        groups.push(Group { name: "", count: take(u32::MAX), look: other });
        groups.push(Group { name: "", count: free, look: Look { top: "▛▀▜", small: "▫", style: faint } });
        groups.retain(|group| group.count > 0);
        groups
    }

    /// Each square with its group, column and row. `None` where the width has no room for one.
    fn places(&self, width: u16) -> Option<Vec<(usize, u16, u16)>> {
        if width < SQUARE {
            return None;
        }
        let mut places = Vec::new();
        let (mut x, mut row) = (0, 0);
        for (nth, group) in self.groups().iter().enumerate() {
            let name = cells(group.name).min(MOST_NAME);
            let squares = (group.count.min(u32::from(width)) as u16).saturating_mul(CELL) - 1;
            if x > 0 && !group.name.is_empty() && x + squares.max(name).min(width) > width {
                (x, row) = (0, row + 1);
            }
            let from = (x, row);
            for _ in 0..group.count {
                if x + SQUARE > width {
                    (x, row) = (0, row + 1);
                }
                if row >= MOST_ROWS {
                    return None;
                }
                places.push((nth, x, row));
                x += CELL;
            }
            if row == from.1 && name > 0 {
                x = x.max(from.0 + name + 2);
            }
        }
        Some(places)
    }
}

struct Look<'a> {
    top: &'a str,
    small: &'a str,
    style: Style,
}

struct Group<'a> {
    name: &'a str,
    count: u32,
    look: Look<'a>,
}

const SQUARE: u16 = 3;
/// A square with the gap after it.
const CELL: u16 = 4;
/// The lines of a square with the name under it.
const ROW: u16 = 3;
const MOST_ROWS: u16 = 4;
const MOST_NAME: u16 = 16;

impl Widget for &Slots<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut pen = Pen { buf, area };
        let groups = self.groups();
        if groups.is_empty() {
            pen.put(0, 0, word(NONE, area.width), self.tones.dim);
            return;
        }
        if area.height >= self.height(area.width).max(ROW)
            && let Some(places) = self.places(area.width)
        {
            let mut named = None;
            for (nth, x, row) in places {
                let Group { name, count, look } = &groups[nth];
                pen.put(x, row * ROW, look.top, look.style);
                pen.put(x, row * ROW + 1, "▀▀▀", look.style);
                if named.replace(nth) != Some(nth) {
                    let room = (*count as u16 * CELL - 1).max(MOST_NAME).min(area.width - x);
                    pen.put(x, row * ROW + 2, &cut(name, room), self.tones.dim);
                }
            }
            return;
        }
        let all = groups.iter().map(|group| u64::from(group.count) + 1).sum::<u64>().saturating_sub(1);
        let fits = all <= u64::from(area.width);
        let end = if fits { area.width } else { area.width.saturating_sub(1) };
        let mut x = 0;
        for Group { count, look, .. } in &groups {
            let shown = (*count).min(u32::from(end.saturating_sub(x)));
            x = pen.put(x, 0, &look.small.repeat(shown as usize), look.style) + 1;
        }
        if !fits {
            pen.put(end, 0, "+", self.tones.dim);
        }
    }
}
