//! The contract test: the keymap ADR's rules checked against an app's action table, as one call an
//! app's test suite makes ([`check`]). It enforces only the ADR (`2026-12-04_terminal-keymap-contract`):
//! an app may leave any universal key unbound, and keys that aren't characters (`Tab`, `Home`,
//! `Backspace`) are the app's to use. The keymap is opinionated defaults: a departure the row declares
//! ([`Row::overriding`]) is listed with its reason ([`overrides`]) instead of failing.

use std::collections::HashMap;
use std::fmt;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use crate::keys::{CTRL_ALIASES, Key, Row, Universal, reserved};

/// One way a table breaks the ADR. Rows are named by their label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// A universal key given another meaning.
    Rebound { key: Key, verb: Universal, row: String },
    /// A key on two rows.
    BoundTwice { key: Key, rows: [String; 2] },
    /// An app's verb on a character the ADR doesn't reserve for apps.
    Unreserved { key: Key, row: String },
    /// Ctrl outside the ADR's escapes (principle 9).
    Ctrl { key: Key, row: String },
    /// An action help doesn't list.
    NotInHelp { row: String },
    /// An override declared with no reason: it declares nothing.
    NoReason { row: String },
    /// A row named the bigger version of `verb` on a key that isn't a free Shift form of its letter.
    NotBigger { key: Key, verb: Universal, row: String },
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Violation::Rebound { key, verb, row } => write!(f, "{key} is {verb:?} in every app, not “{row}”"),
            Violation::BoundTwice { key, rows: [a, b] } => write!(f, "{key} is bound twice: “{a}” and “{b}”"),
            Violation::Unreserved { key, row } => {
                let letters: Vec<String> = crate::keys::RESERVED.iter().map(char::to_string).collect();
                write!(f, "“{row}” is on {key}, which the ADR doesn't reserve for apps ({}, digits)", letters.join(" "))
            }
            Violation::Ctrl { key, row } => write!(f, "“{row}” uses {key}: Ctrl is only the ADR's escapes"),
            Violation::NotInHelp { row } => write!(f, "help doesn't list “{row}”"),
            Violation::NoReason { row } => write!(f, "“{row}” declares an override with no reason"),
            Violation::NotBigger { key, verb, row } => write!(
                f,
                "“{row}” is on {key} as the bigger {verb:?}, but {key} isn't a Shift form of {verb:?}'s letter the ADR leaves free"
            ),
        }
    }
}

/// A Shift form taken by the shift rule: `key` is the bigger version of `verb`, on `row`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shift {
    pub key: Key,
    pub verb: Universal,
    pub row: String,
}

impl fmt::Display for Shift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Shift { key, verb, row } = self;
        write!(f, "{key} is “{row}”, the bigger {verb:?}")
    }
}

/// A departure from the keymap that its row declares, with the row's reason. `departure` is what
/// the contract would fail without the declaration: [`Violation::Rebound`], [`Violation::Unreserved`]
/// or [`Violation::Ctrl`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Override {
    pub departure: Violation,
    pub reason: &'static str,
}

impl fmt::Display for Override {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = self.reason;
        match &self.departure {
            Violation::Rebound { key, verb, row } => write!(f, "{key} is “{row}” here, not {verb:?}: {reason}"),
            Violation::Unreserved { key, row } => {
                write!(f, "{key} is “{row}”, on a key not reserved for apps: {reason}")
            }
            Violation::Ctrl { key, row } => write!(f, "{key} is “{row}”, Ctrl beyond the escapes: {reason}"),
            other => write!(f, "{other}: {reason}"),
        }
    }
}

/// Whether a Ctrl key is one the ADR allows on `row`: the verb's own (`ctrl+d`, `ctrl+k`, `ctrl+q`),
/// an allowed alias (`ctrl+c` to quit), or an app verb's ctrl alias beside its own letter (the
/// editor's way in: `ctrl+e` beside `e`).
fn ctrl_allowed<A: Copy>(row: &Row<A>, key: Key) -> bool {
    if let Some(verb) = row.verb {
        return verb.keys().contains(&key) || CTRL_ALIASES.contains(&(verb, key));
    }
    let KeyCode::Char(c) = key.code else { return false };
    key.mods == KeyModifiers::CONTROL && row.keys().any(|k| k == Key::ch(c))
}

