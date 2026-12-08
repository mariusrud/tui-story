//! The word rule on the strings a real Claude Code prompt was driven over in Rex on 2026-12-07: Option-→
//! from the start, then Option-← from the end, stop exactly here. A word is a run of letters and digits;
//! every other character (`_`, `-`, `.`, `/`, `'`) parts words. Each list is a known-good literal; a
//! moved stop fails.

use tui_story::field::{word_left, word_right};

/// The stops Option-→ makes from the start, as the text left of the cursor at each.
fn forward(s: &str) -> Vec<&str> {
    let mut at = 0;
    let mut stops = vec![];
    while at < s.len() {
        at = word_right(s, at);
        stops.push(&s[..at]);
    }
    stops
}

/// The stops Option-← makes from the end, as the text right of the cursor at each.
fn back(s: &str) -> Vec<&str> {
    let mut at = s.len();
    let mut stops = vec![];
    while at > 0 {
        at = word_left(s, at);
        stops.push(&s[at..]);
    }
    stops
}

#[test]
fn an_underscore_parts_words() {
    let s = "aa_bb_cc";
    assert_eq!(forward(s), ["aa", "aa_bb", s]);
    assert_eq!(back(s), ["cc", "bb_cc", s]);
}

#[test]
fn a_dated_file_name_stops_at_every_separator() {
    let s = "2026-11-27_GigLive_Reel3_v2.mp4";
    assert_eq!(
        forward(s),
        [
            "2026",
            "2026-11",
            "2026-11-27",
            "2026-11-27_GigLive",
            "2026-11-27_GigLive_Reel3",
            "2026-11-27_GigLive_Reel3_v2",
            s
        ]
    );
    assert_eq!(
        back(s),
        [
            "mp4",
            "v2.mp4",
            "Reel3_v2.mp4",
            "GigLive_Reel3_v2.mp4",
            "27_GigLive_Reel3_v2.mp4",
            "11-27_GigLive_Reel3_v2.mp4",
            s
        ]
    );
}

#[test]
fn a_path_stops_at_each_folder_and_at_the_extension() {
    let s = "~/Developer/files-cli/src/text.rs";
    assert_eq!(
        forward(s),
        [
            "~/Developer",
            "~/Developer/files",
            "~/Developer/files-cli",
            "~/Developer/files-cli/src",
            "~/Developer/files-cli/src/text",
            s
        ]
    );
    assert_eq!(
        back(s),
        [
            "rs",
            "text.rs",
            "src/text.rs",
            "cli/src/text.rs",
            "files-cli/src/text.rs",
            "Developer/files-cli/src/text.rs",
            s
        ]
    );
}

#[test]
fn an_apostrophe_parts_words() {
    let s = "don't stop";
    assert_eq!(forward(s), ["don", "don't", s]);
    assert_eq!(back(s), ["stop", "t stop", s]);
}

#[test]
fn from_inside_a_word_a_move_goes_to_that_words_edge() {
    let s = "don't stop";
    assert_eq!(word_right(s, 1), 3);
    assert_eq!(word_left(s, 8), 6);
    assert_eq!(word_right(s, 5), 10, "over the space to the next word's end");
    assert_eq!(word_left(s, 6), 4);
}

#[test]
fn letters_beyond_ascii_and_combining_accents_stay_inside_a_word() {
    let s = "blåbær_cafe\u{301}";
    assert_eq!(forward(s), ["blåbær", s]);
    assert_eq!(back(s), ["cafe\u{301}", s]);
}
