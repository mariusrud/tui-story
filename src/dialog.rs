//! Prompt and confirm dialogs (feature `dialog`, spec stories 17 and 23). A dialog keeps its own few
//! keys, shown inside it; `esc` always leaves it and the quit keys quit (the shared rule,
//! [`crate::keys::exit`]). A destructive confirm defaults to Cancel. [`Choice`], [`Confirm`] and
//! [`Prompt`] are the state and keys, with no drawing; [`draw_choice`], [`draw_confirm`] and
//! [`draw_prompt`] are the default drawings.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::draw::{frame_with_keys, keys_width, popup};
use crate::field::{Edit, Field};
use crate::keys::{Exit, Key, Row, Universal, exit, table_key, verb_of};
use crate::theme::Theme;

/// What a key did to a [`Choice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Still open (the highlight may have moved).
    Stay,
    /// Enter on the button at this index.
    Pick(usize),
    /// `esc`: left without an answer.
    Cancel,
    Quit,
    /// Not a dialog key: the app's own key for this dialog ("apply to all"), or nothing.
    Unhandled,
}

/// A question with a row of buttons, one highlighted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub title: String,
    pub text: Vec<String>,
    buttons: Vec<String>,
    sel: usize,
    /// The button that destroys something, drawn in the theme's danger style.
    danger: Option<usize>,
}

/// Between buttons: the parent and up verbs (with any keys the table adds to them) and Shift-Tab go
/// left, into, down and Tab go right. -1, +1 or none.
fn step<A: Copy>(table: &[Row<A>], k: KeyEvent) -> Option<isize> {
    let key = table_key(k);
    match key.code {
        KeyCode::BackTab if key.mods.is_empty() => return Some(-1),
        KeyCode::Tab if key.mods.is_empty() => return Some(1),
        _ => {}
    }
    match verb_of(table, key)? {
        Universal::Parent | Universal::Up => Some(-1),
        Universal::Into | Universal::Down => Some(1),
        _ => None,
    }
}

impl Choice {
    /// A question and its buttons, the first highlighted.
    pub fn new(title: impl Into<String>, text: Vec<String>, buttons: &[&str]) -> Choice {
        Choice {
            title: title.into(),
            text,
            buttons: buttons.iter().map(|b| b.to_string()).collect(),
            sel: 0,
            danger: None,
        }
    }

    pub fn buttons(&self) -> &[String] {
        &self.buttons
    }

    /// The highlighted button.
    pub fn selected(&self) -> usize {
        self.sel
    }

    pub fn select(&mut self, i: usize) {
        self.sel = i.min(self.buttons.len().saturating_sub(1));
    }

    /// The button that destroys something, if one does.
    pub fn danger(&self) -> Option<usize> {
        self.danger
    }

    pub fn key<A: Copy>(&mut self, table: &[Row<A>], k: KeyEvent) -> Reply {
        match exit(table, k, false) {
            Some(Exit::Close) => return Reply::Cancel,
            Some(Exit::Quit) => return Reply::Quit,
            None => {}
        }
        if k.code == KeyCode::Enter {
            return Reply::Pick(self.sel);
        }
        match step(table, k) {
            Some(d) => {
                self.select(self.sel.saturating_add_signed(d));
                Reply::Stay
            }
            None => Reply::Unhandled,
        }
    }
}

/// A confirm's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Stay,
    Yes,
    /// Cancel, by its button or by `esc`.
    No,
    Quit,
}

/// A yes-or-cancel question: buttons Cancel and the yes (named for what it does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub choice: Choice,
}

impl Confirm {
    /// An ordinary confirm: Enter answers yes.
    pub fn new(title: impl Into<String>, question: impl Into<String>, yes: &str) -> Confirm {
        let mut choice = Choice::new(title, vec![question.into()], &["Cancel", yes]);
        choice.sel = 1;
        Confirm { choice }
    }

    /// A confirm before something is destroyed: Enter answers Cancel unless the yes is highlighted,
    /// and the yes is drawn as dangerous.
    pub fn destructive(title: impl Into<String>, question: impl Into<String>, yes: &str) -> Confirm {
        let mut choice = Choice::new(title, vec![question.into()], &["Cancel", yes]);
        choice.danger = Some(1);
        Confirm { choice }
    }

    /// Enter answers the highlighted button; bare `y` answers yes and `n` answers no, whichever is
    /// highlighted, as a terminal confirm does.
    pub fn key<A: Copy>(&mut self, table: &[Row<A>], k: KeyEvent) -> Answer {
        match table_key(k) {
            key if key == Key::ch('y') => return Answer::Yes,
            key if key == Key::ch('n') => return Answer::No,
            _ => {}
        }
        match self.choice.key(table, k) {
            Reply::Pick(1) => Answer::Yes,
            Reply::Pick(_) | Reply::Cancel => Answer::No,
            Reply::Quit => Answer::Quit,
            Reply::Stay | Reply::Unhandled => Answer::Stay,
        }
    }
}