/// How `key` on `row` departs from the keymap's defaults, if it does.
fn departure<A: Copy>(row: &Row<A>, key: Key) -> Option<Violation> {
    let name = || row.label.to_string();
    if let Some(verb) = Universal::of(key).filter(|v| Some(*v) != row.verb) {
        return Some(Violation::Rebound { key, verb, row: name() });
    }
    if key.mods.contains(KeyModifiers::CONTROL) {
        return (!ctrl_allowed(row, key)).then(|| Violation::Ctrl { key, row: name() });
    }
    let c = key.bare_char()?;
    if row.verb.is_some_and(|v| v.keys().contains(&key)) {
        return None;
    }
    if let Some(verb) = row.bigger_of {
        return (!is_bigger(verb, key)).then(|| Violation::NotBigger { key, verb, row: name() });
    }
    (!reserved(c)).then(|| Violation::Unreserved { key, row: name() })
}

/// Whether `key` is the Shift form of one of `verb`'s letters that the ADR leaves unbound: neither a
/// universal key nor a letter reserved for apps (`N` beside `n`, not `D` beside nothing, not `H`).
fn is_bigger(verb: Universal, key: Key) -> bool {
    let Some(c) = key.bare_char() else { return false };
    c.is_ascii_uppercase()
        && verb.keys().contains(&Key::ch(c.to_ascii_lowercase()))
        && Universal::of(key).is_none()
        && !reserved(c)
}

/// A row's override reason, if it declares one that says something.
fn reason<A>(row: &Row<A>) -> Option<&'static str> {
    row.overrides.filter(|r| !r.trim().is_empty())
}

/// Every way `table` breaks the keymap ADR, declared overrides aside. `help` is the app's help text:
/// every row's label must end one of its lines.
pub fn violations<A: Copy>(table: &[Row<A>], help: &str) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut seen: HashMap<Key, &str> = HashMap::new();
    for row in table {
        let name = row.label.to_string();
        if row.overrides.is_some() && reason(row).is_none() {
            out.push(Violation::NoReason { row: name.clone() });
        }
        for key in row.keys() {
            if let Some(first) = seen.insert(key, row.label) {
                out.push(Violation::BoundTwice { key, rows: [first.into(), name.clone()] });
            }
            if reason(row).is_none() {
                out.extend(departure(row, key));
            }
        }
        if !help.lines().any(|l| l.trim_end().ends_with(row.label)) {
            out.push(Violation::NotInHelp { row: name });
        }
    }
    out
}

/// The departures `table` declares, each with its row's reason, in table order.
pub fn overrides<A: Copy>(table: &[Row<A>]) -> Vec<Override> {
    table
        .iter()
        .filter_map(|row| reason(row).map(|reason| (row, reason)))
        .flat_map(|(row, reason)| row.keys().filter_map(move |key| departure(row, key)).map(move |d| (d, reason)))
        .map(|(departure, reason)| Override { departure, reason })
        .collect()
}

/// The Shift forms `table` takes by the shift rule ([`Row::bigger_of`]), in table order.
pub fn shifts<A: Copy>(table: &[Row<A>]) -> Vec<Shift> {
    table
        .iter()
        .filter_map(|row| row.bigger_of.map(|verb| (row, verb)))
        .flat_map(|(row, verb)| {
            row.keys().filter(move |k| is_bigger(verb, *k)).map(move |key| Shift { key, verb, row: row.label.into() })
        })
        .collect()
}

/// The contract test: prints the table's Shift forms and declared overrides with their reasons, and
/// fails, naming each violation, when `table` breaks the keymap ADR undeclared or `help` misses an
/// action. An app calls it from its own test suite with its table and its help text.
#[track_caller]
pub fn check<A: Copy>(table: &[Row<A>], help: &str) {
    let bigger = shifts(table);
    if !bigger.is_empty() {
        let list: Vec<String> = bigger.iter().map(|s| format!("  - {s}")).collect();
        println!("Shift forms this app binds as the bigger verb:\n{}", list.join("\n"));
    }
    let declared = overrides(table);
    if !declared.is_empty() {
        let list: Vec<String> = declared.iter().map(|o| format!("  - {o}")).collect();
        println!("keymap overrides this app declares:\n{}", list.join("\n"));
    }
    let found = violations(table, help);
    if !found.is_empty() {
        let list: Vec<String> = found.iter().map(|v| format!("  - {v}")).collect();
        panic!("the table breaks the keymap contract (ADR 2026-12-04):\n{}", list.join("\n"));
    }
}
