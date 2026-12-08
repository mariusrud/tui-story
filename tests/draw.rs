//! The box every default overlay sits in, offered to apps for their own overlays (a settings page,
//! a jobs list) so those look like the crate's and no app keeps a copy of it.
#![cfg(any(feature = "help", feature = "menu", feature = "dialog"))]

use tui_story::draw::{frame, popup};
use tui_story::ratatui::layout::Rect;
use tui_story::testing::screen;
use tui_story::theme::Theme;

#[test]
fn a_popup_is_centred_and_never_bigger_than_its_area() {
    let area = Rect::new(0, 0, 40, 10);
    assert_eq!(popup(area, 20, 4), Rect::new(10, 3, 20, 4));
    assert_eq!(popup(area, 99, 99), area);
}

#[test]
fn a_frame_clears_its_box_draws_the_title_and_returns_the_inside() {
    let mut inside = Rect::default();
    let s = screen(30, 6, |f| {
        f.render_widget(tui_story::ratatui::widgets::Paragraph::new("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"), f.area());
        inside = frame(f, popup(f.area(), 20, 4), "Jobs", &Theme::default());
    });
    assert_eq!(inside, Rect::new(6, 2, 18, 2));
    assert!(s.text().contains(" Jobs "), "{}", s.text());
    let row: String = s.text().lines().nth(2).unwrap().chars().skip(6).take(18).collect();
    assert!(!row.contains('x'), "the box is cleared: {row:?}");
}