/// What a key did to a [`Prompt`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKey {
    /// Still open: the key edited the field, or did nothing.
    Stay,
    /// Enter: the app reads [`Prompt::field`]; it may keep the prompt open (a name taken).
    Submit,
    /// `esc`.
    Cancel,
    /// A quit key with Ctrl (a bare letter types).
    Quit,
}

/// A one-line question with a text [`Field`].
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub title: String,
    pub field: Field,
}

impl Prompt {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Prompt {
        Prompt { title: title.into(), field: Field::new(text) }
    }

    pub fn key<A: Copy>(&mut self, table: &[Row<A>], k: KeyEvent) -> PromptKey {
        match exit(table, k, true) {
            Some(Exit::Close) => return PromptKey::Cancel,
            Some(Exit::Quit) => return PromptKey::Quit,
            None => {}
        }
        if k.code == KeyCode::Enter {
            return PromptKey::Submit;
        }
        self.field.key(k);
        PromptKey::Stay
    }

    /// A bracketed paste: one insert, never a submit.
    pub fn paste(&mut self, text: &str) -> Edit {
        self.field.paste(text)
    }
}

/// A [`Choice`]'s own keys, shown on its border.
const CHOICE_KEYS: &[(&str, &str)] = &[("←→", "choose"), ("enter", "pick"), ("esc", "cancel")];
/// A [`Confirm`]'s own keys, shown on its border.
const CONFIRM_KEYS: &[(&str, &str)] = &[("y", "yes"), ("n", "no"), ("esc", "cancel")];
/// A [`Prompt`]'s own keys, shown on its border.
const PROMPT_KEYS: &[(&str, &str)] = &[("enter", "ok"), ("esc", "cancel")];

/// The default drawing of a [`Choice`]: a centred box with the text, then the buttons, the
/// highlighted one in the theme's selected style and a destructive one in its danger style, and its
/// own keys on the border. Returns the highlighted button's cell.
pub fn draw_choice(f: &mut Frame, area: Rect, c: &Choice, theme: &Theme) -> Position {
    draw_buttons(f, area, c, CHOICE_KEYS, theme)
}

/// The default drawing of a [`Confirm`]: a [`Choice`]'s, with `y` and `n` named on the border.
pub fn draw_confirm(f: &mut Frame, area: Rect, c: &Confirm, theme: &Theme) -> Position {
    draw_buttons(f, area, &c.choice, CONFIRM_KEYS, theme)
}

fn draw_buttons(f: &mut Frame, area: Rect, c: &Choice, keys: &[(&str, &str)], theme: &Theme) -> Position {
    let mut row = vec![Span::raw(" ")];
    let (mut x, mut at) = (1, 1);
    for (i, b) in c.buttons.iter().enumerate() {
        let label = format!("[ {b} ]");
        let mut style = if c.danger == Some(i) { theme.danger } else { theme.text };
        if i == c.sel {
            style = style.patch(theme.selected);
            at = x;
        }
        x += label.width() + 2;
        row.push(Span::styled(label, style));
        row.push(Span::raw("  "));
    }
    let row = Line::from(row);
    let w = c
        .text
        .iter()
        .map(|t| t.width() + 2)
        .chain([row.width(), c.title.width() + 4, keys_width(keys)])
        .max()
        .unwrap_or(20)
        + 4;
    let r = popup(area, w.max(36) as u16, c.text.len() as u16 + 4);
    let inner = frame_with_keys(f, r, &c.title, keys, theme);
    let mut lines: Vec<Line> = c.text.iter().map(|t| Line::styled(format!(" {t}"), theme.text)).collect();
    lines.push(Line::default());
    lines.push(row);
    f.render_widget(Paragraph::new(lines), inner);
    Position::new(inner.x + at as u16, inner.y + c.text.len() as u16 + 1)
}

/// The default drawing of a [`Prompt`]: a box titled with the question, the field scrolled to its
/// cursor, a selection in the theme's selected style. Returns the caret's cell, for the terminal's
/// bar cursor.
pub fn draw_prompt(f: &mut Frame, area: Rect, p: &Prompt, theme: &Theme) -> Position {
    let r = popup(area, 60, 3);
    let inner = frame_with_keys(f, r, &p.title, PROMPT_KEYS, theme);
    let v = p.field.view(inner.width.saturating_sub(1) as usize);
    let mut spans = vec![Span::raw(" ")];
    let cols: Vec<&str> = {
        use unicode_segmentation::UnicodeSegmentation;
        v.text.graphemes(true).collect()
    };
    let mut col = 0;
    for g in cols {
        let selected = v.selected.as_ref().is_some_and(|s| s.contains(&col));
        spans.push(Span::styled(g.to_string(), if selected { theme.text.patch(theme.selected) } else { theme.text }));
        col += g.width();
    }
    f.render_widget(Paragraph::new(Line::from(spans)), inner);
    Position::new(inner.x + (1 + v.cursor).min(inner.width as usize) as u16, inner.y)
}
