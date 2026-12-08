//! The harness itself: its scratch root and its screen reading.

use std::path::PathBuf;

use tui_story::ratatui::style::{Color, Style};
use tui_story::ratatui::text::Span;
use tui_story::testing::{Scratch, screen, until};

fn names(dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
}

#[test]
fn each_run_gets_a_scratch_root_two_private_folders_deep_and_loses_it_after() {
    let kept: PathBuf;
    {
        let s = Scratch::new("files-test");
        let root = s.root();
        assert!(root.is_dir());
        assert!(root.ends_with("scratch/files-test"), "{}", root.display());
        // Neither the parent nor the grandparent is the shared temp folder: each holds only the one.
        let parent = root.parent().unwrap();
        assert_eq!(names(parent), ["files-test"]);
        assert_eq!(names(parent.parent().unwrap()), ["scratch"]);
        assert_ne!(parent.parent().unwrap().canonicalize().unwrap(), std::env::temp_dir().canonicalize().unwrap());
        kept = parent.parent().unwrap().to_path_buf();
        std::fs::write(root.join("a.txt"), "a").unwrap();
    }
    assert!(!kept.exists(), "removed on drop: {}", kept.display());
}

#[test]
fn two_scratch_roots_never_share_a_folder() {
    let (a, b) = (Scratch::new("t"), Scratch::new("t"));
    assert_ne!(a.root(), b.root());
}

#[test]
fn a_screen_reads_as_text_and_tells_a_cells_colour() {
    let s = screen(10, 2, |f| {
        f.render_widget(Span::styled("hi there", Style::new().fg(Color::Red)), f.area());
    });
    assert_eq!(s.text(), "hi there  \n          ");
    assert_eq!(s.fg_of("there"), Some(Color::Red));
    assert_eq!(s.fg_of("nowhere"), None);
}

#[test]
#[should_panic(expected = "still waiting for the moon")]
fn until_names_what_it_waited_for_when_it_gives_up() {
    until("the moon", std::time::Duration::from_millis(30), || false);
}
