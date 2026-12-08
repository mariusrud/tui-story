//! The help panel (stories 19, 21): `?` toggles a panel listing every action of the app, grouped
//! from the action table.
#![cfg(feature = "help")]

use tui_story::contract;
use tui_story::help::{self, Help};
use tui_story::keys::{Exit, Key, Row, Universal};
use tui_story::ratatui::style::Style;
use tui_story::testing::{Color, KeyCode, ch, key, screen};
use tui_story::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Up,
    Down,
    Parent,
    Copy,
    Sync,
    Upload,
    Help,
    Quit,
}

const TABLE: &[Row<Act>] = &[
    Row::universal(Act::Up, Universal::Up, "Move up", "Move"),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Item"),
    Row::universal(Act::Down, Universal::Down, "Move down", "Move"),
    Row::universal(Act::Parent, Universal::Parent, "Up to the parent folder", "Move")
        .also(&[Key::plain(KeyCode::Backspace)]),
    Row::app(Act::Sync, &[Key::ch('s')], "Sync now", "App"),
    Row::app(Act::Upload, &[], "Upload", "Item"),
    Row::universal(Act::Help, Universal::Help, "Help", "App"),
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App"),
];

#[test]
fn every_action_is_listed_under_its_group_in_the_order_groups_first_appear() {
    let text = help::text(TABLE);
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let at = |s: &str| lines.iter().position(|l| l.ends_with(s)).unwrap_or_else(|| panic!("{s} missing:\n{text}"));
    assert_eq!(lines[0], "Move");
    assert!(at("Move up") < at("Move down") && at("Move down") < at("Up to the parent folder"));
    assert!(at("Up to the parent folder") < at("Item") && at("Item") < at("Copy") && at("Copy") < at("Upload"));
    assert!(at("Upload") < at("App") && at("App") < at("Sync now"));
    let parent = lines[at("Up to the parent folder")];
    assert!(parent.contains("h, ←, Backspace"), "{parent}");
    // It is the help the contract test reads.
    contract::check(TABLE, &text);
}

#[test]
fn question_mark_or_esc_closes_it_and_quit_keys_quit() {
    let mut h = Help::new(TABLE);
    assert_eq!(h.key(TABLE, ch('j')), None);
    assert_eq!(h.key(TABLE, ch('?')), Some(Exit::Close));
    assert_eq!(h.key(TABLE, key(KeyCode::Esc)), Some(Exit::Close));
    assert_eq!(h.key(TABLE, ch('q')), Some(Exit::Quit));
}

#[test]
fn back_keys_close_it_as_they_close_the_menu() {
    for k in [ch('h'), key(KeyCode::Left), key(KeyCode::Backspace)] {
        assert_eq!(Help::new(TABLE).key(TABLE, k), Some(Exit::Close), "{k:?}");
    }
}

#[test]
fn it_scrolls_by_the_lists_keys() {
    let mut h = Help::new(TABLE);
    let first = screen(60, 6, |f| help::draw(f, f.area(), &mut h, TABLE, |_| true, &Theme::default()));
    assert!(first.find("Move up").is_some(), "{}", first.text());
    h.key(TABLE, ch('G'));
    let last = screen(60, 6, |f| help::draw(f, f.area(), &mut h, TABLE, |_| true, &Theme::default()));
    assert!(last.find("Quit").is_some(), "{}", last.text());
    assert!(last.find("Move up").is_none());
    h.key(TABLE, ch('k'));
    let back = screen(60, 6, |f| help::draw(f, f.area(), &mut h, TABLE, |_| true, &Theme::default()));
    assert_ne!(back.text(), last.text(), "one key up scrolls one line back, even from the bottom");
}

