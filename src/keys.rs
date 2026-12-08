//! Keys and the contract as data. [`Universal`] is the executable form of the universal layer of
//! ADR `2026-12-04_terminal-keymap-contract`: a universal key changes there and here together
//! (`docs/adr/2026-12-07_the-contract-as-data.md`). An app's action table is a slice of [`Row`]s; a
//! row is a universal verb, whose keys come from here, or an app verb on the letters the ADR reserves
//! ([`RESERVED`]). The keymap is opinionated defaults: a row that departs from it (another meaning
//! for a universal key, an unreserved letter, Ctrl) declares an override with a reason
//! ([`Row::overriding`]); the Shift form of a universal letter the ADR leaves unbound may be that
//! verb's bigger version with no override ([`Row::bigger_of`]). [`lookup`] reads a key through the table, live keys only;
//! [`crate::contract`] checks a table against the ADR and lists its overrides.

use std::fmt;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// A key as tables hold it: Shift folded into the character, Ctrl letters lower-cased.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub code: KeyCode,
    pub mods: KeyModifiers,
}

impl Key {
    pub const fn plain(code: KeyCode) -> Key {
        Key { code, mods: KeyModifiers::NONE }
    }
    /// A bare character: `c`, `C`, `?`, `1`.
    pub const fn ch(c: char) -> Key {
        Key::plain(KeyCode::Char(c))
    }
    /// Ctrl and a small letter.
    pub const fn ctrl(c: char) -> Key {
        Key { code: KeyCode::Char(c), mods: KeyModifiers::CONTROL }
    }
    /// Shift with a key that isn't a character (`shift+↓`), or with space.
    pub const fn shift(code: KeyCode) -> Key {
        Key { code, mods: KeyModifiers::SHIFT }
    }
    /// Alt (Option) and a small letter.
    pub const fn alt(c: char) -> Key {
        Key { code: KeyCode::Char(c), mods: KeyModifiers::ALT }
    }

    /// Alt (Option) with a key that isn't a character (`Alt-↑`).
    pub const fn alt_key(code: KeyCode) -> Key {
        Key { code, mods: KeyModifiers::ALT }
    }

    fn has(&self, m: KeyModifiers) -> bool {
        self.mods.contains(m)
    }

    /// A character with no Ctrl or Alt: what the ADR's letters are.
    pub fn bare_char(&self) -> Option<char> {
        match self.code {
            KeyCode::Char(c) if !self.has(KeyModifiers::CONTROL) && !self.has(KeyModifiers::ALT) => Some(c),
            _ => None,
        }
    }
}

/// How help and the key bar name a key: `q`, `Ctrl-Q`, `Shift-↓`, `Space`, `Enter`.
impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut prefix = String::new();
        for (m, name) in [
            (KeyModifiers::SUPER, "Cmd-"),
            (KeyModifiers::CONTROL, "Ctrl-"),
            (KeyModifiers::ALT, "Alt-"),
            (KeyModifiers::SHIFT, "Shift-"),
        ] {
            if self.has(m) {
                prefix.push_str(name);
            }
        }
        let chord = self.has(KeyModifiers::CONTROL) || self.has(KeyModifiers::ALT);
        let name = match self.code {
            KeyCode::Up => "↑".into(),
            KeyCode::Down => "↓".into(),
            KeyCode::Left => "←".into(),
            KeyCode::Right => "→".into(),
            KeyCode::Enter => "Enter".into(),
            KeyCode::Backspace => "Backspace".into(),
            KeyCode::Delete => "Delete".into(),
            KeyCode::PageUp => "PgUp".into(),
            KeyCode::PageDown => "PgDn".into(),
            KeyCode::Home => "Home".into(),
            KeyCode::End => "End".into(),
            KeyCode::Esc => "Esc".into(),
            KeyCode::Tab => "Tab".into(),
            KeyCode::BackTab => "Shift-Tab".into(),
            KeyCode::F(n) => format!("F{n}"),
            KeyCode::Char(' ') => "Space".into(),
            KeyCode::Char(c) if chord => c.to_ascii_uppercase().to_string(),
            KeyCode::Char(c) => c.to_string(),
            other => format!("{other:?}"),
        };
        write!(f, "{prefix}{name}")
    }
}

