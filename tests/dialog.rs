//! Prompt and confirm dialogs (stories 17, 23): the same in every app; a destructive confirm
//! defaults to Cancel, and `esc` always leaves.
#![cfg(feature = "dialog")]

use tui_story::dialog::{self, Answer, Choice, Confirm, Prompt, PromptKey, Reply};
use tui_story::keys::{Row, Universal};
use tui_story::ratatui::style::Style;
use tui_story::testing::{Color, KeyCode, ch, ctrl, key, screen, shift, typed};
use tui_story::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Quit,
}

const TABLE: &[Row<Act>] = &[Row::universal(Act::Quit, Universal::Quit, "Quit", "App")];

fn trash() -> Confirm {
    Confirm::destructive("Trash", "Move report.pdf to the Trash?", "Move to Trash")
}

#[test]
fn a_destructive_confirm_answers_cancel_on_enter_unless_moved() {
    let mut c = trash();
    assert_eq!(c.key(TABLE, key(KeyCode::Enter)), Answer::No);
    let mut c = trash();
    assert_eq!(c.key(TABLE, key(KeyCode::Right)), Answer::Stay);
    assert_eq!(c.key(TABLE, key(KeyCode::Enter)), Answer::Yes);
    let mut c = trash();
    c.key(TABLE, key(KeyCode::Tab));
    c.key(TABLE, key(KeyCode::Left));
    assert_eq!(c.key(TABLE, key(KeyCode::Enter)), Answer::No, "moved back to Cancel");
}

#[test]
fn an_ordinary_confirm_answers_yes_on_enter() {
    let mut c = Confirm::new("Download", "Download 3 files?", "Download");
    assert_eq!(c.key(TABLE, key(KeyCode::Enter)), Answer::Yes);
}

#[test]
fn esc_always_leaves_and_quit_keys_quit() {
    let mut c = trash();
    c.key(TABLE, ch('l'));
    assert_eq!(c.key(TABLE, key(KeyCode::Esc)), Answer::No, "even with the yes highlighted");
    assert_eq!(trash().key(TABLE, ch('q')), Answer::Quit);
    assert_eq!(trash().key(TABLE, ctrl('q')), Answer::Quit);
}

#[test]
fn a_choice_of_several_hands_back_its_own_keys() {
    let mut c =
        Choice::new("Name taken", vec!["a.txt is already in ~/Desktop.".into()], &["Keep both", "Replace", "Skip"]);
    assert_eq!(c.selected(), 0);
    c.key(TABLE, key(KeyCode::Right));
    c.key(TABLE, key(KeyCode::Right));
    c.key(TABLE, key(KeyCode::Right));
    assert_eq!(c.selected(), 2, "stops at the last button");
    assert_eq!(c.key(TABLE, ch('a')), Reply::Unhandled, "apply-to-all is the app's");
    assert_eq!(c.key(TABLE, shift(KeyCode::BackTab)), Reply::Stay);
    assert_eq!(c.key(TABLE, key(KeyCode::Enter)), Reply::Pick(1));
    assert_eq!(c.key(TABLE, key(KeyCode::Esc)), Reply::Cancel);
}

#[test]
fn a_prompt_edits_its_field_and_submits_on_enter() {
    let mut p = Prompt::new("Rename", "report.pdf");
    for k in typed("x") {
        assert_eq!(p.key(TABLE, k), PromptKey::Stay);
    }
    assert_eq!(p.field.as_str(), "report.pdfx");
    p.key(TABLE, key(KeyCode::Backspace));
    p.key(TABLE, ch('q'));
    assert_eq!(p.field.as_str(), "report.pdfq", "a letter types, even q");
    assert_eq!(p.key(TABLE, key(KeyCode::Enter)), PromptKey::Submit);
    assert_eq!(p.key(TABLE, key(KeyCode::Esc)), PromptKey::Cancel);
    assert_eq!(p.key(TABLE, ctrl('q')), PromptKey::Quit);
}

#[test]
fn a_paste_into_a_prompt_never_submits_it() {
    let mut p = Prompt::new("New folder", "");
    p.paste("Invoices\n");
    assert_eq!(p.field.as_str(), "Invoices");
}

