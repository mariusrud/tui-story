//! The key bar (stories 19, 20): at most 8 keys on its own row, 7 live ones then `? keys`, and `b`
//! hides it.
#![cfg(feature = "keybar")]

use tui_story::keybar::{self, Hint, KeyBar};
use tui_story::keys::{Key, Row, Universal};
use tui_story::ratatui::style::{Modifier, Style};
use tui_story::testing::{Color, ch, screen};
use tui_story::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Into,
    Menu,
    Copy,
    Cut,
    Paste,
    Find,
    Filter,
    Rename,
    New,
    Delete,
    Sync,
    Upload,
    Bar,
    Help,
    Quit,
}

const TABLE: &[Row<Act>] = &[
    Row::universal(Act::Into, Universal::Into, "Open", "Move"),
    Row::universal(Act::Menu, Universal::Menu, "Menu", "Item"),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Item"),
    Row::universal(Act::Cut, Universal::Cut, "Cut", "Item"),
    Row::universal(Act::Paste, Universal::Paste, "Paste", "Item"),
    Row::universal(Act::Find, Universal::Find, "Find", "View"),
    Row::universal(Act::Filter, Universal::Filter, "Filter", "View"),
    Row::universal(Act::Rename, Universal::Rename, "Rename", "Item"),
    Row::universal(Act::New, Universal::New, "New", "Item"),
    Row::universal(Act::Delete, Universal::Delete, "Delete", "Item"),
    Row::app(Act::Sync, &[Key::ch('s')], "Sync", "App"),
    Row::app(Act::Upload, &[], "Upload", "Item"),
    Row::universal(Act::Bar, Universal::KeyBar, "Key bar", "App"),
    Row::universal(Act::Help, Universal::Help, "Help", "App"),
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App"),
];

const WANTED: &[(Act, &str)] = &[
    (Act::Into, "open"),
    (Act::Menu, "more"),
    (Act::Copy, "copy"),
    (Act::Cut, "cut"),
    (Act::Paste, "paste"),
    (Act::Upload, "upload"),
    (Act::Find, "find"),
    (Act::Filter, "filter"),
    (Act::Rename, "rename"),
    (Act::New, "new"),
    (Act::Delete, "delete"),
    (Act::Sync, "sync"),
    (Act::Quit, "quit"),
];

fn keys_of(h: &[Hint]) -> Vec<&str> {
    h.iter().map(|h| h.key.as_str()).collect()
}

#[test]
fn seven_live_keys_then_help() {
    let h = keybar::hints(TABLE, |_| true, WANTED);
    assert_eq!(keys_of(&h), ["l", "Enter", "c", "x", "v", "f", "/", "?"]);
    assert_eq!(h.last().unwrap().what, "keys");
    assert_eq!(h[1].what, "more");
}

#[test]
fn a_key_that_isnt_live_never_shows() {
    let live = |a: Act| !matches!(a, Act::Copy | Act::Cut | Act::Paste);
    let h = keybar::hints(TABLE, live, WANTED);
    assert_eq!(keys_of(&h), ["l", "Enter", "f", "/", "r", "n", "D", "?"]);
    let no_help = keybar::hints(TABLE, |a| a != Act::Help, WANTED);
    assert!(!keys_of(&no_help).contains(&"?"));
    assert!(no_help.len() <= 7);
}

#[test]
fn an_action_with_no_key_or_no_row_is_left_out() {
    let h = keybar::hints(&TABLE[..3], |_| true, WANTED);
    assert_eq!(keys_of(&h), ["l", "Enter", "c"], "Upload has no key; the rest have no row");
}

#[test]
fn b_hides_and_shows_the_bar() {
    let mut bar = KeyBar::default();
    assert!(bar.shown());
    assert_eq!(bar.height(), 1);
    assert!(bar.key(TABLE, ch('b'), |_| true));
    assert!(!bar.shown());
    assert_eq!(bar.height(), 0);
    assert!(!bar.key(TABLE, ch('c'), |_| true), "another key isn't the bar's");
    assert!(!bar.key(TABLE, ch('b'), |a| a != Act::Bar), "nor is b where it isn't live");
    bar.key(TABLE, ch('b'), |_| true);
    assert!(bar.shown());
}

#[test]
fn the_default_drawing_shows_keys_bold_and_what_they_do_dim() {
    let h = keybar::hints(TABLE, |_| true, WANTED);
    let s = screen(120, 1, |f| keybar::draw(f, f.area(), &h, &Theme::default()));
    assert!(s.find("Enter more").is_some(), "{}", s.text());
    let at = s.find("Enter").unwrap();
    assert!(s.buf[at].modifier.contains(Modifier::BOLD));
    assert_eq!(s.fg_of("more"), Some(Color::DarkGray));
    let own = Theme { key: Style::new().fg(Color::Yellow), dim: Style::new().fg(Color::Cyan), ..Theme::default() };
    let s = screen(120, 1, |f| keybar::draw(f, f.area(), &h, &own));
    assert_eq!(s.fg_of("Enter"), Some(Color::Yellow));
    assert_eq!(s.fg_of("more"), Some(Color::Cyan));
}

#[test]
fn the_drawing_never_shows_more_than_eight() {
    let ten: Vec<Hint> = (0..10).map(|i| Hint::raw(format!("k{i}"), "x")).collect();
    let s = screen(200, 1, |f| keybar::draw(f, f.area(), &ten, &Theme::default()));
    assert!(s.find("k7").is_some());
    assert!(s.find("k8").is_none(), "{}", s.text());
}

#[test]
fn a_dialog_names_its_own_keys() {
    let h = [Hint::raw("enter", "pick"), Hint::raw("esc", "cancel")];
    let s = screen(40, 1, |f| keybar::draw(f, f.area(), &h, &Theme::default()));
    assert!(s.find("esc cancel").is_some());
}

#[test]
fn a_narrow_bar_drops_middle_keys_and_keeps_help_last() {
    let h: Vec<Hint> =
        (0..7).map(|i| Hint::raw(format!("k{i}"), "something")).chain([Hint::raw("?", "keys")]).collect();
    let s = screen(50, 1, |f| keybar::draw(f, f.area(), &h, &Theme::default()));
    assert!(s.find("? keys").is_some(), "{}", s.text());
    assert!(s.find("k0 something").is_some(), "the most useful key stays: {}", s.text());
    assert!(s.find("k6").is_none(), "the least useful goes first: {}", s.text());
    let cut = s.text().lines().all(|l| !l.contains("somethi ") && !l.trim_end().ends_with("somethin"));
    assert!(cut, "no hint is cut in half: {}", s.text());
}

#[test]
fn the_harness_reads_the_keys_off_a_drawn_bar() {
    let hints = [Hint::raw("enter", "open"), Hint::raw("/", "filter"), Hint::raw("?", "keys")];
    let s = screen(60, 3, |f| {
        keybar::draw(f, tui_story::ratatui::layout::Rect::new(0, 2, 60, 1), &hints, &Theme::default())
    });
    assert_eq!(s.bar_keys(), ["enter", "/", "?"]);
}