/// Turns a terminal's key event into a table's [`Key`]. Terminals send Shift with capitals and
/// symbols, and the character already says it, so Shift is dropped from a character (space keeps it:
/// `shift+space` is its own key) and from Shift-Tab. Under Ctrl a capital becomes its small letter
/// with Shift kept (Ctrl-Shift-Z stays apart from Ctrl-Z). Cmd (Super) is kept, for fields;
/// [`lookup`] drops it.
pub fn normalise(k: KeyEvent) -> Key {
    let mut mods =
        k.modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT | KeyModifiers::SUPER);
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let code = match k.code {
        KeyCode::Char(c) if ctrl => {
            if c.is_ascii_uppercase() {
                mods.insert(KeyModifiers::SHIFT);
            }
            KeyCode::Char(c.to_ascii_lowercase())
        }
        KeyCode::Char(' ') => KeyCode::Char(' '),
        KeyCode::Char(c) => {
            mods.remove(KeyModifiers::SHIFT);
            KeyCode::Char(c)
        }
        KeyCode::BackTab => {
            mods.remove(KeyModifiers::SHIFT);
            KeyCode::BackTab
        }
        c => c,
    };
    Key { code, mods }
}

/// A key as a table reads it: [`normalise`]d, then Cmd dropped (Finder's ⌘-letter is the bare letter).
pub fn table_key(k: KeyEvent) -> Key {
    let mut key = normalise(k);
    key.mods.remove(KeyModifiers::SUPER);
    key
}

/// The universal verb `key` means in `table`: a row that gives a verb extra keys first, else the
/// contract's own keys.
pub fn verb_of<A: Copy>(table: &[Row<A>], key: Key) -> Option<Universal> {
    table
        .iter()
        .find(|r| r.verb.is_some() && r.keys().any(|x| x == key))
        .and_then(|r| r.verb)
        .or_else(|| Universal::of(key))
}

/// The letters the ADR reserves for an app's own verbs (§App layer), digits aside.
pub const RESERVED: &[char] = &['s', 'S', 'u', 'U', 'w', 'e', 'E', 'm', 'M', 'p', 'T', 'H', 'L'];

/// Whether a bare character is one an app may give its own verb: a reserved letter or a digit.
pub fn reserved(c: char) -> bool {
    RESERVED.contains(&c) || c.is_ascii_digit()
}

/// The universal layer of the keymap ADR: each verb means the same in every app, on the same keys,
/// or nothing where an app leaves it unbound. `d` is left unbound while browsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Universal {
    /// Up to the parent folder; in a document, back.
    Parent,
    /// Into the folder or document.
    Into,
    Up,
    Down,
    Top,
    Bottom,
    HalfDown,
    HalfUp,
    /// The context menu.
    Menu,
    /// Cancel the mode, then clear the selection or clipboard, one layer per press.
    Cancel,
    /// Select or unselect one item and move down; sets the range anchor.
    Select,
    /// Select from the anchor to the cursor.
    SelectRange,
    SelectDown,
    SelectUp,
    SelectAll,
    InvertSelection,
    /// Copy to the app's clipboard of items.
    Copy,
    Cut,
    /// Paste into the folder you're in.
    Paste,
    /// Paste into the highlighted folder.
    PasteInto,
    /// Copy the item's link.
    CopyLink,
    Rename,
    New,
    /// Delete, after a confirm.
    Delete,
    /// Open outside the app.
    Open,
    /// Open in the app's other outside home.
    OpenElsewhere,
    Info,
    /// Filter this listing.
    Filter,
    /// Find an item everywhere by name.
    Find,
    /// Search inside every item's text.
    Search,
    Sort,
    Hidden,
    Refresh,
    /// Undo (reserved).
    Undo,
    /// The key bar on and off.
    KeyBar,
    Settings,
    Help,
    Quit,
}

/// A `&'static [Key]` built in a const fn (a slice of const fn calls isn't promoted on its own).
macro_rules! keys {
    ($($k:expr),*) => {{
        const K: &[Key] = &[$($k),*];
        K
    }};
}

use KeyCode::{Down as KDown, Enter as KEnter, Esc as KEsc, Left as KLeft, Right as KRight, Up as KUp};

