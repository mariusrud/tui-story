//! The pasteboard path codec (story 10): every form a path arrives in reads back as the path, and
//! writing is one plain path per line with `~` for home.

use std::fs;
use std::path::{Path, PathBuf};

use tui_story::paths;
use tui_story::testing::Scratch;

/// A scratch folder with `a.txt`, `b c.txt`, `it's.txt`, and a file whose name holds a backslash:
/// `x\ y` (it looks shell-escaped) beside a real `x y`.
fn folder(name: &str) -> Scratch {
    let s = Scratch::new(name);
    for f in ["a.txt", "b c.txt", "it's.txt", "x\\ y", "x y"] {
        fs::write(s.root().join(f), "").unwrap();
    }
    s
}

fn read(text: &str, home: &Path) -> Vec<PathBuf> {
    paths::read(text, home)
}

#[test]
fn plain_lines_are_one_path_each_spaces_and_all() {
    let s = folder("plain");
    let r = s.root();
    let text = format!("{}/a.txt\n{}/b c.txt\n", r.display(), r.display());
    assert_eq!(read(&text, Path::new("/nonexistent-home")), [r.join("a.txt"), r.join("b c.txt")]);
}

#[test]
fn blank_lines_and_crlf_are_ignored() {
    let s = folder("crlf");
    let r = s.root();
    let text = format!("\r\n{}/a.txt\r\n\r\n{}/b c.txt\r\n", r.display(), r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("a.txt"), r.join("b c.txt")]);
}

#[test]
fn shell_escaped_lines_are_unescaped() {
    let s = folder("escaped");
    let r = s.root();
    let text = format!("{}/b\\ c.txt\n{}/it\\'s.txt", r.display(), r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("b c.txt"), r.join("it's.txt")]);
}

#[test]
fn dragged_paths_on_one_line_are_split_like_a_shell() {
    let s = folder("dragged");
    let r = s.root();
    let text = format!("{}/b\\ c.txt {}/a.txt ", r.display(), r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("b c.txt"), r.join("a.txt")]);
    let text = format!("{}/a.txt {}/it's.txt", r.display(), r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("a.txt"), r.join("it's.txt")], "each word exists");
}

#[test]
fn quoted_lines_are_unquoted() {
    let s = folder("quoted");
    let r = s.root();
    let text = format!("'{}/b c.txt'\n\"{}/it's.txt\" '{}/a.txt'", r.display(), r.display(), r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("b c.txt"), r.join("it's.txt"), r.join("a.txt")]);
}

#[test]
fn file_urls_are_decoded() {
    let s = folder("urls");
    let r = s.root();
    let text = format!("file://{}/b%20c.txt\nfile://localhost{}/a.txt", r.display(), r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("b c.txt"), r.join("a.txt")]);
}

#[test]
fn a_name_that_exists_as_typed_is_taken_as_is() {
    let s = folder("as-typed");
    let r = s.root();
    let text = format!("{}/x\\ y", r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("x\\ y")], "not the `x y` beside it");
}

#[test]
fn a_plain_line_that_does_not_exist_yet_stays_one_path() {
    let s = folder("new");
    let r = s.root();
    let text = format!("{}/new folder/clip 1.mov", r.display());
    assert_eq!(read(&text, Path::new("/")), [r.join("new folder/clip 1.mov")]);
}

#[test]
fn tilde_is_home() {
    let s = folder("tilde");
    let home = s.root();
    assert_eq!(read("~/b c.txt\n~\n'~/a.txt'", home), [home.join("b c.txt"), home.to_path_buf(), home.join("a.txt")]);
    assert_eq!(read("~other/x", home), [PathBuf::from("~other/x")], "another user's ~ is left alone");
}

#[test]
fn writing_is_one_plain_path_per_line_with_tilde_for_home() {
    let home = Path::new("/Users/me");
    let written =
        paths::write(&[home.join("Movies/b c.mov"), PathBuf::from("/Volumes/RAID/it's.mov"), home.to_path_buf()], home);
    assert_eq!(written, "~/Movies/b c.mov\n/Volumes/RAID/it's.mov\n~");
    assert_eq!(paths::write(&[PathBuf::from("/Users/me2/x")], home), "/Users/me2/x", "only home itself is ~");
}

#[test]
fn what_is_written_reads_back() {
    let s = folder("round");
    let home = s.root();
    let items = [home.join("b c.txt"), home.join("x\\ y"), home.join("it's.txt")];
    assert_eq!(read(&paths::write(&items, home), home), items);
}
