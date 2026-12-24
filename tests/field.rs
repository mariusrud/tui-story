//! The Field through its public answers (text, cursor, selection, what a key did) and its drawn
//! screen, driven by the harness.

use tui_story::Edit;
use tui_story::testing::*;

const NAME: &str = "2026-11-27_GigLive_Reel3_v2.mp4";
const PATH: &str = "~/Developer/files-cli/src/text.rs";

/// The field's text with `|` at the cursor and `^` at the selection's other end.
fn shown(f: &FieldUnderTest) -> String {
    let f = &f.field;
    let mut marks = vec![(f.cursor(), '|')];
    if let Some(r) = f.selection() {
        let other = if r.start == f.cursor() { r.end } else { r.start };
        marks.push((other, '^'));
    }
    // Right to left, so an insert doesn't shift the next mark.
    marks.sort_by_key(|m| std::cmp::Reverse(m.0));
    let mut s = f.as_str().to_string();
    for (at, m) in marks {
        s.insert(at, m);
    }
    s
}

/// `text`, cursor at its end, after `keys`.
fn after(text: &str, keys: &[KeyEvent]) -> String {
    let mut h = Harness::new(FieldUnderTest::new(text));
    h.keys(keys.iter().copied());
    shown(&h.app)
}

fn opt_shift(code: KeyCode) -> KeyEvent {
    with(code, KeyModifiers::ALT | KeyModifiers::SHIFT)
}

/// Every stop a key makes from where `first` leaves the cursor, until the cursor stops moving.
fn stops(text: &str, first: KeyEvent, step: KeyEvent) -> Vec<String> {
    let mut h = Harness::new(FieldUnderTest::new(text));
    h.keys([first]);
    let mut out = vec![];
    loop {
        let before = h.app.field.cursor();
        h.keys([step]);
        if h.app.field.cursor() == before {
            return out;
        }
        out.push(shown(&h.app));
    }
}

#[test]
fn option_arrows_stop_where_the_claude_code_prompt_does_on_the_three_strings() {
    let (l, r, home, end) = (alt(KeyCode::Left), alt(KeyCode::Right), cmd(KeyCode::Left), cmd(KeyCode::Right));
    assert_eq!(
        stops(NAME, home, r),
        [
            "2026|-11-27_GigLive_Reel3_v2.mp4",
            "2026-11|-27_GigLive_Reel3_v2.mp4",
            "2026-11-27|_GigLive_Reel3_v2.mp4",
            "2026-11-27_GigLive|_Reel3_v2.mp4",
            "2026-11-27_GigLive_Reel3|_v2.mp4",
            "2026-11-27_GigLive_Reel3_v2|.mp4",
            "2026-11-27_GigLive_Reel3_v2.mp4|",
        ]
    );
    assert_eq!(
        stops(NAME, end, l),
        [
            "2026-11-27_GigLive_Reel3_v2.|mp4",
            "2026-11-27_GigLive_Reel3_|v2.mp4",
            "2026-11-27_GigLive_|Reel3_v2.mp4",
            "2026-11-27_|GigLive_Reel3_v2.mp4",
            "2026-11-|27_GigLive_Reel3_v2.mp4",
            "2026-|11-27_GigLive_Reel3_v2.mp4",
            "|2026-11-27_GigLive_Reel3_v2.mp4",
        ]
    );
    assert_eq!(
        stops(PATH, home, r),
        [
            "~/Developer|/files-cli/src/text.rs",
            "~/Developer/files|-cli/src/text.rs",
            "~/Developer/files-cli|/src/text.rs",
            "~/Developer/files-cli/src|/text.rs",
            "~/Developer/files-cli/src/text|.rs",
            "~/Developer/files-cli/src/text.rs|",
        ]
    );
    assert_eq!(
        stops(PATH, end, l),
        [
            "~/Developer/files-cli/src/text.|rs",
            "~/Developer/files-cli/src/|text.rs",
            "~/Developer/files-cli/|src/text.rs",
            "~/Developer/files-|cli/src/text.rs",
            "~/Developer/|files-cli/src/text.rs",
            "~/|Developer/files-cli/src/text.rs",
            "|~/Developer/files-cli/src/text.rs",
        ]
    );
    assert_eq!(stops("don't stop", home, r), ["don|'t stop", "don't| stop", "don't stop|"]);
    assert_eq!(stops("don't stop", end, l), ["don't |stop", "don'|t stop", "|don't stop"]);
}

