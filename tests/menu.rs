//! The Enter menu (story 22): a context menu whose rows show their key, and that key works inside it.
#![cfg(feature = "menu")]

use tui_story::keys::{Key, Row, Universal};
use tui_story::menu::{self, Menu, MenuKey};
use tui_story::ratatui::style::{Modifier, Style};
use tui_story::testing::{Color, KeyCode, ch, key, screen};
use tui_story::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Into,
    Parent,
    Menu,
    Copy,
    Rename,
    Delete,
    Sync,
    Upload,
    Find,
    Quit,
}

const TABLE: &[Row<Act>] = &[
    Row::universal(Act::Into, Universal::Into, "Open", "Move"),
    Row::universal(Act::Parent, Universal::Parent, "Up", "Move"),
    Row::universal(Act::Menu, Universal::Menu, "Menu", "Item"),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Item"),
    Row::universal(Act::Rename, Universal::Rename, "Rename", "Item"),
    Row::universal(Act::Delete, Universal::Delete, "Delete", "Item"),
    Row::app(Act::Sync, &[Key::ch('s')], "Sync", "Item"),
    Row::app(Act::Upload, &[], "Upload", "Item"),
    Row::universal(Act::Find, Universal::Find, "Find", "View"),
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App"),
];

fn the_menu() -> Menu<Act> {
    Menu::new(
        "report.pdf",
        vec![Some(Act::Into), Some(Act::Copy), Some(Act::Rename), Some(Act::Upload), None, Some(Act::Delete)],
    )
}

fn all(_: Act) -> bool {
    true
}

#[test]
fn a_rows_key_chooses_that_row() {
    let mut m = the_menu();
    assert_eq!(m.key(TABLE, ch('r'), all), MenuKey::Chose(Act::Rename));
    assert_eq!(m.key(TABLE, ch('D'), all), MenuKey::Chose(Act::Delete));
    assert_eq!(m.key(TABLE, ch('l'), all), MenuKey::Chose(Act::Into));
}

#[test]
fn a_key_whose_action_isnt_on_the_menu_or_isnt_live_does_nothing() {
    let mut m = the_menu();
    assert_eq!(m.key(TABLE, ch('f'), all), MenuKey::Stay, "Find isn't on this menu");
    assert_eq!(m.key(TABLE, ch('r'), |a| a != Act::Rename), MenuKey::Stay);
}

#[test]
fn enter_chooses_the_highlighted_row_skipping_separators() {
    let mut m = the_menu();
    assert_eq!(m.selected(), Some(Act::Into));
    for _ in 0..4 {
        m.key(TABLE, ch('j'), all);
    }
    assert_eq!(m.selected(), Some(Act::Delete), "the separator is passed over");
    assert_eq!(m.key(TABLE, key(KeyCode::Enter), all), MenuKey::Chose(Act::Delete));
}

#[test]
fn esc_and_parent_close_and_quit_keys_quit() {
    let mut m = the_menu();
    assert_eq!(m.key(TABLE, key(KeyCode::Esc), all), MenuKey::Close);
    assert_eq!(m.key(TABLE, ch('h'), all), MenuKey::Close);
    assert_eq!(m.key(TABLE, ch('q'), all), MenuKey::Quit);
}

#[test]
fn the_default_drawing_shows_each_rows_label_and_key() {
    let mut m = the_menu();
    m.key(TABLE, ch('j'), all);
    let s = screen(60, 14, |f| {
        menu::draw(f, f.area(), &mut m, TABLE, &Theme::default());
    });
    let text = s.text();
    assert!(text.contains("report.pdf"), "{text}");
    let copy = s.find("Copy").unwrap();
    let rename = s.find("Rename").unwrap();
    let c_key = s.find(" c ").unwrap();
    assert_eq!(c_key.y, copy.y, "Copy's key on its row:\n{text}");
    assert_eq!(s.find(" r ").unwrap().y, rename.y);
    assert!(text.contains("Upload"), "a menu-only row shows with no key");
    assert!(s.buf[(c_key.x + 1, c_key.y)].modifier.contains(Modifier::BOLD));
    assert_eq!(s.bg_of("Copy"), Some(Color::DarkGray), "the highlighted row");
    assert_eq!(s.bg_of("Rename"), Some(Color::Reset));
    let own =
        Theme { selected: Style::new().bg(Color::Green), key: Style::new().fg(Color::Yellow), ..Theme::default() };
    let s = screen(60, 14, |f| {
        menu::draw(f, f.area(), &mut m, TABLE, &own);
    });
    assert_eq!(s.bg_of("Copy"), Some(Color::Green));
    let r_key = s.find(" r ").unwrap();
    assert_eq!(s.buf[(r_key.x + 1, r_key.y)].fg, Color::Yellow);
}

#[test]
fn a_row_may_read_shorter_in_the_menu_than_in_help() {
    const LONG: &[Row<Act>] = &[
        Row::universal(Act::Into, Universal::Into, "Into the folder (follows a symlink)", "Move").menu("Go in"),
        Row::universal(Act::Copy, Universal::Copy, "Copy", "Item"),
        Row::universal(Act::Quit, Universal::Quit, "Quit", "App"),
    ];
    assert_eq!(LONG[0].menu_label(), "Go in");
    assert_eq!(LONG[1].menu_label(), "Copy", "no menu label: the label");
    let mut m = Menu::new("x", vec![Some(Act::Into), Some(Act::Copy)]);
    let text = screen(60, 8, |f| {
        menu::draw(f, f.area(), &mut m, LONG, &Theme::default());
    })
    .text();
    assert!(text.contains("Go in") && !text.contains("follows"), "{text}");
    let help = tui_story::help::text(LONG);
    assert!(help.contains("Into the folder (follows a symlink)"), "help keeps the long label:\n{help}");
    tui_story::contract::check(LONG, &help);
}

#[test]
fn enter_on_a_row_that_isnt_live_does_nothing() {
    let mut m = the_menu();
    assert_eq!(m.key(TABLE, key(KeyCode::Enter), |a| a != Act::Into), MenuKey::Stay, "Open isn't live here");
}
