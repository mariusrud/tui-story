//! The contract test (stories 15–16): one call an app makes with its table and its help. Each way a
//! table can break the keymap ADR is caught on its own; a table that leaves universal keys unbound,
//! or adds the aliases the ADR allows, passes. The keymap is opinionated defaults (story 16a): a
//! departure declared as an override, with a reason, passes and is listed.

use tui_story::contract::{self, Override, Shift, Violation};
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
    New,
    RecordAgain,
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

// Opinionated defaults (story 16a): an app may rebind any key by declaring an override with a reason.

/// transcribe's `N`: record again over this recording, beside `n`, a new one.
const RECORD_AGAIN: &str = "record again over this recording, beside n for a new one";

#[test]
fn a_declared_override_of_a_universal_key_passes_and_is_listed_with_its_reason() {
    const T: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('c')], "Clear the take", "Record")
        .overriding("c clears the take: transcribe has no clipboard of items")];
    assert_eq!(violations(T), []);
    contract::check(T, &help_of(T));
    let listed = contract::overrides(T);
    assert_eq!(
        listed,
        [Override {
            departure: Violation::Rebound { key: Key::ch('c'), verb: Universal::Copy, row: "Clear the take".into() },
            reason: "c clears the take: transcribe has no clipboard of items",
        }]
    );
    let line = listed[0].to_string();
    for part in ["c ", "Clear the take", "Copy", "c clears the take: transcribe has no clipboard of items"] {
        assert!(line.contains(part), "{line:?} doesn't name {part:?}");
    }
}

#[test]
fn transcribes_record_again_on_capital_n_passes_beside_new() {
    const T: &[Row<Act>] = &[
        Row::universal(Act::New, Universal::New, "New recording", "Record"),
        Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again over this recording", "Record")
            .overriding(RECORD_AGAIN),
    ];
    assert_eq!(violations(T), []);
    let listed = contract::overrides(T);
    assert_eq!(listed.len(), 1);
    let line = listed[0].to_string();
    for part in ["N ", "Record again over this recording", RECORD_AGAIN] {
        assert!(line.contains(part), "{line:?} doesn't name {part:?}");
    }
}

#[test]
fn each_departure_without_a_declaration_still_fails() {
    const REBOUND: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('c')], "Clear the take", "Record")];
    assert_eq!(
        violations(REBOUND),
        [Violation::Rebound { key: Key::ch('c'), verb: Universal::Copy, row: "Clear the take".into() }]
    );
    const UNRESERVED: &[Row<Act>] = &[Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again", "Record")];
    assert_eq!(violations(UNRESERVED), [Violation::Unreserved { key: Key::ch('N'), row: "Record again".into() }]);
    const CTRL: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ctrl('r')], "Record", "Record")];
    assert_eq!(violations(CTRL), [Violation::Ctrl { key: Key::ctrl('r'), row: "Record".into() }]);
    for t in [REBOUND, UNRESERVED, CTRL] {
        assert_eq!(contract::overrides(t), []);
    }
}

#[test]
fn a_declared_override_covers_unreserved_letters_and_ctrl_too() {
    const T: &[Row<Act>] = &[
        Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again", "Record").overriding(RECORD_AGAIN),
        Row::app(Act::Other, &[Key::ctrl('r')], "Record", "Record").overriding("ctrl+r records, as in every recorder"),
    ];
    assert_eq!(violations(T), []);
    assert_eq!(
        contract::overrides(T),
        [
            Override {
                departure: Violation::Unreserved { key: Key::ch('N'), row: "Record again".into() },
                reason: RECORD_AGAIN,
            },
            Override {
                departure: Violation::Ctrl { key: Key::ctrl('r'), row: "Record".into() },
                reason: "ctrl+r records, as in every recorder",
            },
        ]
    );
}

#[test]
fn an_override_on_a_universal_row_covers_its_extra_keys() {
    // `x` belongs to Cut; a Copy row may still take it, declared. Its own `c` departs nothing.
    const T: &[Row<Act>] = &[Row::universal(Act::Copy, Universal::Copy, "Copy", "Item")
        .also(&[Key::ch('x')])
        .overriding("x copies here: nothing is ever cut")];
    assert_eq!(violations(T), []);
    assert_eq!(contract::overrides(T).len(), 1);
}

#[test]
fn an_override_with_an_empty_reason_fails() {
    for reason in ["", "   "] {
        const N: &[Key] = &[Key::ch('N')];
        let t = [Row::app(Act::RecordAgain, N, "Record again", "Record").overriding(reason)];
        let found = violations(&t);
        assert!(found.contains(&Violation::NoReason { row: "Record again".into() }), "{found:?}");
        assert!(
            found.contains(&Violation::Unreserved { key: Key::ch('N'), row: "Record again".into() }),
            "an override with no reason declares nothing: {found:?}"
        );
        assert_eq!(contract::overrides(&t), []);
    }
}