#[test]
fn ctrl_arrows_and_alt_b_f_move_by_word_as_option_does() {
    let (l, r) = (alt(KeyCode::Left), alt(KeyCode::Right));
    for (key, same) in [
        (with(KeyCode::Left, KeyModifiers::CONTROL), l),
        (alt(KeyCode::Char('b')), l),
        (with(KeyCode::Right, KeyModifiers::CONTROL), r),
        (alt(KeyCode::Char('f')), r),
    ] {
        let home = cmd(KeyCode::Left);
        assert_eq!(after(NAME, &[key, key]), after(NAME, &[same, same]), "{key:?}");
        assert_eq!(after(NAME, &[home, key, key]), after(NAME, &[home, same, same]), "{key:?}");
    }
}

#[test]
fn cmd_arrows_home_end_and_ctrl_a_e_go_to_the_line_ends() {
    let start = format!("|{NAME}");
    let end = format!("{NAME}|");
    for k in [cmd(KeyCode::Left), key(KeyCode::Home), ctrl('a')] {
        assert_eq!(after(NAME, &[k]), start, "{k:?}");
    }
    for k in [cmd(KeyCode::Right), key(KeyCode::End), ctrl('e')] {
        assert_eq!(after(NAME, &[ctrl('a'), k]), end, "{k:?}");
    }
}

#[test]
fn deletes_go_by_character_word_and_line_on_either_side() {
    let l = alt(KeyCode::Left);
    assert_eq!(after(NAME, &[key(KeyCode::Backspace)]), "2026-11-27_GigLive_Reel3_v2.mp|");
    assert_eq!(after(NAME, &[alt(KeyCode::Backspace)]), "2026-11-27_GigLive_Reel3_v2.|");
    assert_eq!(after(NAME, &[l, alt(KeyCode::Backspace)]), "2026-11-27_GigLive_Reel3_|mp4");
    assert_eq!(after(NAME, &[ctrl('w')]), "2026-11-27_GigLive_Reel3_v2.|");
    assert_eq!(after(NAME, &[l, cmd(KeyCode::Backspace)]), "|mp4");
    assert_eq!(after(NAME, &[l, ctrl('u')]), "|mp4");
    assert_eq!(after(NAME, &[l, l, ctrl('k')]), "2026-11-27_GigLive_Reel3_|");
    assert_eq!(after(NAME, &[l, l, cmd(KeyCode::Delete)]), "2026-11-27_GigLive_Reel3_|");
    assert_eq!(after(NAME, &[l, l, alt(KeyCode::Delete)]), "2026-11-27_GigLive_Reel3_|.mp4");
    assert_eq!(after(NAME, &[l, l, alt(KeyCode::Char('d'))]), "2026-11-27_GigLive_Reel3_|.mp4");
    assert_eq!(after(NAME, &[l, key(KeyCode::Delete)]), "2026-11-27_GigLive_Reel3_v2.|p4");
    assert_eq!(after("don't stop", &[alt(KeyCode::Backspace)]), "don't |");
    assert_eq!(after("don't stop", &[l, alt(KeyCode::Backspace)]), "don'|stop");
}

#[test]
fn shift_with_any_move_selects() {
    assert_eq!(after(NAME, &[shift(KeyCode::Left), shift(KeyCode::Left)]), "2026-11-27_GigLive_Reel3_v2.m|p4^");
    assert_eq!(after(NAME, &[opt_shift(KeyCode::Left)]), "2026-11-27_GigLive_Reel3_v2.|mp4^");
    assert_eq!(after(NAME, &[with(KeyCode::Left, KeyModifiers::SUPER | KeyModifiers::SHIFT)]), format!("|{NAME}^"));
    assert_eq!(
        after("ab", &[ctrl('a'), with(KeyCode::Char('E'), KeyModifiers::CONTROL | KeyModifiers::SHIFT)]),
        "^ab|"
    );
    assert_eq!(after("ab", &[shift(KeyCode::Home)]), "|ab^");
    // A selection grows from its anchor and can cross it.
    assert_eq!(after("abc", &[shift(KeyCode::Left), shift(KeyCode::Right), shift(KeyCode::Right)]), "abc|");
    assert_eq!(after("abc", &[key(KeyCode::Home), shift(KeyCode::Right), shift(KeyCode::End)]), "^abc|");
}

#[test]
fn a_plain_arrow_collapses_a_selection_to_its_edge() {
    let sel = [opt_shift(KeyCode::Left)];
    assert_eq!(after(NAME, &[&sel[..], &[key(KeyCode::Left)]].concat()), "2026-11-27_GigLive_Reel3_v2.|mp4");
    assert_eq!(after(NAME, &[&sel[..], &[key(KeyCode::Right)]].concat()), format!("{NAME}|"));
}

