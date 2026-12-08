//! The look every default drawing takes. [`Theme::default`] is the ANSI rule (spec story 26): the
//! terminal's own 16 colours, the background never painted except the selected row in bright black,
//! keys in bold. An app restyles a part by passing its own `Theme`, or a whole palette at once with
//! [`Theme::map`] (`atlas`'s truecolor look is `Theme::default().map(truecolor::map)`). Why parts
//! take a theme rather than fix a look: `docs/adr/2026-12-07_defaults-not-a-lock.md`.

use ratatui::style::{Color, Modifier, Style};

/// The styles a shared part draws with. Every field is a plain ratatui [`Style`]; one left at
/// `Style::new()` draws in the terminal's own colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Ordinary text.
    pub text: Style,
    /// Secondary text: a key's description, a line that doesn't apply where you are.
    pub dim: Style,
    /// A key's name, in the key bar, help and the Enter menu.
    pub key: Style,
    /// The highlighted row of a list, or the highlighted button of a dialog.
    pub selected: Style,
    /// An overlay's title and help's group headings.
    pub title: Style,
    /// An overlay's border.
    pub border: Style,
    /// An error message.
    pub error: Style,
    /// The button of a destructive answer ("Move to Trash").
    pub danger: Style,
}

impl Default for Theme {
    fn default() -> Theme {
        Theme {
            text: Style::new(),
            dim: Style::new().fg(Color::DarkGray),
            key: Style::new().add_modifier(Modifier::BOLD),
            selected: Style::new().bg(Color::DarkGray),
            title: Style::new().add_modifier(Modifier::BOLD),
            border: Style::new(),
            error: Style::new().fg(Color::Red),
            danger: Style::new().fg(Color::Red),
        }
    }
}

impl Theme {
    /// Every colour of every style through `f` (a palette), modifiers and unpainted colours kept.
    pub fn map(self, f: impl Fn(Color) -> Color) -> Theme {
        let m =
            |s: Style| Style { fg: s.fg.map(&f), bg: s.bg.map(&f), underline_color: s.underline_color.map(&f), ..s };
        Theme {
            text: m(self.text),
            dim: m(self.dim),
            key: m(self.key),
            selected: m(self.selected),
            title: m(self.title),
            border: m(self.border),
            error: m(self.error),
            danger: m(self.danger),
        }
    }
}