impl Universal {
    pub const ALL: &'static [Universal] = &[
        Universal::Parent,
        Universal::Into,
        Universal::Up,
        Universal::Down,
        Universal::Top,
        Universal::Bottom,
        Universal::HalfDown,
        Universal::HalfUp,
        Universal::Menu,
        Universal::Cancel,
        Universal::Select,
        Universal::SelectRange,
        Universal::SelectDown,
        Universal::SelectUp,
        Universal::SelectAll,
        Universal::InvertSelection,
        Universal::Copy,
        Universal::Cut,
        Universal::Paste,
        Universal::PasteInto,
        Universal::CopyLink,
        Universal::Rename,
        Universal::New,
        Universal::Delete,
        Universal::Open,
        Universal::OpenElsewhere,
        Universal::Info,
        Universal::Filter,
        Universal::Find,
        Universal::Search,
        Universal::Sort,
        Universal::Hidden,
        Universal::Refresh,
        Universal::Undo,
        Universal::KeyBar,
        Universal::Settings,
        Universal::Help,
        Universal::Quit,
    ];

    /// The verb's keys, as the ADR's universal table lists them.
    pub const fn keys(self) -> &'static [Key] {
        use Universal::*;
        match self {
            Parent => keys!(Key::ch('h'), Key::plain(KLeft)),
            Into => keys!(Key::ch('l'), Key::plain(KRight)),
            Up => keys!(Key::ch('k'), Key::plain(KUp)),
            Down => keys!(Key::ch('j'), Key::plain(KDown)),
            // Option with an arrow jumps to an end, as in Finder's lists (⌘↑ is Finder's parent).
            Top => keys!(Key::ch('g'), Key::alt_key(KUp)),
            Bottom => keys!(Key::ch('G'), Key::alt_key(KDown)),
            HalfDown => keys!(Key::ctrl('d')),
            HalfUp => keys!(Key::ctrl('u')),
            Menu => keys!(Key::plain(KEnter)),
            Cancel => keys!(Key::plain(KEsc)),
            Select => keys!(Key::ch(' ')),
            SelectRange => keys!(Key::shift(KeyCode::Char(' '))),
            SelectDown => keys!(Key::ch('J'), Key::shift(KDown)),
            SelectUp => keys!(Key::ch('K'), Key::shift(KUp)),
            SelectAll => keys!(Key::ch('a')),
            InvertSelection => keys!(Key::ch('A')),
            Copy => keys!(Key::ch('c')),
            Cut => keys!(Key::ch('x')),
            Paste => keys!(Key::ch('v')),
            PasteInto => keys!(Key::ch('V')),
            CopyLink => keys!(Key::ch('C')),
            Rename => keys!(Key::ch('r')),
            New => keys!(Key::ch('n')),
            Delete => keys!(Key::ch('D')),
            Open => keys!(Key::ch('o')),
            OpenElsewhere => keys!(Key::ch('O')),
            Info => keys!(Key::ch('i')),
            Filter => keys!(Key::ch('/')),
            // `ctrl+k` stays as an alias (ADR principle 9).
            Find => keys!(Key::ch('f'), Key::ctrl('k')),
            Search => keys!(Key::ch('F')),
            Sort => keys!(Key::ch('t')),
            Hidden => keys!(Key::ch('.')),
            Refresh => keys!(Key::ch('R')),
            Undo => keys!(Key::ch('z')),
            KeyBar => keys!(Key::ch('b')),
            Settings => keys!(Key::ch(',')),
            Help => keys!(Key::ch('?')),
            Quit => keys!(Key::ch('q'), Key::ctrl('q')),
        }
    }

    /// The verb that owns `key` in the universal layer, if one does.
    pub fn of(key: Key) -> Option<Universal> {
        Universal::ALL.iter().copied().find(|v| v.keys().contains(&key))
    }
}

/// Ctrl keys the ADR allows on a verb beyond its own keys: `ctrl+c` quits where an app wants it
/// (principle 9: `atlas` quits on it; Textual keeps it for copy).
pub const CTRL_ALIASES: &[(Universal, Key)] = &[(Universal::Quit, Key::ctrl('c'))];

/// One row of an app's action table: its action, its keys, its label (help, the Enter menu) and its
/// help group.
#[derive(Debug, Clone, Copy)]
pub struct Row<A: 'static> {
    pub action: A,
    /// The universal verb this row is, if it is one.
    pub verb: Option<Universal>,
    /// Keys beyond the verb's own: an alias (`Backspace` for the parent), or an app verb's keys.
    /// Empty for an action reached only from the Enter menu.
    pub extra: &'static [Key],
    pub label: &'static str,
    pub group: &'static str,
    /// A declared override's reason: the row's own keys ([`Row::extra`]) may depart from the keymap.
    pub overrides: Option<&'static str>,
    /// The universal verb whose bigger version this row is, on its letter's Shift form ([`Row::bigger_of`]).
    pub bigger_of: Option<Universal>,
    /// A shorter label for the Enter menu (`"Open"` where help says what it opens with); empty
    /// means the label.
    pub short: &'static str,
}

