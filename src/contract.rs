//! The contract test: the keymap ADR's rules checked against an app's action table, as one call an
//! app's test suite makes ([`check`]). It enforces only the ADR (`2026-12-04_terminal-keymap-contract`):
//! an app may leave any universal key unbound, and keys that aren't characters (`Tab`, `Home`,
//! `Backspace`) are the app's to use.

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
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Violation::Rebound { key, verb, row } => write!(f, "{key} is {verb:?} in every app, not “{row}”"),
            Violation::BoundTwice { key, rows: [a, b] } => write!(f, "{key} is bound twice: “{a}” and “{b}”"),
            Violation::Unreserved { key, row } => {
                write!(
                    f,
                    "“{row}” is on {key}, which the ADR doesn't reserve for apps (s S u U w e E m M p T H L, digits)"
                )
            }
            Violation::Ctrl { key, row } => write!(f, "“{row}” uses {key}: Ctrl is only the ADR's escapes"),
            Violation::NotInHelp { row } => write!(f, "help doesn't list “{row}”"),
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

/// Every way `table` breaks the keymap ADR. `help` is the app's help text: every row's label must
/// end one of its lines.
pub fn violations<A: Copy>(table: &[Row<A>], help: &str) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut seen: HashMap<Key, &str> = HashMap::new();
    for row in table {
        let name = row.label.to_string();
        for key in row.keys() {
            if let Some(first) = seen.insert(key, row.label) {
                out.push(Violation::BoundTwice { key, rows: [first.into(), name.clone()] });
            }
            if let Some(verb) = Universal::of(key).filter(|v| Some(*v) != row.verb) {
                out.push(Violation::Rebound { key, verb, row: name.clone() });
            } else if key.mods.contains(KeyModifiers::CONTROL) {
                if !ctrl_allowed(row, key) {
                    out.push(Violation::Ctrl { key, row: name.clone() });
                }
            } else if let Some(c) = key.bare_char() {
                let own = row.verb.is_some_and(|v| v.keys().contains(&key));
                if !own && !reserved(c) {
                    out.push(Violation::Unreserved { key, row: name.clone() });
                }
            }
        }
        if !help.lines().any(|l| l.trim_end().ends_with(row.label)) {
            out.push(Violation::NotInHelp { row: name });
        }
    }
    out
}

/// The contract test: fails, naming each violation, when `table` breaks the keymap ADR or `help`
/// misses an action. An app calls it from its own test suite with its table and its help text.
#[track_caller]
pub fn check<A: Copy>(table: &[Row<A>], help: &str) {
    let found = violations(table, help);
    if !found.is_empty() {
        let list: Vec<String> = found.iter().map(|v| format!("  - {v}")).collect();
        panic!("the table breaks the keymap contract (ADR 2026-12-04):\n{}", list.join("\n"));
    }
}