#[test]
fn double_binding_and_help_still_fail_under_an_override() {
    const T: &[Row<Act>] = &[
        Row::universal(Act::New, Universal::New, "New recording", "Record"),
        Row::app(Act::RecordAgain, &[Key::ch('n')], "Record again", "Record").overriding(RECORD_AGAIN),
    ];
    assert_eq!(
        violations(T),
        [Violation::BoundTwice { key: Key::ch('n'), rows: ["New recording".into(), "Record again".into()] }]
    );
    assert_eq!(
        contract::violations(&T[1..], &help_of(&T[..1])),
        [Violation::NotInHelp { row: "Record again".into() }],
        "an override doesn't excuse help"
    );
}

#[test]
#[should_panic(expected = "Record again")]
fn check_names_an_empty_reason() {
    const T: &[Row<Act>] = &[Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again", "Record").overriding("")];
    contract::check(T, &help_of(T));
}

// The shift rule (Q23, ADR principle 3): an app may bind a Shift form the ADR leaves unbound to the
// bigger version of that letter's universal verb, with no override; the row names the verb.

#[test]
fn n_as_the_bigger_n_passes_with_no_override_and_is_listed_apart() {
    const T: &[Row<Act>] = &[
        Row::universal(Act::New, Universal::New, "New recording", "Record"),
        Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again over this recording", "Record")
            .bigger_of(Universal::New),
    ];
    assert_eq!(violations(T), []);
    assert_eq!(contract::overrides(T), [], "a shift form isn't an override");
    let shifts = contract::shifts(T);
    assert_eq!(
        shifts,
        [Shift { key: Key::ch('N'), verb: Universal::New, row: "Record again over this recording".into() }]
    );
    let line = shifts[0].to_string();
    for part in ["N ", "Record again over this recording", "New"] {
        assert!(line.contains(part), "{line:?} doesn't name {part:?}");
    }
    contract::check(T, &help_of(T));
}

#[test]
fn a_shift_form_the_adr_already_binds_fails_without_an_override() {
    // `D` is Delete, a universal key.
    const UNIVERSAL: &[Row<Act>] =
        &[Row::app(Act::Other, &[Key::ch('D')], "Download all", "Item").bigger_of(Universal::Delete)];
    assert_eq!(
        violations(UNIVERSAL),
        [Violation::Rebound { key: Key::ch('D'), verb: Universal::Delete, row: "Download all".into() }]
    );
    // `H` is reserved for apps' own verbs, so it isn't free to be the bigger `h`.
    const RESERVED: &[Row<Act>] =
        &[Row::app(Act::Other, &[Key::ch('H')], "Up to the root", "Move").bigger_of(Universal::Parent)];
    assert_eq!(
        violations(RESERVED),
        [Violation::NotBigger { key: Key::ch('H'), verb: Universal::Parent, row: "Up to the root".into() }]
    );
    // Declared, either passes as an override.
    const DECLARED: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('H')], "Up to the root", "Move")
        .bigger_of(Universal::Parent)
        .overriding("H is the root here; there is no history")];
    assert_eq!(violations(DECLARED), []);
    assert_eq!(contract::overrides(DECLARED).len(), 1);
    assert_eq!(contract::shifts(DECLARED), []);
}