#[test]
fn the_default_confirm_drawing_marks_the_destructive_button_and_the_highlighted_one() {
    let c = trash();
    let s = screen(60, 10, |f| {
        dialog::draw_confirm(f, f.area(), &c, &Theme::default());
    });
    assert!(s.text().contains("Move report.pdf to the Trash?"), "{}", s.text());
    assert_eq!(s.fg_of("Move to Trash"), Some(Color::Red));
    assert_eq!(s.bg_of("Cancel"), Some(Color::DarkGray), "Cancel is highlighted");
    assert_eq!(s.bg_of("Move to Trash"), Some(Color::Reset));
    let own =
        Theme { danger: Style::new().fg(Color::Magenta), selected: Style::new().bg(Color::Blue), ..Theme::default() };
    let s = screen(60, 10, |f| {
        dialog::draw_confirm(f, f.area(), &c, &own);
    });
    assert_eq!(s.fg_of("Move to Trash"), Some(Color::Magenta));
    assert_eq!(s.bg_of("Cancel"), Some(Color::Blue));
}

#[test]
fn the_default_prompt_drawing_puts_the_cursor_on_the_caret() {
    let mut p = Prompt::new("Rename", "report.pdf");
    p.key(TABLE, key(KeyCode::Home));
    let s = screen(70, 5, |f| {
        let at = dialog::draw_prompt(f, f.area(), &p, &Theme::default());
        f.set_cursor_position(at);
    });
    assert_eq!(s.cursor, s.find("report.pdf").unwrap());
    p.key(TABLE, shift(KeyCode::End));
    let s = screen(70, 5, |f| {
        dialog::draw_prompt(f, f.area(), &p, &Theme::default());
    });
    assert_eq!(s.bg_of("report.pdf"), Some(Color::DarkGray), "the selection in the selected style");
    let own = Theme { selected: Style::new().bg(Color::Cyan), ..Theme::default() };
    let s = screen(70, 5, |f| {
        dialog::draw_prompt(f, f.area(), &p, &own);
    });
    assert_eq!(s.bg_of("report.pdf"), Some(Color::Cyan));
}

#[test]
fn y_answers_yes_and_n_answers_no_on_any_confirm() {
    assert_eq!(trash().key(TABLE, ch('y')), Answer::Yes, "even a destructive one, as Enter on its yes");
    assert_eq!(trash().key(TABLE, ch('n')), Answer::No);
    let mut c = Confirm::new("Save", "Save changes?", "Save");
    assert_eq!(c.key(TABLE, ch('n')), Answer::No);
    assert_eq!(c.key(TABLE, ch('Y')), Answer::Stay, "only the bare letters answer");
}

#[test]
fn a_tables_extra_keys_for_a_move_verb_move_between_buttons() {
    use tui_story::keys::Key;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum A {
        Quit,
        Parent,
    }
    const T: &[Row<A>] = &[
        Row::universal(A::Quit, Universal::Quit, "Quit", "App"),
        Row::universal(A::Parent, Universal::Parent, "Back", "Move").also(&[Key::ch('B')]),
    ];
    let mut c = Confirm::new("Save", "Save changes?", "Save");
    assert_eq!(c.choice.selected(), 1);
    assert_eq!(c.key(T, ch('B')), Answer::Stay);
    assert_eq!(c.choice.selected(), 0, "the table's extra Parent key moves left, as h does");
    assert_eq!(c.key(T, ch('l')), Answer::Stay);
    assert_eq!(c.choice.selected(), 1);
}

#[test]
fn each_dialog_shows_its_own_keys_inside_it() {
    let t = Theme::default();
    let s = screen(60, 12, |f| {
        dialog::draw_confirm(f, f.area(), &trash(), &t);
    });
    assert!(s.find("y yes").is_some() && s.find("n no").is_some() && s.find("esc cancel").is_some(), "{}", s.text());
    let c = Choice::new("Replace", vec!["a.txt is there".into()], &["Skip", "Replace", "Keep both"]);
    let s = screen(60, 12, |f| {
        dialog::draw_choice(f, f.area(), &c, &t);
    });
    assert!(s.find("enter pick").is_some() && s.find("esc cancel").is_some(), "{}", s.text());
    let p = Prompt::new("Rename", "report.pdf");
    let s = screen(70, 12, |f| {
        dialog::draw_prompt(f, f.area(), &p, &t);
    });
    assert!(s.find("enter ok").is_some() && s.find("esc cancel").is_some(), "{}", s.text());
}
