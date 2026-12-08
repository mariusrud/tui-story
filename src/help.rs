//! The help panel (feature `help`, spec stories 19 and 21): every action of the app's table, under
//! its group, groups in the order they first appear. [`lines`], [`text`] and [`Help`] are the
//! content, state and keys, with no drawing; [`draw`] is the default drawing, which dims an action
//! that isn't live where you are. [`text`] is also the help the contract test reads. Keys the
//! table doesn't hold (an editor's own, a dialog's) go in [`Section`]s after its groups, through
//! the `_with` forms.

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

/// What help shows in the keys column of an action with no key: it is reached from the Enter menu.
pub const MENU_ONLY: &str = "Enter menu";

/// One line of help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpLine<A> {
    /// A group's heading.
    Group(&'static str),
    /// A [`Section`]'s heading.
    Heading(String),
    /// An action: its keys, named and joined (`h, ←, Backspace`; [`MENU_ONLY`] for a menu-only action), and
    /// its label.
    Action { action: A, keys: String, label: &'static str },
    /// A row of a [`Section`]: keys that aren't the table's, and what they do.
    Note { keys: String, label: String },
    /// The space between groups.
    Blank,
}

/// Keys help lists that aren't the action table's: an editor's own keys, a dialog's. Shown after
/// the table's groups, under its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    /// Each row's keys, as they should be named, and what they do.
    pub rows: Vec<(String, String)>,
}

impl Section {
    pub fn new(title: impl Into<String>) -> Section {
        Section { title: title.into(), rows: vec![] }
    }

    /// Adds a row: its keys, named, and what they do.
    pub fn row(mut self, keys: impl Into<String>, label: impl Into<String>) -> Section {
        self.rows.push((keys.into(), label.into()));
        self
    }
}

/// Help's lines for `table`.
pub fn lines<A: Copy>(table: &[Row<A>]) -> Vec<HelpLine<A>> {
    lines_with(table, &[])
}

/// Help's lines for `table`, then each section.
pub fn lines_with<A: Copy>(table: &[Row<A>], sections: &[Section]) -> Vec<HelpLine<A>> {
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
            let keys = if keys.is_empty() { MENU_ONLY.to_string() } else { keys };
            out.push(HelpLine::Action { action: r.action, keys, label: r.label });
        }
    }
    for sec in sections {
        if !out.is_empty() {
            out.push(HelpLine::Blank);
        }
        out.push(HelpLine::Heading(sec.title.clone()));
        out.extend(sec.rows.iter().map(|(keys, label)| HelpLine::Note { keys: keys.clone(), label: label.clone() }));
    }
    out
}

/// The width of the widest keys column.
fn key_width<A>(lines: &[HelpLine<A>]) -> usize {
    lines
        .iter()
        .map(|l| match l {
            HelpLine::Action { keys, .. } | HelpLine::Note { keys, .. } => keys.width(),
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}

/// Help as plain text, one line each, an action's label ending its line.
pub fn text<A: Copy>(table: &[Row<A>]) -> String {
    text_with(table, &[])
}

/// Help as plain text with its sections after the table's groups.
pub fn text_with<A: Copy>(table: &[Row<A>], sections: &[Section]) -> String {
    let ls = lines_with(table, sections);
    let w = key_width(&ls);
    ls.iter()
        .map(|l| match l {
            HelpLine::Group(g) => g.to_string(),
            HelpLine::Heading(h) => h.clone(),
            HelpLine::Action { keys, label, .. } => format!("  {keys:<w$}  {label}"),
            HelpLine::Note { keys, label } => format!("  {keys:<w$}  {label}"),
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
        Help::with(table, &[])
    }

    /// Help over the table and its sections.
    pub fn with<A: Copy>(table: &[Row<A>], sections: &[Section]) -> Help {
        Help { list: List::new(lines_with(table, sections).len()).closing(&[Universal::Help, Universal::Parent]) }
    }

    /// The first line shown.
    pub fn top(&self) -> usize {
        self.list.selected().unwrap_or(0)
    }

    /// A key: the list's moves scroll; `?`, `esc` and the back keys (`h`, `←`, any the table adds)
    /// close, as they close the menu; the quit keys quit; anything else does nothing.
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
    draw_with(f, area, help, table, &[], live, theme);
}

/// The default drawing with sections after the table's groups, their keys as the table's are. The
/// box is as wide as its longest line, up to the screen; it returns its inside, for an app that
/// parks the terminal cursor there.
pub fn draw_with<A: Copy>(
    f: &mut Frame,
    area: Rect,
    help: &mut Help,
    table: &[Row<A>],
    sections: &[Section],
    live: impl Fn(A) -> bool,
    theme: &Theme,
) -> Rect {
    const TITLE: &str = "Keys (? or Esc closes)";
    let ls = lines_with(table, sections);
    let w = key_width(&ls);
    let widest = ls
        .iter()
        .map(|l| match l {
            HelpLine::Group(g) => g.width(),
            HelpLine::Heading(h) => h.width(),
            HelpLine::Note { label, .. } => 4 + w + label.width(),
            HelpLine::Action { label, .. } => 4 + w + label.width(),
            HelpLine::Blank => 0,
        })
        .max()
        .unwrap_or(0)
        .max(TITLE.width() + 2);
    let width = u16::try_from(widest + 2).unwrap_or(u16::MAX);
    let r = popup(area, width, area.height.saturating_sub(2).max(3));
    let inner = frame(f, r, TITLE, theme);
    let top = help.clamp(inner.height as usize);
    let shown: Vec<Line> = ls
        .into_iter()
        .skip(top)
        .take(inner.height as usize)
        .map(|l| match l {
            HelpLine::Group(g) => Line::styled(g, theme.title),
            HelpLine::Heading(h) => Line::styled(h, theme.title),
            HelpLine::Note { keys, label } => Line::from(vec![
                Span::raw("  "),
                Span::styled(format!("{keys:<w$}"), theme.key),
                Span::raw("  "),
                Span::styled(label, theme.text),
            ]),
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
    inner
}
