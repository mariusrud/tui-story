//! The terminal guard (stories 13–14), checked against a recorded escape-sequence stream: what it
//! turns on, and that everything is restored on drop, after a panic and around `$EDITOR`.

use std::panic;

use tui_story::guard::{Guard, Options, blinks_from_reply};
use tui_story::testing::Recording;

const ALT_SCREEN: &str = "\x1b[?1049h";
const PASTE: &str = "\x1b[?2004h";
const KITTY: &str = "\x1b[>1u";
const MOUSE: &str = "\x1b[?1000h";
const BLINKING_BAR: &str = "\x1b[5 q";
const STEADY_BAR: &str = "\x1b[6 q";
/// Everything put back: mouse off, kitty flags popped, paste off, the user's cursor, the main
/// screen, the cursor shown.
const RESTORED: [&str; 6] = ["\x1b[?1000l", "\x1b[<1u", "\x1b[?2004l", "\x1b[0 q", "\x1b[?1049l", "\x1b[?25h"];

fn kitty() -> Options {
    Options { kitty: true, blinks: true }
}

/// Asserts the restore sequences all appear, in order, in `s`.
fn assert_restored(s: &str) {
    let mut at = 0;
    for seq in RESTORED {
        let found = s[at..].find(seq).unwrap_or_else(|| panic!("{seq:?} missing after byte {at} in {s:?}"));
        at += found + seq.len();
    }
}

#[test]
fn entering_turns_on_raw_mode_the_alternate_screen_paste_and_kitty_flags() {
    let rec = Recording::default();
    let _g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    assert!(rec.raw());
    assert_eq!(rec.stream(), format!("{ALT_SCREEN}{PASTE}{KITTY}"));
}

#[test]
fn kitty_flags_only_where_the_terminal_supports_them() {
    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), Options { kitty: false, blinks: true }).unwrap();
    drop(g);
    assert!(!rec.stream().contains(KITTY));
    assert!(!rec.stream().contains("\x1b[<1u"), "nothing to pop");
}

#[test]
fn mouse_capture_is_off_unless_asked_for() {
    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    assert!(!rec.stream().contains(MOUSE));
    g.mouse(true).unwrap();
    assert!(rec.stream().ends_with("\x1b[?1006h"), "{:?}", rec.stream());
    assert!(rec.stream().contains(MOUSE));
    g.mouse(false).unwrap();
    assert!(rec.stream().contains("\x1b[?1000l"));
}

#[test]
fn the_bar_cursor_shows_while_a_field_has_focus_keeping_the_users_blink() {
    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    g.typing(true).unwrap();
    assert!(rec.stream().ends_with(BLINKING_BAR));
    let before = rec.stream().len();
    g.typing(true).unwrap();
    assert_eq!(rec.stream().len(), before, "said once, not every frame");
    g.typing(false).unwrap();
    assert!(rec.stream().ends_with("\x1b[0 q"), "the user's own shape back");

    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), Options { kitty: true, blinks: false }).unwrap();
    g.typing(true).unwrap();
    assert!(rec.stream().ends_with(STEADY_BAR));
}

#[test]
fn dropping_the_guard_restores_the_terminal() {
    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    g.mouse(true).unwrap();
    g.typing(true).unwrap();
    let entered = rec.stream().len();
    drop(g);
    assert_restored(&rec.stream()[entered..]);
    assert!(!rec.raw());
}

#[test]
fn a_panic_restores_the_terminal_before_anything_unwinds() {
    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    g.mouse(true).unwrap();
    let entered = rec.stream().len();
    // The guard outlives the panic, so only the panic hook can have restored it.
    let crashed = panic::catch_unwind(|| panic!("boom"));
    assert!(crashed.is_err());
    assert_restored(&rec.stream()[entered..]);
    assert!(!rec.raw());
    let after = rec.stream().len();
    drop(g);
    assert_eq!(rec.stream().len(), after, "restored once, not twice");
}

#[test]
fn a_panic_on_a_worker_thread_leaves_the_running_screen_alone() {
    let rec = Recording::default();
    let _g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    let entered = rec.stream().len();
    let worker = std::thread::spawn(|| panic!("worker"));
    assert!(worker.join().is_err());
    assert_eq!(rec.stream().len(), entered);
    assert!(rec.raw());
}

#[test]
fn editor_gets_a_restored_terminal_and_the_app_gets_its_modes_back() {
    let rec = Recording::default();
    let g = Guard::with_tty(rec.tty(), kitty()).unwrap();
    g.typing(true).unwrap();
    g.mouse(true).unwrap();
    let entered = rec.stream().len();
    let seen = g
        .suspend(|| {
            assert!(!rec.raw(), "the editor gets a cooked terminal");
            rec.stream().len()
        })
        .unwrap();
    assert_restored(&rec.stream()[entered..seen]);
    let back = &rec.stream()[seen..];
    assert!(rec.raw());
    for seq in [ALT_SCREEN, PASTE, KITTY, MOUSE, BLINKING_BAR] {
        assert!(back.contains(seq), "{seq:?} not back in {back:?}");
    }
}

#[test]
fn the_users_blink_is_read_from_the_terminals_reply() {
    for (reply, blinks) in [
        (&b"\x1bP1$r2 q\x1b\\"[..], false),
        (b"\x1bP1$r6 q\x1b\\", false),
        (b"\x1bP1$r4 q\x1b\\", false),
        (b"\x1bP1$r1 q\x1b\\", true),
        (b"\x1bP1$r5 q\x1b\\", true),
        (b"\x1bP1$r0 q\x1b\\", true),
        // A terminal that doesn't answer, or refuses (0$r): DECSCUSR's default, blinking.
        (b"", true),
        (b"\x1bP0$r\x1b\\", true),
    ] {
        assert_eq!(blinks_from_reply(reply), blinks, "{:?}", String::from_utf8_lossy(reply));
    }
}

#[test]
fn entering_that_fails_partway_leaves_raw_mode_off() {
    use std::sync::{Arc, Mutex};
    struct Broken(Arc<Mutex<bool>>);
    impl tui_story::guard::Tty for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<()> {
            Err(std::io::Error::other("terminal gone"))
        }
        fn raw(&mut self, on: bool) -> std::io::Result<()> {
            *self.0.lock().unwrap() = on;
            Ok(())
        }
    }
    let raw = Arc::new(Mutex::new(false));
    assert!(Guard::with_tty(Broken(raw.clone()), kitty()).is_err());
    assert!(!*raw.lock().unwrap(), "raw mode was turned back off");
}