#[test]
fn the_default_drawing_dims_what_isnt_live_and_takes_the_theme() {
    let live = |a: Act| a != Act::Sync;
    let s = screen(60, 20, |f| help::draw(f, f.area(), &mut Help::new(TABLE), TABLE, live, &Theme::default()));
    assert_eq!(s.fg_of("Sync now"), Some(Color::DarkGray));
    assert_eq!(s.fg_of("Copy"), Some(Color::Reset));
    let own = Theme { dim: Style::new().fg(Color::Blue), text: Style::new().fg(Color::White), ..Theme::default() };
    let s = screen(60, 20, |f| help::draw(f, f.area(), &mut Help::new(TABLE), TABLE, live, &own));
    assert_eq!(s.fg_of("Sync now"), Some(Color::Blue));
    assert_eq!(s.fg_of("Copy"), Some(Color::White));
}

/// Keys the table doesn't hold (an editor's own, a dialog's), as sections after its groups.
fn sections() -> Vec<help::Section> {
    vec![
        help::Section::new("In the editor").row("Ctrl-S  :w", "Save").row("Ctrl-F  /", "Find in page"),
        help::Section::new("In a dialog").row("y", "yes"),
    ]
}

#[test]
fn sections_follow_the_tables_groups_in_text_and_on_screen() {
    let text = help::text_with(TABLE, &sections());
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let at = |s: &str| lines.iter().position(|l| l.ends_with(s)).unwrap_or_else(|| panic!("{s} missing:\n{text}"));
    assert!(at("Quit") < at("In the editor") && at("In the editor") < at("Save"));
    assert!(at("Find in page") < at("In a dialog") && at("In a dialog") < at("yes"));
    assert!(lines[at("Save")].contains("Ctrl-S  :w"), "{}", lines[at("Save")]);
    assert_eq!(lines[at("In the editor") - 1], "", "a blank line before each section");
    // The table's own help is unchanged, and still what the contract reads.
    assert!(help::text(TABLE).lines().all(|l| !l.ends_with("Save")));
    contract::check(TABLE, &text);

    let mut h = Help::with(TABLE, &sections());
    let s = screen(60, 30, |f| {
        help::draw_with(f, f.area(), &mut h, TABLE, &sections(), |_| true, &Theme::default());
    });
    assert!(s.find("In the editor").is_some() && s.find("Find in page").is_some(), "{}", s.text());
    h.key(TABLE, ch('G'));
    let last = screen(60, 6, |f| {
        help::draw_with(f, f.area(), &mut h, TABLE, &sections(), |_| true, &Theme::default());
    });
    assert!(last.find("yes").is_some(), "the end of the last section scrolls into view:\n{}", last.text());
}

#[test]
fn the_panel_is_as_wide_as_its_longest_line_up_to_the_screen_and_returns_its_inside() {
    let long = "Move the cut page into the highlighted folder, keeping its links and its history";
    let sections = [help::Section::new("In a dialog").row("Ctrl-Shift-Z, Ctrl-Y · Ctrl-R", long)];
    let mut h = Help::with(TABLE, &sections);
    let mut inside = None;
    let s = screen(160, 40, |f| {
        inside = Some(help::draw_with(f, f.area(), &mut h, TABLE, &sections, |_| true, &Theme::default()))
    });
    assert!(s.find(long).is_some(), "a long line is shown whole when the screen has room:\n{}", s.text());
    let inside = inside.unwrap();
    assert!(inside.width < 158, "the panel is no wider than its lines: {inside:?}");
    assert!(inside.width as usize >= long.len(), "{inside:?}");
    let mut narrow = None;
    screen(60, 20, |f| {
        narrow = Some(help::draw_with(f, f.area(), &mut h, TABLE, &sections, |_| true, &Theme::default()))
    });
    assert!(narrow.unwrap().width <= 58, "never wider than the screen");
}

#[test]
fn a_menu_only_action_says_where_to_find_it() {
    let text = help::text(TABLE);
    let upload = text.lines().find(|l| l.trim_end().ends_with("Upload")).expect("Upload listed");
    assert!(upload.contains("Enter menu"), "{upload:?}");
    let lines = help::lines(TABLE);
    assert!(lines.contains(&help::HelpLine::Action {
        action: Act::Upload,
        keys: "Enter menu".into(),
        label: "Upload"
    }));
}
