//! A Field marked as a path prompt reads pastes through the path codec (story 10).

use std::fs;

use tui_story::field::{Edit, Field};
use tui_story::testing::Scratch;

fn folder(name: &str) -> Scratch {
    let s = Scratch::new(name);
    for f in ["a.txt", "b c.txt", "it's.txt"] {
        fs::write(s.root().join(f), "").unwrap();
    }
    s
}

#[test]
fn a_pasted_path_reads_back_whatever_form_it_came_in() {
    let s = folder("prompt-forms");
    let r = s.root();
    for pasted in [
        format!("{}/b c.txt\n", r.display()),
        format!("{}/b\\ c.txt", r.display()),
        format!("'{}/b c.txt'\n", r.display()),
        format!("file://{}/b%20c.txt\n", r.display()),
    ] {
        let mut f = Field::default().for_paths(r);
        assert_eq!(f.paste(&pasted), Edit::Changed);
        assert_eq!(f.as_str(), "~/b c.txt", "{pasted:?} shows plain, ~ for home");
        assert_eq!(f.paths(), [r.join("b c.txt")], "{pasted:?}");
    }
}

#[test]
fn several_pasted_paths_stay_apart_on_one_line() {
    let s = folder("prompt-several");
    let r = s.root();
    let mut f = Field::default().for_paths(r);
    f.paste(&format!("{}/b c.txt\n{}/it's.txt\n{}/a.txt\n", r.display(), r.display(), r.display()));
    assert!(!f.as_str().contains('\n'));
    assert_eq!(f.paths(), [r.join("b c.txt"), r.join("it's.txt"), r.join("a.txt")]);
}

#[test]
fn a_paste_lands_at_the_cursor_and_typed_paths_read_too() {
    let s = folder("prompt-typed");
    let r = s.root();
    let mut f = Field::new("~/a.txt ").for_paths(r);
    f.paste(&format!("file://{}/b%20c.txt", r.display()));
    assert_eq!(f.paths(), [r.join("a.txt"), r.join("b c.txt")]);
}

#[test]
fn a_plain_field_keeps_a_pasted_url_as_text() {
    let mut f = Field::default();
    f.paste("file:///tmp/b%20c.txt\n");
    assert_eq!(f.as_str(), "file:///tmp/b%20c.txt");
}

#[test]
fn several_pasted_paths_that_dont_exist_yet_stay_apart() {
    let s = folder("prompt-new");
    let r = s.root();
    let mut f = Field::default().for_paths(r);
    f.paste(&format!("{}/new.txt\n{}/a.txt\n{}/later.txt\n", r.display(), r.display(), r.display()));
    assert_eq!(f.paths(), [r.join("new.txt"), r.join("a.txt"), r.join("later.txt")]);
}