impl<A: Copy> Row<A> {
    /// A universal verb: its keys come from [`Universal::keys`].
    pub const fn universal(action: A, verb: Universal, label: &'static str, group: &'static str) -> Row<A> {
        Row { action, verb: Some(verb), extra: &[], label, group, overrides: None, bigger_of: None, short: "" }
    }

    /// An app's own verb, on keys the ADR reserves for apps (or none: an Enter-menu action).
    pub const fn app(action: A, keys: &'static [Key], label: &'static str, group: &'static str) -> Row<A> {
        Row { action, verb: None, extra: keys, label, group, overrides: None, bigger_of: None, short: "" }
    }

    /// Adds keys of the app's own to a universal row (`Home` beside `g`).
    pub const fn also(self, keys: &'static [Key]) -> Row<A> {
        Row { extra: keys, ..self }
    }

    /// How the Enter menu names the row, when shorter than help's label.
    pub const fn menu(self, short: &'static str) -> Row<A> {
        Row { short, ..self }
    }

    /// The row's name in the Enter menu: its short label, else its label.
    pub fn menu_label(&self) -> &'static str {
        if self.short.is_empty() { self.label } else { self.short }
    }

    /// Declares the row's own keys an override of the keymap, with a one-line reason: they may give a
    /// universal key another meaning, sit on an unreserved letter or use Ctrl. The contract test lists
    /// it and fails an empty reason. transcribe's `N`, record again beside `n` for a new one:
    /// `Row::app(Again, &[Key::ch('N')], "Record again", "Record").overriding("…")`.
    pub const fn overriding(self, reason: &'static str) -> Row<A> {
        Row { overrides: Some(reason), ..self }
    }

    /// Names the universal verb this row is the bigger version of (ADR principle 3, Shift is the
    /// bigger version of the same verb): its keys may be the Shift form of that verb's letter where
    /// the ADR leaves the Shift form unbound, with no override. transcribe's `N`, the bigger `n`:
    /// `Row::app(Again, &[Key::ch('N')], "Record again", "Record").bigger_of(Universal::New)`.
    pub const fn bigger_of(self, verb: Universal) -> Row<A> {
        Row { bigger_of: Some(verb), ..self }
    }

    /// Every key of the row: the verb's, then its own.
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.verb.map_or(&[][..], Universal::keys).iter().chain(self.extra).copied()
    }
}

/// The row for `action`.
pub fn row_of<A: Copy + PartialEq>(table: &[Row<A>], action: A) -> Option<&Row<A>> {
    table.iter().find(|r| r.action == action)
}

/// The action `k` is bound to in `table`, if `live` says it applies where you are. Cmd is dropped
/// first (Finder's ⌘-letter is the bare letter); a Ctrl-Shift key no row binds is read as its Ctrl key.
pub fn lookup<A: Copy>(table: &[Row<A>], k: KeyEvent, live: impl Fn(A) -> bool) -> Option<A> {
    let key = table_key(k);
    let find = |key: Key| table.iter().find(|r| r.keys().any(|k| k == key));
    let row = find(key).or_else(|| {
        let ctrl_shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
        key.mods.contains(ctrl_shift).then(|| find(Key { mods: key.mods - KeyModifiers::SHIFT, ..key })).flatten()
    })?;
    live(row.action).then_some(row.action)
}

/// What a key does to an overlay (help, a menu, a dialog, a list), by the one rule they all share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Quit the app, from wherever you are.
    Quit,
    /// Close this overlay: `esc` peels one layer per press.
    Close,
}

/// The quit/escape rule every overlay calls before its own keys: `esc` closes it, and any key on the
/// table's quit row (`q`, `ctrl+q`, the app's own) quits. While `typing` into a field a bare letter
/// types, so only the quit row's Ctrl keys quit. `None`: the overlay's own key, or nothing.
pub fn exit<A: Copy>(table: &[Row<A>], k: KeyEvent, typing: bool) -> Option<Exit> {
    let key = table_key(k);
    if key == Key::plain(KeyCode::Esc) {
        return Some(Exit::Close);
    }
    let quit = table.iter().find(|r| r.verb == Some(Universal::Quit))?;
    let quits = quit.keys().any(|q| q == key || q == Key { mods: key.mods - KeyModifiers::SHIFT, ..key });
    (quits && (!typing || key.mods.contains(KeyModifiers::CONTROL))).then_some(Exit::Quit)
}
