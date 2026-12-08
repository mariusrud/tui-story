//! The help panel (feature `help`, spec stories 19 and 21): every action of the app's table, under
//! its group, groups in the order they first appear. [`lines`], [`text`] and [`Help`] are the
//! content, state and keys, with no drawing; [`draw`] is the default drawing, which dims an action
//! that isn't live where you are. [`text`] is also the help the contract test reads.

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::draw::{frame, popup};
use crate::keys::{Exit, Row, Universal};
use crate::list::{List, Step};
use crate::theme::Theme;

/// One line of help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpLine<A> {
    /// A group's heading.
    Group(&'static str),
    /// An action: its keys, named and joined (`h, ←, Backspace`; empty for a menu-only action), and
    /// its label.
    Action { action: A, keys: String, label: &'static str },
    /// The space between groups.
    Blank,
}

/// Help's lines for `table`.
pub fn lines<A: Copy>(table: &[Row<A>]) -> Vec<HelpLine<A>> {
    let mut groups: Vec<&'static str> = Vec::new();
    for r in table {
        if !groups.contains(&r.group) {
            groups.push(r.group);
        }
    }
    let mut out = Vec::new();
    for g in groups {
        if !out.is_empty() {
            out.push(HelpLine::Blank);
        }
        out.push(HelpLine::Group(g));
        for r in table.iter().filter(|r| r.group == g) {
            let keys = r.keys().map(|k| k.to_string()).collect::<Vec<_>>().join(", ");
            out.push(HelpLine::Action { action: r.action, keys, label: r.label });
        }
    }
    out
}

/// The width of the widest keys column.
fn key_width<A>(lines: &[HelpLine<A>]) -> usize {
    lines.iter().map(|l| if let HelpLine::Action { keys, .. } = l { keys.width() } else { 0 }).max().unwrap_or(0)
}

/// Help as plain text, one line each, an action's label ending its line.
pub fn text<A: Copy>(table: &[Row<A>]) -> String {
    let ls = lines(table);
    let w = key_width(&ls);
    ls.iter()
        .map(|l| match l {
            HelpLine::Group(g) => g.to_string(),
            HelpLine::Action { keys, label, .. } => format!("  {keys:<w$}  {label}"),
            HelpLine::Blank => String::new(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The open panel: how far it is scrolled.
#[derive(Debug, Clone)]
pub struct Help {
    list: List,
}

impl Help {
    pub fn new<A: Copy>(table: &[Row<A>]) -> Help {
        Help { list: List::new(lines(table).len()).closing(&[Universal::Help]) }
    }

    /// The first line shown.
    pub fn top(&self) -> usize {
        self.list.selected().unwrap_or(0)
    }

    /// A key: the list's moves scroll; `?` and `esc` close, the quit keys quit; anything else does
    /// nothing.
    pub fn key<A: Copy>(&mut self, table: &[Row<A>], k: KeyEvent) -> Option<Exit> {
        match self.list.key(table, k, |_| false) {
            Step::Close => Some(Exit::Close),
            Step::Quit => Some(Exit::Quit),
            _ => None,
        }
    }

    /// Scrolled no further than the last screenful of `height` lines.
    fn clamp(&mut self, height: usize) -> usize {
        let max = self.list.len().saturating_sub(height);
        if self.top() > max {
            self.list.select(max);
        }
        self.top()
    }
}

/// The default drawing: a centred box of help, headings in the theme's title style, keys in its key
/// style, labels in its text style or, where `live` says the action doesn't apply, its dim style.
pub fn draw<A: Copy>(
    f: &mut Frame,
    area: Rect,
    help: &mut Help,
    table: &[Row<A>],
    live: impl Fn(A) -> bool,
    theme: &Theme,
) {
    let ls = lines(table);
    let w = key_width(&ls);
    let r = popup(area, 80, area.height.saturating_sub(2).max(3));
    let inner = frame(f, r, "Keys (? or Esc closes)", theme);
    let top = help.clamp(inner.height as usize);
    let shown: Vec<Line> = ls
        .into_iter()
        .skip(top)
        .take(inner.height as usize)
        .map(|l| match l {
            HelpLine::Group(g) => Line::styled(g, theme.title),
            HelpLine::Action { action, keys, label } => {
                let style = if live(action) { theme.text } else { theme.dim };
                Line::from(vec![
                    Span::raw("  "),
                    Span::styled(format!("{keys:<w$}"), theme.key),
                    Span::raw("  "),
                    Span::styled(label, style),
                ])
            }
            HelpLine::Blank => Line::default(),
        })
        .collect();
    f.render_widget(Paragraph::new(shown), inner);
}