#[test]
fn alt_with_a_capital_letter_selects_as_shift_would() {
    // Option-Shift-← reported as Alt-B, Option-Shift-→ as Alt-F.
    assert_eq!(after(NAME, &[alt(KeyCode::Char('B'))]), "2026-11-27_GigLive_Reel3_v2.|mp4^");
    assert_eq!(after(NAME, &[cmd(KeyCode::Left), alt(KeyCode::Char('F'))]), "^2026|-11-27_GigLive_Reel3_v2.mp4");
}

#[test]
fn no_alt_letter_types() {
    let mut h = Harness::new(FieldUnderTest::new("ab"));
    for k in [alt(KeyCode::Char('x')), alt(KeyCode::Char('X')), alt(KeyCode::Char('é')), cmd(KeyCode::Char('q'))] {
        h.keys([k]);
        assert_eq!(h.app.last, Some(Edit::Ignored), "{k:?}");
        assert_eq!(shown(&h.app), "ab|", "{k:?}");
    }
}

#[test]
fn typing_or_deleting_replaces_the_selection() {
    let sel = opt_shift(KeyCode::Left);
    assert_eq!(after(NAME, &[sel, ch('m'), ch('o'), ch('v')]), "2026-11-27_GigLive_Reel3_v2.mov|");
    assert_eq!(after(NAME, &[sel, key(KeyCode::Backspace)]), "2026-11-27_GigLive_Reel3_v2.|");
    // A word delete over a selection takes only the selection, as on a Mac.
    assert_eq!(
        after(NAME, &[key(KeyCode::Left), shift(KeyCode::Left), alt(KeyCode::Backspace)]),
        "2026-11-27_GigLive_Reel3_v2.m|4"
    );
    assert_eq!(
        after(NAME, &[key(KeyCode::Left), shift(KeyCode::Left), key(KeyCode::Delete)]),
        "2026-11-27_GigLive_Reel3_v2.m|4"
    );
    assert_eq!(after("abc", &[shift(KeyCode::Left), ch('X')]), "abX|");
}

#[test]
fn cmd_z_undoes_and_cmd_shift_z_redoes() {
    let undo = cmd(KeyCode::Char('z'));
    let redo = with(KeyCode::Char('Z'), KeyModifiers::SUPER | KeyModifiers::SHIFT);
    let redo_lower = with(KeyCode::Char('z'), KeyModifiers::SUPER | KeyModifiers::SHIFT);
    // A run of typing is one step.
    assert_eq!(after("ab", &[&typed("cd")[..], &[undo]].concat()), "ab|");
    assert_eq!(after("ab", &[&typed("cd")[..], &[undo, redo]].concat()), "abcd|");
    assert_eq!(after("ab", &[&typed("cd")[..], &[undo, redo_lower]].concat()), "abcd|");
    // Each delete is its own step, and undo walks back through them.
    let (bs, l) = (key(KeyCode::Backspace), alt(KeyCode::Left));
    // Undo puts the cursor back where it was before the change.
    assert_eq!(
        after(NAME, &[alt(KeyCode::Backspace), l, alt(KeyCode::Backspace), undo]),
        "2026-11-27_GigLive_Reel3_|v2."
    );
    assert_eq!(after(NAME, &[alt(KeyCode::Backspace), l, alt(KeyCode::Backspace), undo, undo]), format!("{NAME}|"));
    assert_eq!(after("ab", &[bs, ch('x'), undo]), "a|");
    // A new change after undo drops the redo.
    assert_eq!(after("ab", &[bs, undo, ch('x'), redo]), "abx|");
    // Nothing to undo leaves the field alone and says so.
    let mut h = Harness::new(FieldUnderTest::new("ab"));
    h.keys([undo]);
    assert_eq!((shown(&h.app), h.app.last), ("ab|".into(), Some(Edit::Moved)));
}

#[test]
fn a_paste_inserts_once_and_never_submits() {
    let mut h = Harness::new(FieldUnderTest::new("cd "));
    h.paste("~/Movies/Reel 3.mov\n");
    assert_eq!(shown(&h.app), "cd ~/Movies/Reel 3.mov|");
    assert_eq!(h.app.last, Some(Edit::Changed), "a trailing newline is dropped, not handed back as Enter");
    // Inner newlines become spaces; any trailing run of line ends goes.
    h.paste("\none\r\ntwo\r\n\n");
    assert_eq!(shown(&h.app), "cd ~/Movies/Reel 3.mov one two|");
    // One undo takes the whole paste back.
    h.keys([cmd(KeyCode::Char('z'))]);
    assert_eq!(shown(&h.app), "cd ~/Movies/Reel 3.mov|");
    // A paste replaces the selection.
    h.keys([opt_shift(KeyCode::Left)]).paste("mp4");
    assert_eq!(shown(&h.app), "cd ~/Movies/Reel 3.mp4|");
}

