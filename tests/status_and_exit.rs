//! The status line (story 24) and the shared quit/escape rule (story 18).

use tui_story::keys::{Exit, Key, Row, Universal, exit};
use tui_story::status::{Level, Status};
use tui_story::testing::{KeyCode, ch, ctrl, key, screen};

#[test]
fn a_message_lasts_until_the_next_key() {
    let mut s = Status::default();
    s.info("Copied 2 paths");
    assert_eq!(s.text(), Some("Copied 2 paths"));
    s.key();
    assert_eq!(s.text(), None);
}

#[test]
fn the_next_message_replaces_it() {
    let mut s = Status::default();
    s.error("Couldn't move: permission denied");
    s.info("Moved");
    assert_eq!(s.text(), Some("Moved"));
    assert_eq!(s.message().map(|m| m.level), Some(Level::Info));
}

#[test]
fn errors_are_red() {
    use tui_story::testing::Color;
    let mut s = Status::default();
    s.error("No such folder");
    let red = screen(40, 1, |f| f.render_widget(s.line(), f.area()));
    assert_eq!(red.fg_of("No such"), Some(Color::Red));
    s.info("Moved");
    let plain = screen(40, 1, |f| f.render_widget(s.line(), f.area()));
    assert_eq!(plain.fg_of("Moved"), Some(Color::Reset));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Quit,
    Copy,
}

const TABLE: &[Row<Act>] = &[
    Row::universal(Act::Quit, Universal::Quit, "Quit", "App").also(&[Key::ctrl('c')]),
    Row::universal(Act::Copy, Universal::Copy, "Copy", "Item"),
];

#[test]
fn quit_keys_quit_from_any_overlay_and_esc_closes_one_layer() {
    assert_eq!(exit(TABLE, ch('q'), false), Some(Exit::Quit));
    assert_eq!(exit(TABLE, ctrl('q'), false), Some(Exit::Quit));
    assert_eq!(exit(TABLE, ctrl('c'), false), Some(Exit::Quit), "the app's other quit keys too");
    assert_eq!(exit(TABLE, key(KeyCode::Esc), false), Some(Exit::Close));
    assert_eq!(exit(TABLE, ch('c'), false), None);
}

#[test]
fn while_typing_a_letter_types_and_only_ctrl_quits() {
    assert_eq!(exit(TABLE, ch('q'), true), None);
    assert_eq!(exit(TABLE, ctrl('q'), true), Some(Exit::Quit));
    assert_eq!(exit(TABLE, key(KeyCode::Esc), true), Some(Exit::Close));
}

#[test]
fn an_app_without_a_quit_row_still_closes_on_esc() {
    assert_eq!(exit::<Act>(&[], ch('q'), false), None);
    assert_eq!(exit::<Act>(&[], key(KeyCode::Esc), false), Some(Exit::Close));
}
