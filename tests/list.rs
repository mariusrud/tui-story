//! The list overlay (story 25): one cursor, scroll and close behind the Enter menu, help, settings
//! and jobs lists.
#![cfg(feature = "list")]

use tui_story::keys::{Key, Row, Universal};
use tui_story::list::{self, List, Step};
use tui_story::ratatui::style::Style;
use tui_story::testing::{Color, KeyCode, alt, ch, cmd, ctrl, key, screen, shift};
use tui_story::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Up,
    Down,
    Top,
    Copy,
    Help,
    Quit,
    Sync,
}

const TABLE: &[Row<Act>] = &[
    Row::universal(Act::Up, Universal::Up, "Move up", "Move"),
    Row::universal(Act::Down, Universal::Down, "Move down", "Move"),
    Row::universal(Act::Top, Universal::Top, "To the top", "Move").also(&[Key::plain(KeyCode::Home)]),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Item"),
    Row::universal(Act::Help, Universal::Help, "Help", "App"),
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App"),
    Row::app(Act::Sync, &[Key::ch('s')], "Sync", "App"),
];

fn all(_: Act) -> bool {
    true
}

#[test]
fn moves_by_the_contracts_keys_and_stops_at_the_ends() {
    let mut l = List::new(4);
    assert_eq!(l.selected(), Some(0));
    assert_eq!(l.key(TABLE, ch('k'), all), Step::Moved);
    assert_eq!(l.selected(), Some(0), "stops at the top");
    l.key(TABLE, ch('j'), all);
    l.key(TABLE, key(KeyCode::Down), all);
    assert_eq!(l.selected(), Some(2));
    l.key(TABLE, ch('G'), all);
    assert_eq!(l.selected(), Some(3));
    l.key(TABLE, ch('j'), all);
    assert_eq!(l.selected(), Some(3), "stops at the bottom");
    l.key(TABLE, key(KeyCode::Home), all);
    assert_eq!(l.selected(), Some(0), "a row's own extra key moves too");
}

#[test]
fn option_with_an_arrow_jumps_to_the_ends() {
    let mut l = List::new(5);
    l.key(TABLE, alt(KeyCode::Down), all);
    assert_eq!(l.selected(), Some(4), "Option-↓ is the bottom");
    l.key(TABLE, alt(KeyCode::Up), all);
    assert_eq!(l.selected(), Some(0), "Option-↑ is the top");
    l.key(TABLE, cmd(KeyCode::Down), all);
    assert_eq!(l.selected(), Some(1), "Cmd-↓ is left to Finder's meaning: a plain move for now");
}

#[test]
fn half_a_page_is_half_the_height_last_shown() {
    let mut l = List::new(30);
    l.window(10);
    l.key(TABLE, ctrl('d'), all);
    assert_eq!(l.selected(), Some(5));
    l.key(TABLE, ctrl('u'), all);
    assert_eq!(l.selected(), Some(0));
}

#[test]
fn enter_picks_esc_closes_and_quit_keys_quit() {
    let mut l = List::new(3);
    l.key(TABLE, ch('j'), all);
    assert_eq!(l.key(TABLE, key(KeyCode::Enter), all), Step::Pick(1));
    assert_eq!(l.key(TABLE, key(KeyCode::Esc), all), Step::Close);
    assert_eq!(l.key(TABLE, ch('q'), all), Step::Quit);
    assert_eq!(l.key(TABLE, ctrl('q'), all), Step::Quit);
}

#[test]
fn an_overlay_may_close_on_its_own_key_too() {
    let mut help = List::new(3).closing(&[Universal::Help]);
    assert_eq!(help.key(TABLE, ch('?'), all), Step::Close);
    let mut menu = List::new(3);
    assert_eq!(menu.key(TABLE, ch('?'), all), Step::Other(Act::Help));
}

#[test]
fn any_other_key_comes_back_as_its_action_if_live() {
    let mut l = List::new(3);
    assert_eq!(l.key(TABLE, ch('c'), all), Step::Other(Act::Copy));
    assert_eq!(l.key(TABLE, ch('s'), |a| a != Act::Sync), Step::Nothing);
    assert_eq!(l.key(TABLE, shift(KeyCode::Tab), all), Step::Nothing);
}

#[test]
fn the_window_scrolls_to_keep_the_cursor_in_view() {
    let mut l = List::new(10);
    assert_eq!(l.window(3), 0..3);
    for _ in 0..5 {
        l.key(TABLE, ch('j'), all);
    }
    assert_eq!(l.window(3), 3..6);
    l.key(TABLE, ch('g'), all);
    assert_eq!(l.window(3), 0..3);
    assert_eq!(List::new(2).window(5), 0..2);
}

#[test]
fn gaps_are_never_the_cursor() {
    let mut l = List::new(5).with_gaps(&[0, 2, 4]);
    assert_eq!(l.selected(), Some(1));
    l.key(TABLE, ch('j'), all);
    assert_eq!(l.selected(), Some(3));
    l.key(TABLE, ch('j'), all);
    assert_eq!(l.selected(), Some(3));
    l.key(TABLE, ch('g'), all);
    assert_eq!(l.selected(), Some(1));
}

#[test]
fn an_empty_list_has_no_cursor_and_picks_nothing() {
    let mut l = List::new(0);
    assert_eq!(l.selected(), None);
    assert_eq!(l.key(TABLE, ch('j'), all), Step::Moved);
    assert_eq!(l.key(TABLE, key(KeyCode::Enter), all), Step::Nothing);
}

#[test]
fn the_default_drawing_marks_the_cursor_row_in_the_themes_selected_style() {
    let rows = ["alpha", "beta", "gamma"];
    let mut l = List::new(3);
    l.key(TABLE, ch('j'), all);
    let plain = screen(20, 3, |f| list::draw(f, f.area(), &mut l, &rows, &Theme::default()));
    assert_eq!(plain.bg_of("beta"), Some(Color::DarkGray));
    assert_eq!(plain.bg_of("alpha"), Some(Color::Reset), "the background is never painted");
    let own = Theme { selected: Style::new().bg(Color::Blue), ..Theme::default() };
    let blue = screen(20, 3, |f| list::draw(f, f.area(), &mut l, &rows, &own));
    assert_eq!(blue.bg_of("beta"), Some(Color::Blue));
}

#[test]
fn the_default_drawing_scrolls_with_the_cursor() {
    let rows: Vec<String> = (0..10).map(|i| format!("row {i}")).collect();
    let mut l = List::new(10);
    l.key(TABLE, ch('G'), all);
    let s = screen(10, 3, |f| list::draw(f, f.area(), &mut l, &rows, &Theme::default()));
    assert!(s.find("row 9").is_some(), "{}", s.text());
    assert!(s.find("row 0").is_none());
}