#[test]
fn enter_esc_up_and_down_come_back_unhandled() {
    let mut h = Harness::new(FieldUnderTest::new("ab"));
    h.keys([shift(KeyCode::Left)]);
    for k in
        [key(KeyCode::Enter), key(KeyCode::Esc), key(KeyCode::Up), key(KeyCode::Down), ctrl('c'), key(KeyCode::Tab)]
    {
        h.keys([k]);
        assert_eq!(h.app.last, Some(Edit::Ignored), "{k:?}");
        assert_eq!(shown(&h.app), "a|b^", "{k:?}");
    }
}

#[test]
fn characters_move_and_delete_whole() {
    assert_eq!(after("ünï", &[key(KeyCode::Left), key(KeyCode::Backspace)]), "ü|ï");
    // A flag is two code points but one character.
    assert_eq!(after("a🇳🇴b", &[key(KeyCode::Left), key(KeyCode::Backspace)]), "a|b");
}

#[test]
fn a_long_text_scrolls_to_keep_the_cursor_in_view_and_the_terminal_cursor_on_the_caret() {
    let mut h = Harness::new(FieldUnderTest::new(NAME));
    let s = h.screen_sized(12, 1);
    assert_eq!(s.text(), "…el3_v2.mp4 ");
    assert_eq!(s.cursor.x, 11, "one past the last character");
    h.keys([cmd(KeyCode::Left)]);
    let s = h.screen_sized(12, 1);
    assert_eq!(s.text(), "2026-11-27_G");
    assert_eq!(s.cursor.x, 0);
    h.keys([alt(KeyCode::Right), alt(KeyCode::Right)]);
    assert_eq!(h.screen_sized(12, 1).cursor.x, 7);
    let mut h = Harness::new(FieldUnderTest::new("ab"));
    let s = h.screen_sized(12, 1);
    assert_eq!((s.text().trim_end().to_string(), s.cursor.x), ("ab".into(), 2));
}

#[test]
fn the_view_marks_the_selected_columns() {
    let mut f = tui_story::Field::new("abcd");
    f.key(shift(KeyCode::Left));
    f.key(shift(KeyCode::Left));
    let v = f.view(12);
    assert_eq!((v.text.as_str(), v.cursor, v.selected), ("abcd", 2, Some(2..4)));
}

#[test]
fn cmd_c_hands_back_the_selection_to_copy_and_leaves_the_text() {
    let mut f = tui_story::Field::new("~/Library/Mobile Documents");
    assert_eq!(f.key(cmd(KeyCode::Char('c'))), Edit::Ignored, "nothing selected, nothing to copy");
    assert_eq!(f.take_copied(), None);
    f.key(with(KeyCode::Left, KeyModifiers::SUPER | KeyModifiers::SHIFT));
    assert_eq!(f.key(cmd(KeyCode::Char('c'))), Edit::Moved);
    assert_eq!(f.take_copied().as_deref(), Some("~/Library/Mobile Documents"));
    assert_eq!(f.take_copied(), None, "taken once");
    assert_eq!(f.as_str(), "~/Library/Mobile Documents");
}

#[test]
fn cmd_x_cuts_the_selection_and_hands_it_back_to_copy() {
    let mut f = tui_story::Field::new("abc def");
    f.key(with(KeyCode::Left, KeyModifiers::ALT | KeyModifiers::SHIFT));
    assert_eq!(f.key(cmd(KeyCode::Char('x'))), Edit::Changed);
    assert_eq!(f.take_copied().as_deref(), Some("def"));
    assert_eq!(f.as_str(), "abc ");
    f.key(cmd(KeyCode::Char('z')));
    assert_eq!(f.as_str(), "abc def", "a cut undoes");
}

#[test]
fn cmd_a_selects_the_whole_field() {
    let mut f = tui_story::Field::new("abcd");
    f.key(key(KeyCode::Home));
    assert_eq!(f.key(cmd(KeyCode::Char('a'))), Edit::Moved);
    assert_eq!(f.selected(), "abcd");
}

#[cfg(any(feature = "help", feature = "menu", feature = "dialog"))]
#[test]
fn the_drawn_field_shows_its_selection_in_the_selected_style() {
    use tui_story::ratatui::style::Style;
    let theme = tui_story::Theme::default();
    let mut f = tui_story::Field::new("abcd");
    f.key(shift(KeyCode::Left));
    let spans = tui_story::draw::field_spans(&f.view(12), Style::new(), &theme);
    let styled: String = spans.iter().filter(|s| s.style == theme.selected).map(|s| s.content.as_ref()).collect();
    assert_eq!(styled, "d");
}
