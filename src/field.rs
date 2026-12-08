//! The one-line text field every input in every app uses, so each moves and deletes the way a Mac
//! text field does: Option (Alt) by word, Cmd (Super) by line, Shift with any move selects, and the
//! readline keys do the same in a terminal that doesn't report Cmd. A word is a run of letters and
//! digits, as in the Claude Code prompt: `_`, `-`, `.`, `/` and `'` all part words (the author, 2026-12-07,
//! over the Mac's Unicode rule, which keeps `a_b` and `don't` whole).
//!
//! The motions are public functions over a string and a byte position, so a multi-line editor
//! (atlas) moves by the same rules over its own buffer.

use std::ops::Range;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Whether a character (grapheme cluster) belongs to a word: its first char is a letter or digit.
fn is_word(g: &str) -> bool {
    g.chars().next().is_some_and(char::is_alphanumeric)
}

/// Option-→: the end of the word at or after byte `at` in `s`. From inside a word it goes to that
/// word's end; from between words, over the gap to the next word's end.
pub fn word_right(s: &str, at: usize) -> usize {
    let mut seen = false;
    for (i, g) in s[at..].grapheme_indices(true) {
        match (is_word(g), seen) {
            (true, _) => seen = true,
            (false, true) => return at + i,
            (false, false) => {}
        }
    }
    s.len()
}

/// Option-←: the start of the word at or before byte `at` in `s`, by the same rule as [`word_right`].
pub fn word_left(s: &str, at: usize) -> usize {
    let mut seen = false;
    for (i, g) in s[..at].grapheme_indices(true).rev() {
        match (is_word(g), seen) {
            (true, _) => seen = true,
            (false, true) => return i + g.len(),
            (false, false) => {}
        }
    }
    0
}

/// Cmd-←: the start of the line holding byte `at`.
pub fn line_start(s: &str, at: usize) -> usize {
    s[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Cmd-→: the end of the line holding byte `at` (before its newline).
pub fn line_end(s: &str, at: usize) -> usize {
    s[at..].find('\n').map_or(s.len(), |i| at + i)
}

/// ←: the start of the character (grapheme cluster) before byte `at`.
pub fn char_left(s: &str, at: usize) -> usize {
    s[..at].grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
}

/// →: the end of the character (grapheme cluster) after byte `at`.
pub fn char_right(s: &str, at: usize) -> usize {
    s[at..].graphemes(true).next().map_or(at, |g| at + g.len())
}

/// What a key did to a field. `Ignored` hands the key back to the caller (Enter, Esc, Up, Down, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Changed,
    Moved,
    Ignored,
}

/// The text, the cursor, an optional selection anchor, and the undo history.
/// Positions are byte offsets, always on a character boundary.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Field {
    text: String,
    at: usize,
    /// The selection's fixed end; the cursor is its moving end.
    anchor: Option<usize>,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    /// The last change was a typed character, so the next one joins its undo step.
    typing: bool,
    /// A path prompt: pastes read through the path codec, `~` meaning this folder.
    home: Option<PathBuf>,
    /// What Cmd-C or Cmd-X last handed back for the pasteboard ([`Field::take_copied`]).
    copied: Option<String>,
}

/// What fits in a given width: the text shown, the cursor's column, and the selected columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// The visible text; a cut-off start shows as `…`.
    pub text: String,
    /// The caret's column, where the terminal cursor goes.
    pub cursor: usize,
    /// The columns of `text` that are selected.
    pub selected: Option<Range<usize>>,
}

impl Field {
    /// The text with the cursor at its end.
    pub fn new(text: impl Into<String>) -> Field {
        let text = text.into();
        Field { at: text.len(), text, ..Field::default() }
    }

    /// Marks the field as a path prompt: a paste is read through the path codec
    /// ([`crate::paths::read`]) in any form it arrives in, and shows plain, `~` for `home`
    /// ([`crate::paths::home`] for the user's).
    pub fn for_paths(self, home: &Path) -> Field {
        Field { home: Some(home.to_path_buf()), ..self }
    }

    /// The paths a path prompt holds, read through the codec. Empty for a field that isn't one.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.home.as_deref().map_or_else(Vec::new, |home| crate::paths::read(&self.text, home))
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Empties the field and its history; a path prompt stays one.
    pub fn clear(&mut self) {
        *self = Field { home: self.home.take(), ..Field::default() };
    }

    /// The cursor, a byte offset.
    pub fn cursor(&self) -> usize {
        self.at
    }

