//! The contract test (stories 15–16): one call an app makes with its table and its help. Each way a
//! table can break the keymap ADR is caught on its own; a table that leaves universal keys unbound,
//! or adds the aliases the ADR allows, passes.

use tui_story::contract::{self, Violation};
use tui_story::crossterm::event::KeyCode;
use tui_story::keys::{Key, Row, Universal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Up,
    Down,
    Parent,
    Top,
    Copy,
    Find,
    Quit,
    Edit,
    History,
    Favorite,
    NextLink,
    Upload,
    Other,
}

/// Help as an app would draw it: one line per action, its keys then its label.
fn help_of(table: &[Row<Act>]) -> String {
    table
        .iter()
        .map(|r| format!("  {:<20} {}\n", r.keys().map(|k| k.to_string()).collect::<Vec<_>>().join(" "), r.label))
        .collect()
}

fn violations(table: &[Row<Act>]) -> Vec<Violation> {
    contract::violations(table, &help_of(table))
}

/// A table using everything the ADR allows: universal verbs with aliases of their own, app verbs on
/// reserved letters and digits, special keys, `ctrl+c` to quit, the editor's ctrl alias beside its
/// letter, a menu-only action, and most universal keys left unbound.
const GOOD: &[Row<Act>] = &[
    Row::universal(Act::Up, Universal::Up, "Move up", "Move"),
    Row::universal(Act::Down, Universal::Down, "Move down", "Move"),
    Row::universal(Act::Parent, Universal::Parent, "Up to the parent folder", "Move")
        .also(&[Key::plain(KeyCode::Backspace)]),
    Row::universal(Act::Top, Universal::Top, "Top", "Move").also(&[Key::plain(KeyCode::Home)]),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Copy and move"),
    Row::universal(Act::Find, Universal::Find, "Find by name", "View"),
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App").also(&[Key::ctrl('c')]),
    Row::app(Act::Edit, &[Key::ch('e'), Key::ctrl('e')], "Edit (source view)", "Edit"),
    Row::app(Act::History, &[Key::ch('H')], "Back to the previous folder", "Move"),
    Row::app(Act::Favorite, &[Key::ch('1'), Key::ch('2')], "Favorite 1–2", "Move"),
    Row::app(Act::NextLink, &[Key::plain(KeyCode::Tab)], "Next link", "Page"),
    Row::app(Act::Upload, &[], "Upload", "Item"),
];

#[test]
fn a_table_that_leaves_universal_keys_unbound_passes() {
    assert_eq!(violations(GOOD), []);
    contract::check(GOOD, &help_of(GOOD));
}

#[test]
fn an_empty_table_passes() {
    contract::check::<Act>(&[], "");
}

#[test]
fn a_universal_key_given_another_meaning_fails() {
    const T1: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('c')], "Clear", "Item")];
    assert_eq!(violations(T1), [Violation::Rebound { key: Key::ch('c'), verb: Universal::Copy, row: "Clear".into() }]);
    // An alias on a universal row counts too: `x` belongs to Cut, not Copy.
    const T2: &[Row<Act>] = &[Row::universal(Act::Copy, Universal::Copy, "Copy", "Item").also(&[Key::ch('x')])];
    assert_eq!(violations(T2), [Violation::Rebound { key: Key::ch('x'), verb: Universal::Cut, row: "Copy".into() }]);
}

#[test]
fn a_key_bound_twice_fails() {
    const T3: &[Row<Act>] = &[
        Row::app(Act::Edit, &[Key::ch('e')], "Edit", "Item"),
        Row::app(Act::Other, &[Key::ch('e')], "Export", "Item"),
    ];
    assert_eq!(violations(T3), [Violation::BoundTwice { key: Key::ch('e'), rows: ["Edit".into(), "Export".into()] }]);
}

#[test]
fn an_app_verb_on_an_unreserved_letter_fails() {
    const T4: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('d')], "Trash", "Item")];
    assert_eq!(violations(T4), [Violation::Unreserved { key: Key::ch('d'), row: "Trash".into() }]);
    // A symbol no verb owns isn't the app's either.
    const T5: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('-')], "Zoom out", "View")];
    assert_eq!(violations(T5), [Violation::Unreserved { key: Key::ch('-'), row: "Zoom out".into() }]);
}

#[test]
fn ctrl_outside_the_adrs_escapes_fails() {
    const T6: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ctrl('s')], "Share", "Item")];
    assert_eq!(violations(T6), [Violation::Ctrl { key: Key::ctrl('s'), row: "Share".into() }]);
    // `ctrl+c` quits, but means nothing else.
    const T7: &[Row<Act>] = &[Row::universal(Act::Copy, Universal::Copy, "Copy", "Item").also(&[Key::ctrl('c')])];
    assert_eq!(violations(T7), [Violation::Ctrl { key: Key::ctrl('c'), row: "Copy".into() }]);
}

#[test]
fn help_missing_an_action_fails() {
    let help = help_of(&GOOD[1..]);
    assert_eq!(contract::violations(GOOD, &help), [Violation::NotInHelp { row: "Move up".into() }]);
}

#[test]
#[should_panic(expected = "keymap contract")]
fn check_fails_the_test_and_names_each_violation() {
    const T8: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('d')], "Trash", "Item")];
    contract::check(T8, &help_of(T8));
}
