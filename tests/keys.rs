//! Key reading (stories 15, 19): one `normalise`, one `lookup` over an app's table, live keys only.

use tui_story::keys::{Key, Row, Universal, lookup, normalise};
use tui_story::testing::{KeyCode, KeyModifiers, ch, cmd, ctrl, key, shift, with};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Up,
    Parent,
    Copy,
    SelectRange,
    Select,
    Help,
    Quit,
    Find,
    History,
    PrevLink,
    Upload,
}

const TABLE: &[Row<Act>] = &[
    Row::universal(Act::Up, Universal::Up, "Move up", "Move"),
    Row::universal(Act::Parent, Universal::Parent, "Up to the parent folder", "Move")
        .also(&[Key::plain(KeyCode::Backspace)]),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Copy and move"),
    Row::universal(Act::Select, Universal::Select, "Select", "Select"),
    Row::universal(Act::SelectRange, Universal::SelectRange, "Select from the anchor", "Select"),
    Row::universal(Act::Help, Universal::Help, "Help", "App"),
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App").also(&[Key::ctrl('c')]),
    Row::universal(Act::Find, Universal::Find, "Find by name", "View"),
    Row::app(Act::History, &[Key::ch('H')], "Back to the previous folder", "Move"),
    Row::app(Act::PrevLink, &[Key::plain(KeyCode::BackTab)], "Previous link", "Page"),
    Row::app(Act::Upload, &[], "Upload", "Item"),
];

fn found(k: tui_story::testing::KeyEvent) -> Option<Act> {
    lookup(TABLE, k, |_| true)
}

#[test]
fn a_universal_row_answers_to_the_contracts_keys() {
    assert_eq!(found(ch('k')), Some(Act::Up));
    assert_eq!(found(key(KeyCode::Up)), Some(Act::Up));
    assert_eq!(found(ch('h')), Some(Act::Parent));
    assert_eq!(found(key(KeyCode::Left)), Some(Act::Parent));
    assert_eq!(found(ch('c')), Some(Act::Copy));
    assert_eq!(found(ch('f')), Some(Act::Find));
    assert_eq!(found(ctrl('k')), Some(Act::Find));
    assert_eq!(found(ch('q')), Some(Act::Quit));
    assert_eq!(found(ctrl('q')), Some(Act::Quit));
}

#[test]
fn a_row_may_add_keys_of_its_own() {
    assert_eq!(found(key(KeyCode::Backspace)), Some(Act::Parent));
    assert_eq!(found(ctrl('c')), Some(Act::Quit));
}

#[test]
fn shift_is_read_from_the_character() {
    assert_eq!(found(shift(KeyCode::Char('?'))), Some(Act::Help));
    assert_eq!(found(ch('?')), Some(Act::Help));
    assert_eq!(found(shift(KeyCode::Char('H'))), Some(Act::History));
    assert_eq!(found(ch('H')), Some(Act::History));
    assert_eq!(found(ch('h')), Some(Act::Parent));
    assert_eq!(found(shift(KeyCode::BackTab)), Some(Act::PrevLink));
}

#[test]
fn shift_space_is_its_own_key() {
    assert_eq!(found(ch(' ')), Some(Act::Select));
    assert_eq!(found(shift(KeyCode::Char(' '))), Some(Act::SelectRange));
}

#[test]
fn ctrl_letters_are_read_without_case() {
    assert_eq!(found(with(KeyCode::Char('C'), KeyModifiers::CONTROL | KeyModifiers::SHIFT)), Some(Act::Quit));
    assert_eq!(found(with(KeyCode::Char('Q'), KeyModifiers::CONTROL)), Some(Act::Quit));
}

#[test]
fn cmd_is_kept_for_fields_and_dropped_for_lookups() {
    assert_eq!(normalise(cmd(KeyCode::Left)), Key { code: KeyCode::Left, mods: KeyModifiers::SUPER });
    assert_eq!(found(cmd(KeyCode::Char('c'))), Some(Act::Copy));
}

#[test]
fn normalise_keeps_shift_on_a_ctrl_capital() {
    assert_eq!(
        normalise(with(KeyCode::Char('Z'), KeyModifiers::CONTROL)),
        Key { code: KeyCode::Char('z'), mods: KeyModifiers::CONTROL | KeyModifiers::SHIFT }
    );
    assert_eq!(normalise(shift(KeyCode::Char('G'))), Key::ch('G'));
}

#[test]
fn unbound_keys_find_nothing() {
    assert_eq!(found(ch('d')), None);
    assert_eq!(found(ch('j')), None, "a universal key the app leaves unbound does nothing");
}

#[test]
fn an_overrides_key_is_the_apps_verb() {
    // transcribe: `N` records again (unreserved), and here `c` clears the take (Copy's key).
    const OVERRIDES: &[Row<Act>] = &[
        Row::app(Act::Upload, &[Key::ch('N')], "Record again", "Record").overriding("record again, beside n"),
        Row::app(Act::History, &[Key::ch('c')], "Clear the take", "Record").overriding("no clipboard of items"),
    ];
    assert_eq!(lookup(OVERRIDES, ch('N'), |_| true), Some(Act::Upload));
    assert_eq!(lookup(OVERRIDES, with(KeyCode::Char('N'), KeyModifiers::SHIFT), |_| true), Some(Act::Upload));
    assert_eq!(lookup(OVERRIDES, ch('c'), |_| true), Some(Act::History));
    assert_eq!(lookup(OVERRIDES, ch('c'), |a| a != Act::History), None, "an override's key obeys live too");
}

#[test]
fn lookup_ignores_keys_whose_action_is_not_live() {
    let not_copy = |a: Act| a != Act::Copy;
    assert_eq!(lookup(TABLE, ch('c'), not_copy), None);
    assert_eq!(lookup(TABLE, ch('k'), not_copy), Some(Act::Up));
}

#[test]
fn keys_read_as_help_shows_them() {
    let labels: Vec<String> = [
        Key::ch('q'),
        Key::ctrl('q'),
        Key::ch(' '),
        Key::shift(KeyCode::Char(' ')),
        Key::plain(KeyCode::Enter),
        Key::plain(KeyCode::Left),
        Key::shift(KeyCode::Down),
        Key::alt('a'),
    ]
    .iter()
    .map(Key::to_string)
    .collect();
    assert_eq!(labels, ["q", "Ctrl-Q", "Space", "Shift-Space", "Enter", "←", "Shift-↓", "Alt-A"]);
}

#[test]
fn every_universal_verb_has_keys_and_none_shares_one() {
    let mut seen = std::collections::HashSet::new();
    for v in Universal::ALL {
        assert!(!v.keys().is_empty(), "{v:?}");
        for k in v.keys() {
            assert!(seen.insert(*k), "{k} on two verbs");
        }
    }
    assert!(!seen.contains(&Key::ch('d')), "d stays unbound while browsing");
    assert_eq!(Universal::ALL.len(), 38);
}