    /// The text left of the cursor.
    pub fn before(&self) -> &str {
        &self.text[..self.at]
    }

    /// The selected bytes, if any are.
    pub fn selection(&self) -> Option<Range<usize>> {
        let a = self.anchor?;
        (a != self.at).then(|| a.min(self.at)..a.max(self.at))
    }

    /// The selected text, empty when nothing is selected.
    pub fn selected(&self) -> &str {
        self.selection().map_or("", |r| &self.text[r])
    }

    /// Moves the cursor to `to`, selecting from where it was when `select`.
    fn go(&mut self, to: usize, select: bool) -> Edit {
        if select {
            self.anchor.get_or_insert(self.at);
        } else {
            self.anchor = None;
        }
        self.at = to;
        self.typing = false;
        Edit::Moved
    }

    /// Records the state before a change, for undo.
    fn checkpoint(&mut self) {
        self.undo.push((self.text.clone(), self.at));
        self.redo.clear();
    }

    /// Replaces `r` with `s`, leaving the cursor after it. One undo step unless `typing` continues a
    /// run of typed characters.
    fn replace(&mut self, r: Range<usize>, s: &str, typing: bool) -> Edit {
        if r.is_empty() && s.is_empty() {
            return self.go(self.at, false);
        }
        if !(typing && self.typing && self.selection().is_none()) {
            self.checkpoint();
        }
        self.text.replace_range(r.clone(), s);
        self.at = r.start + s.len();
        self.anchor = None;
        self.typing = typing;
        Edit::Changed
    }

    /// Deletes between the cursor and `to`, or only the selection when there is one (as a Mac does,
    /// whatever the delete key's reach).
    fn cut(&mut self, to: usize) -> Edit {
        let r = self.selection().unwrap_or(to.min(self.at)..to.max(self.at));
        self.replace(r, "", false)
    }

    /// Inserts `s` at the cursor, over the selection.
    fn insert(&mut self, s: &str, typing: bool) -> Edit {
        let r = self.selection().unwrap_or(self.at..self.at);
        self.replace(r, s, typing)
    }

    fn restore(&mut self, from_redo: bool) -> Edit {
        let (from, to) = if from_redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some((text, at)) = from.pop() else { return Edit::Moved };
        to.push((std::mem::replace(&mut self.text, text), self.at));
        self.at = at;
        self.anchor = None;
        self.typing = false;
        Edit::Changed
    }

    /// Cmd-Z: back one change.
    pub fn undo(&mut self) -> Edit {
        self.restore(false)
    }

    /// Cmd-Shift-Z: forward one undone change.
    pub fn redo(&mut self) -> Edit {
        self.restore(true)
    }

    /// Cmd-A: selects the whole field.
    fn select_all(&mut self) -> Edit {
        self.anchor = Some(0);
        self.at = self.text.len();
        self.typing = false;
        Edit::Moved
    }

    /// What Cmd-C or Cmd-X last copied, once: the app puts it on the pasteboard
    /// ([`crate::paths::to_pasteboard`]), since a field has none of its own.
    pub fn take_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    /// A bracketed paste: one insert and one undo step. Trailing line ends are dropped and inner ones
    /// become spaces, so a paste never submits the field.
    pub fn paste(&mut self, text: &str) -> Edit {
        if let Some(home) = &self.home {
            let paths = crate::paths::read(text, home);
            let r = self.selection().unwrap_or(self.at..self.at);
            let alone = self.text.len() == r.len();
            let shown: Vec<String> = paths.iter().map(|p| crate::paths::tilde(p, home)).collect();
            // Alone in the field, one path shows plain; beside anything else each is quoted where it
            // needs it, and always where it isn't on disk yet (the reader can't split plain words it
            // can't find), so the field still reads back as separate paths.
            let text = match shown.as_slice() {
                [one] if alone => one.clone(),
                _ => paths
                    .iter()
                    .zip(&shown)
                    .map(|(p, s)| if p.exists() { crate::paths::quote(s) } else { crate::paths::quote_always(s) })
                    .collect::<Vec<_>>()
                    .join(" "),
            };
            return self.insert(&text, false);
        }
        let text = text.trim_end_matches(['\r', '\n']).replace("\r\n", " ").replace(['\r', '\n'], " ");
        self.insert(&text, false)
    }

