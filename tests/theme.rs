//! The `Theme` every default drawing takes (stories 26, 27): the ANSI rule by default, any other
//! look as a value. The status line (story 24) is the core part drawn under it.

use tui_story::ratatui::style::{Modifier, Style};
use tui_story::status::Status;
use tui_story::testing::{Color, screen};
use tui_story::theme::Theme;

#[test]
fn the_default_is_the_ansi_rule() {
    let t = Theme::default();
    // The background is never painted, except the selected row in bright black.
    for s in [t.text, t.dim, t.key, t.title, t.border, t.error, t.danger] {
        assert_eq!(s.bg, None, "{s:?}");
    }
    assert_eq!(t.selected.bg, Some(Color::DarkGray));
    assert!(t.key.add_modifier.contains(Modifier::BOLD));
    assert_eq!(t.error.fg, Some(Color::Red));
    // Only the 16 named colours.
    for s in [t.text, t.dim, t.key, t.title, t.border, t.error, t.danger, t.selected] {
        for c in [s.fg, s.bg].into_iter().flatten() {
            assert!(!matches!(c, Color::Rgb(..) | Color::Indexed(_)), "{c:?}");
        }
    }
}

#[test]
fn the_status_line_paints_errors_in_the_themes_error_style() {
    let mut s = Status::default();
    s.error("No such folder");
    let red = screen(40, 1, |f| f.render_widget(s.line(&Theme::default()), f.area()));
    assert_eq!(red.fg_of("No such"), Some(Color::Red));
    let own = Theme { error: Style::new().fg(Color::Magenta), ..Theme::default() };
    let magenta = screen(40, 1, |f| f.render_widget(s.line(&own), f.area()));
    assert_eq!(magenta.fg_of("No such"), Some(Color::Magenta));
    s.info("Moved");
    let plain = screen(40, 1, |f| f.render_widget(s.line(&own), f.area()));
    assert_eq!(plain.fg_of("Moved"), Some(Color::Reset));
}

/// `atlas`'s truecolor palette (its `src/truecolor.rs`), as that app would map it.
fn truecolor(c: Color) -> Color {
    match c {
        Color::Red => Color::Rgb(0xe0, 0x6c, 0x75),
        Color::DarkGray => Color::Rgb(0x7f, 0x84, 0x8e),
        other => other,
    }
}

#[test]
fn a_whole_palette_maps_onto_the_theme_as_one_value() {
    let t = Theme::default().map(truecolor);
    assert_eq!(t.error.fg, Some(Color::Rgb(0xe0, 0x6c, 0x75)));
    assert_eq!(t.selected.bg, Some(Color::Rgb(0x7f, 0x84, 0x8e)));
    // Unpainted stays unpainted, and modifiers stay.
    assert_eq!(t.text.bg, None);
    assert!(t.key.add_modifier.contains(Modifier::BOLD));
    let mut s = Status::default();
    s.error("gone");
    let drawn = screen(10, 1, |f| f.render_widget(s.line(&t), f.area()));
    assert_eq!(drawn.fg_of("gone"), Some(Color::Rgb(0xe0, 0x6c, 0x75)));
}