#[test]
fn a_shift_form_claiming_another_letters_verb_fails() {
    const T: &[Row<Act>] =
        &[Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again", "Record").bigger_of(Universal::Rename)];
    assert_eq!(
        violations(T),
        [Violation::NotBigger { key: Key::ch('N'), verb: Universal::Rename, row: "Record again".into() }]
    );
    assert_eq!(contract::shifts(T), []);
    // A small letter isn't a shift form either.
    const SMALL: &[Row<Act>] = &[Row::app(Act::Other, &[Key::ch('y')], "Yank", "Item").bigger_of(Universal::Copy)];
    assert_eq!(
        violations(SMALL),
        [Violation::NotBigger { key: Key::ch('y'), verb: Universal::Copy, row: "Yank".into() }]
    );
}

#[test]
#[should_panic(expected = "bigger")]
fn check_names_a_bad_shift_form() {
    const T: &[Row<Act>] =
        &[Row::app(Act::RecordAgain, &[Key::ch('N')], "Record again", "Record").bigger_of(Universal::Rename)];
    contract::check(T, &help_of(T));
}

// The apps' tables as they stand (files-cli and atlas-cli `src/actions.rs`, browsing keys; atlas's
// editor keys are the ADR's editor exception), written as rows: both pass with no override, so
// opinionated defaults ask nothing of them.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct A(u8);

const DIGITS: &[Key] = &[
    Key::ch('1'),
    Key::ch('2'),
    Key::ch('3'),
    Key::ch('4'),
    Key::ch('5'),
    Key::ch('6'),
    Key::ch('7'),
    Key::ch('8'),
    Key::ch('9'),
];

const FILES: &[Row<A>] = &[
    Row::universal(A(0), Universal::Up, "Move up", "Move"),
    Row::universal(A(1), Universal::Down, "Move down", "Move"),
    Row::universal(A(2), Universal::Parent, "Up to the parent folder", "Move").also(&[Key::plain(KeyCode::Backspace)]),
    Row::universal(A(3), Universal::Into, "Into the folder", "Move"),
    Row::universal(A(4), Universal::Top, "Top", "Move").also(&[Key::plain(KeyCode::Home)]),
    Row::universal(A(5), Universal::Bottom, "Bottom", "Move").also(&[Key::plain(KeyCode::End)]),
    Row::universal(A(6), Universal::HalfDown, "Half a page down", "Move").also(&[Key::plain(KeyCode::PageDown)]),
    Row::universal(A(7), Universal::HalfUp, "Half a page up", "Move").also(&[Key::plain(KeyCode::PageUp)]),
    Row::app(A(8), &[Key::ch('H')], "Back to the previous folder", "Move"),
    Row::app(A(9), &[Key::ch('L')], "Forward again", "Move"),
    Row::universal(A(10), Universal::Menu, "Menu", "Item"),
    Row::universal(A(11), Universal::Open, "Open with the default app", "Item"),
    Row::universal(A(12), Universal::OpenElsewhere, "Reveal in Finder", "Item"),
    Row::app(A(13), &[], "Open with…", "Item"),
    Row::app(A(14), &[], "Quick Look", "Item"),
    Row::universal(A(15), Universal::Select, "Select / unselect", "Select"),
    Row::universal(A(16), Universal::SelectRange, "Select from the anchor to here", "Select"),
    Row::universal(A(17), Universal::SelectDown, "Select and move down", "Select"),
    Row::universal(A(18), Universal::SelectUp, "Select and move up", "Select"),
    Row::universal(A(19), Universal::SelectAll, "Select all", "Select"),
    Row::universal(A(20), Universal::InvertSelection, "Invert the selection", "Select"),
    Row::universal(A(21), Universal::Copy, "Copy", "Copy and move"),
    Row::universal(A(22), Universal::Cut, "Cut", "Copy and move"),
    Row::universal(A(23), Universal::Paste, "Paste here", "Copy and move"),
    Row::universal(A(24), Universal::PasteInto, "Paste into the highlighted folder", "Copy and move"),
    Row::universal(A(25), Universal::CopyLink, "Copy path", "Copy and move"),
    Row::universal(A(26), Universal::Rename, "Rename", "Item"),
    Row::universal(A(27), Universal::New, "New folder", "Item"),
    Row::app(A(28), &[], "New file", "Item"),
    Row::universal(A(29), Universal::Delete, "Move to the Trash", "Item"),
    Row::app(A(30), &[Key::ch('e')], "Edit in $EDITOR", "Item"),
    Row::app(A(31), &[Key::ch('T')], "Jobs", "Copy and move"),
    Row::universal(A(32), Universal::Info, "Info", "Item"),
    Row::app(A(33), &[], "Download", "Item"),
    Row::app(A(34), &[], "Remove download", "Item"),
    Row::app(A(35), DIGITS, "Favorite 1–9", "Move"),
    Row::universal(A(36), Universal::Filter, "Filter this folder", "View"),
    Row::universal(A(37), Universal::Find, "Find by name", "View"),
    Row::universal(A(38), Universal::Search, "Search the contents of files", "View"),
    Row::universal(A(39), Universal::Sort, "Sort", "View"),
    Row::universal(A(40), Universal::Hidden, "Show / hide hidden files", "View"),
    Row::universal(A(41), Universal::Refresh, "Refresh", "View"),
    Row::universal(A(42), Universal::Cancel, "Close, then clear", "App"),
    Row::universal(A(43), Universal::KeyBar, "Key bar on / off", "App"),
    Row::universal(A(44), Universal::Settings, "Settings", "App"),
    Row::universal(A(45), Universal::Help, "Help", "App"),
    Row::universal(A(46), Universal::Quit, "Quit", "App").also(&[Key::ctrl('c')]),
];

const ATLAS: &[Row<A>] = &[
    Row::universal(A(0), Universal::Up, "Move up", "Move"),
    Row::universal(A(1), Universal::Down, "Move down", "Move"),
    Row::universal(A(2), Universal::Parent, "Back / parent folder", "Move").also(&[Key::plain(KeyCode::Backspace)]),
    Row::universal(A(3), Universal::Into, "Open (folder or page)", "Move"),
    Row::universal(A(4), Universal::Menu, "Actions menu", "Move"),
    Row::universal(A(5), Universal::Cancel, "Close / clear", "Move"),
    Row::app(A(6), &[Key::plain(KeyCode::PageUp)], "Page up", "Move"),
    Row::app(A(7), &[Key::plain(KeyCode::PageDown)], "Page down", "Move"),
    Row::universal(A(8), Universal::HalfUp, "Half a page up", "Move"),
    Row::universal(A(9), Universal::HalfDown, "Half a page down", "Move"),
    Row::universal(A(10), Universal::Top, "First row", "Move").also(&[Key::plain(KeyCode::Home)]),
    Row::universal(A(11), Universal::Bottom, "Last row", "Move").also(&[Key::plain(KeyCode::End)]),
    Row::universal(A(12), Universal::Find, "Find a page", "Search"),
    Row::universal(A(13), Universal::Search, "Find text in every page", "Search"),
    Row::app(A(14), &[Key::ch('s')], "Search by meaning", "Search"),
    Row::universal(A(15), Universal::Filter, "Filter this column", "Search"),
    Row::app(A(16), &[Key::ch('T')], "Switch folders / types", "View"),
    Row::universal(A(17), Universal::Hidden, "Show / hide hidden folders", "View"),
    Row::universal(A(18), Universal::Sort, "Sort pages", "View"),
    Row::universal(A(19), Universal::Refresh, "Reload pages", "View"),
    Row::universal(A(20), Universal::KeyBar, "Key bar on / off", "View"),
    Row::app(A(21), &[Key::plain(KeyCode::Tab)], "Next link", "Page"),
    Row::app(A(22), &[Key::plain(KeyCode::BackTab)], "Previous link", "Page"),
    // The ADR's own document meaning of space: toggle the checklist box under the cursor.
    Row::universal(A(23), Universal::Select, "Checklist item: open → in progress → done", "Page"),
    Row::app(A(24), &[Key::ch('m')], "Graph", "Page"),
    Row::app(A(25), &[], "Backlinks", "Page"),
    Row::app(A(26), &[], "History and diffs", "Page"),
    Row::universal(A(27), Universal::CopyLink, "Copy [[wikilink]]", "Page"),
    Row::app(A(28), &[], "Copy path", "Page"),
    Row::universal(A(29), Universal::Open, "Open in Obsidian", "Page"),
    Row::universal(A(30), Universal::OpenElsewhere, "Open on the web", "Page"),
    Row::app(A(31), &[Key::ch('e'), Key::ctrl('e')], "Edit (source view)", "Edit"),
    Row::app(A(32), &[Key::ch('w')], "Review and land", "Edit"),
    Row::app(A(33), &[Key::ch('E')], "Edit in $EDITOR", "Edit"),
    Row::universal(A(34), Universal::Info, "Properties", "Pages"),
    Row::universal(A(35), Universal::New, "New page", "Pages"),
    Row::universal(A(36), Universal::Cut, "Cut the page", "Pages"),
    Row::universal(A(37), Universal::Paste, "Move the cut page into this folder", "Pages"),
    Row::universal(A(38), Universal::PasteInto, "Move the cut page into the highlighted folder", "Pages"),
    Row::universal(A(39), Universal::Rename, "Rename or move", "Pages"),
    Row::universal(A(40), Universal::Delete, "Delete page", "Pages"),
    Row::app(A(41), &[Key::ch('M')], "Store (switch Local / Live)", "App"),
    Row::universal(A(42), Universal::Help, "Help", "App"),
    Row::universal(A(43), Universal::Settings, "Settings", "App"),
    Row::universal(A(44), Universal::Quit, "Quit", "App").also(&[Key::ctrl('c')]),
];

#[test]
fn files_and_atlas_tables_pass_with_no_override() {
    for (name, table) in [("files", FILES), ("atlas", ATLAS)] {
        let help: String = table.iter().map(|r| format!("  {}\n", r.label)).collect();
        assert_eq!(contract::violations(table, &help), [], "{name}");
        assert_eq!(contract::overrides(table), [], "{name}");
        assert_eq!(contract::shifts(table), [], "{name}");
    }
}