    /// Applies one key: typing, moving or selecting (by character, word or line), deleting (the
    /// same), undo and redo, Cmd-A, and Cmd-C and Cmd-X ([`Field::take_copied`]). Anything else comes
    /// back `Ignored`.
    pub fn key(&mut self, k: KeyEvent) -> Edit {
        let m = k.modifiers;
        let ctrl = m.contains(KeyModifiers::CONTROL);
        let alt = m.contains(KeyModifiers::ALT);
        let cmd = m.contains(KeyModifiers::SUPER);
        // A terminal may report Shift with a modifier only through the letter's case (Option-Shift-←
        // as Alt-B), so a capital under a modifier selects, and is read as its small letter.
        let code = match k.code {
            KeyCode::Char(c) if ctrl || alt || cmd => KeyCode::Char(c.to_ascii_lowercase()),
            code => code,
        };
        let shift = m.contains(KeyModifiers::SHIFT) || code != k.code;
        let (s, at) = (self.text.as_str(), self.at);
        let (start, end) = (line_start(s, at), line_end(s, at));
        let word = alt || ctrl;
        match code {
            KeyCode::Char('z') if cmd => {
                if shift {
                    self.redo()
                } else {
                    self.undo()
                }
            }
            KeyCode::Left if cmd => self.go(start, shift),
            KeyCode::Right if cmd => self.go(end, shift),
            KeyCode::Left if word => self.go(word_left(s, at), shift),
            KeyCode::Right if word => self.go(word_right(s, at), shift),
            KeyCode::Left => match self.selection() {
                Some(r) if !shift => self.go(r.start, false),
                _ => self.go(char_left(s, at), shift),
            },
            KeyCode::Right => match self.selection() {
                Some(r) if !shift => self.go(r.end, false),
                _ => self.go(char_right(s, at), shift),
            },
            KeyCode::Home => self.go(start, shift),
            KeyCode::End => self.go(end, shift),
            KeyCode::Backspace if cmd => self.cut(start),
            KeyCode::Backspace if word => self.cut(word_left(s, at)),
            KeyCode::Backspace => self.cut(char_left(s, at)),
            KeyCode::Delete if cmd => self.cut(end),
            KeyCode::Delete if word => self.cut(word_right(s, at)),
            KeyCode::Delete => self.cut(char_right(s, at)),
            KeyCode::Char(c) if ctrl => match c {
                'a' => self.go(start, shift),
                'e' => self.go(end, shift),
                'b' => self.go(char_left(s, at), shift),
                'f' => self.go(char_right(s, at), shift),
                'u' => self.cut(start),
                'k' => self.cut(end),
                'w' => self.cut(word_left(s, at)),
                'd' => self.cut(char_right(s, at)),
                'h' => self.cut(char_left(s, at)),
                _ => Edit::Ignored,
            },
            // No Alt letter types: Option's own characters never reach a field.
            KeyCode::Char(c) if alt => match c {
                'b' => self.go(word_left(s, at), shift),
                'f' => self.go(word_right(s, at), shift),
                'd' => self.cut(word_right(s, at)),
                _ => Edit::Ignored,
            },
            KeyCode::Char('a') if cmd => self.select_all(),
            KeyCode::Char('c' | 'x') if cmd => match self.selection() {
                None => Edit::Ignored,
                Some(r) => {
                    self.copied = Some(self.text[r.clone()].to_string());
                    if code == KeyCode::Char('x') { self.replace(r, "", false) } else { Edit::Moved }
                }
            },
            KeyCode::Char(_) if cmd => Edit::Ignored,
            KeyCode::Char(c) => self.insert(c.encode_utf8(&mut [0; 4]), true),
            _ => Edit::Ignored,
        }
    }

    /// What fits in `width` columns, scrolled so the cursor shows (its column always inside), with
    /// the cursor's column and the selected columns.
    pub fn view(&self, width: usize) -> View {
        let lead = |from: usize| if from > 0 { "…" } else { "" };
        let mut from = 0;
        while from < self.at && lead(from).width() + self.text[from..self.at].width() >= width {
            from = char_right(&self.text, from);
        }
        let mut text = String::from(lead(from));
        let mut to = from;
        for g in self.text[from..].graphemes(true) {
            if text.width() + g.width() > width {
                break;
            }
            text.push_str(g);
            to += g.len();
        }
        let col = |i: usize| lead(from).width() + self.text[from..i.clamp(from, to)].width();
        let selected = self.selection().map(|r| col(r.start)..col(r.end)).filter(|r| !r.is_empty());
        View { text, cursor: col(self.at), selected }
    }
}
