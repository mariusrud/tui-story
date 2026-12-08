//! The generic test harness (feature `testing`, for dev-dependencies): key helpers, a driven part or
//! app with keys in and the screen out (no terminal), `until`, sized screens with cell colours, and a
//! private scratch root per run. App fakes (a fake filesystem, a fake knowledge server) stay in the apps.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
pub use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Position;
pub use ratatui::style::Color;
use ratatui::{Frame, Terminal};

use crate::field::{Edit, Field};

pub fn with(code: KeyCode, m: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, m)
}
pub fn key(code: KeyCode) -> KeyEvent {
    with(code, KeyModifiers::NONE)
}
pub fn ch(c: char) -> KeyEvent {
    key(KeyCode::Char(c))
}
pub fn shift(code: KeyCode) -> KeyEvent {
    with(code, KeyModifiers::SHIFT)
}
pub fn ctrl(c: char) -> KeyEvent {
    with(KeyCode::Char(c), KeyModifiers::CONTROL)
}
/// Option, as terminals report it.
pub fn alt(code: KeyCode) -> KeyEvent {
    with(code, KeyModifiers::ALT)
}
/// Cmd, as the kitty keyboard protocol reports it.
pub fn cmd(code: KeyCode) -> KeyEvent {
    with(code, KeyModifiers::SUPER)
}
/// Each character of `s` as a key press, capitals with Shift as a terminal sends them.
pub fn typed(s: &str) -> Vec<KeyEvent> {
    s.chars().map(|c| if c.is_uppercase() { with(KeyCode::Char(c), KeyModifiers::SHIFT) } else { ch(c) }).collect()
}

/// A private scratch folder for one test run, two folders deep (`<private>/scratch/<name>`), so
/// neither its parent nor its grandparent is the shared temp folder, which can hold 100,000+ entries.
/// No test lists `$TMPDIR`. Removed on drop.
pub struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        // Named, not tempdir()'s `.tmp…`: a dot name is hidden in a file browser's own column.
        let dir = tempfile::Builder::new().prefix("tui-story-").tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap().join("scratch").join(name);
        std::fs::create_dir_all(&root).unwrap();
        Scratch { root, _dir: dir }
    }

    /// The scratch folder, canonical (macOS's /var is /private/var).
    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// Calls `done` until it holds, failing with "still waiting for {what}" after `timeout`.
pub fn until(what: &str, timeout: Duration, mut done: impl FnMut() -> bool) {
    let t = Instant::now();
    while !done() {
        assert!(t.elapsed() < timeout, "still waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A drawn screen: its cells and where the terminal's cursor was left (the origin if the frame
/// placed none).
pub struct Screen {
    pub buf: Buffer,
    pub cursor: Position,
}

/// Draws once on a `w`×`h` test terminal.
pub fn screen(w: u16, h: u16, draw: impl FnOnce(&mut Frame)) -> Screen {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(draw).unwrap();
    let cursor = t.get_cursor_position().unwrap();
    Screen { buf: t.backend().buffer().clone(), cursor }
}

impl Screen {
    /// The screen as text, rows joined by newlines.
    pub fn text(&self) -> String {
        let a = self.buf.area;
        (a.top()..a.bottom())
            .map(|y| (a.left()..a.right()).map(|x| self.buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Where `needle` first starts on screen, as a cell.
    pub fn find(&self, needle: &str) -> Option<Position> {
        let a = self.buf.area;
        for y in a.top()..a.bottom() {
            let row: Vec<&str> = (a.left()..a.right()).map(|x| self.buf[(x, y)].symbol()).collect();
            if let Some(byte) = row.concat().find(needle) {
                // Cells hold one symbol each; count symbols up to the byte offset.
                let (mut x, mut acc) = (0, 0);
                while acc < byte {
                    acc += row[x].len();
                    x += 1;
                }
                return Some(Position::new(a.left() + x as u16, y));
            }
        }
        None
    }

    /// The foreground colour of the cell where `needle` first starts.
    pub fn fg_of(&self, needle: &str) -> Option<Color> {
        self.find(needle).map(|p| self.buf[p].fg)
    }

    /// The keys on the key bar: each bold run on the last row that holds anything, as the default
    /// [`crate::keybar::draw`] writes keys bold.
    pub fn bar_keys(&self) -> Vec<String> {
        let a = self.buf.area;
        let blank = |y: u16| (a.left()..a.right()).all(|x| self.buf[(x, y)].symbol().trim().is_empty());
        let Some(y) = (a.top()..a.bottom()).rev().find(|&y| !blank(y)) else { return Vec::new() };
        let mut keys: Vec<String> = Vec::new();
        let mut run = String::new();
        for x in a.left()..a.right() {
            let c = &self.buf[(x, y)];
            if c.modifier.contains(ratatui::style::Modifier::BOLD) && !c.symbol().trim().is_empty() {
                run.push_str(c.symbol());
            } else if !run.is_empty() {
                keys.push(std::mem::take(&mut run));
            }
        }
        keys.extend((!run.is_empty()).then_some(run));
        keys
    }

    /// The background colour of the cell where `needle` first starts.
    pub fn bg_of(&self, needle: &str) -> Option<Color> {
        self.find(needle).map(|p| self.buf[p].bg)
    }
}

/// A part or app the harness drives: keys and pastes in, a frame out. An app implements it over its
/// own `handle_key`, background polling and drawing.
pub trait Driven {
    fn key(&mut self, k: KeyEvent);
    fn paste(&mut self, _text: &str) {}
    /// Takes whatever background work has finished, without waiting.
    fn poll(&mut self) {}
    /// Waits for background work a person would wait to see land (a listing, a job).
    fn wait(&mut self) {
        self.poll()
    }
    fn draw(&mut self, f: &mut Frame);
}

/// Keys in, the screen out, with no terminal.
pub struct Harness<A> {
    pub app: A,
}

impl<A: Driven> Harness<A> {
    pub fn new(app: A) -> Harness<A> {
        Harness { app }
    }

    /// Sends keys, letting background work land after each, as a person would wait to see it.
    pub fn keys(&mut self, ks: impl IntoIterator<Item = KeyEvent>) -> &mut Self {
        for k in ks {
            self.app.key(k);
            self.app.wait();
        }
        self
    }

    /// Sends keys without waiting: what happens while work is still running.
    pub fn keys_now(&mut self, ks: impl IntoIterator<Item = KeyEvent>) -> &mut Self {
        for k in ks {
            self.app.key(k);
            self.app.poll();
        }
        self
    }

    /// One bracketed paste.
    pub fn paste(&mut self, text: &str) -> &mut Self {
        self.app.paste(text);
        self.app.wait();
        self
    }

    /// Polls until `done` holds, failing after 10 s with "still waiting for {what}".
    pub fn until(&mut self, what: &str, done: impl Fn(&A) -> bool) -> &mut Self {
        let t = Instant::now();
        while !done(&self.app) {
            assert!(t.elapsed() < Duration::from_secs(10), "still waiting for {what}");
            self.app.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        self
    }

    /// The screen at 120×24.
    pub fn screen(&mut self) -> Screen {
        self.screen_sized(120, 24)
    }

    pub fn screen_sized(&mut self, w: u16, h: u16) -> Screen {
        screen(w, h, |f| self.app.draw(f))
    }
}

/// A bare field, driven: its view on the first row, the terminal cursor on its caret. Records what
/// the last key did.
pub struct FieldUnderTest {
    pub field: Field,
    pub last: Option<Edit>,
}

impl FieldUnderTest {
    pub fn new(text: &str) -> FieldUnderTest {
        FieldUnderTest { field: Field::new(text), last: None }
    }
}

impl Driven for FieldUnderTest {
    fn key(&mut self, k: KeyEvent) {
        self.last = Some(self.field.key(k));
    }
    fn paste(&mut self, text: &str) {
        self.last = Some(self.field.paste(text));
    }
    fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        let v = self.field.view(area.width as usize);
        f.render_widget(ratatui::text::Span::raw(v.text), area);
        f.set_cursor_position((area.x + v.cursor as u16, area.y));
    }
}

/// A terminal that records what the guard writes and whether raw mode is on. Clones share it.
#[derive(Clone, Default)]
pub struct Recording {
    inner: std::sync::Arc<std::sync::Mutex<(String, bool)>>,
}

impl Recording {
    /// A [`crate::guard::Tty`] writing into this recording.
    pub fn tty(&self) -> impl crate::guard::Tty + use<> {
        self.clone()
    }

    /// Every escape sequence written so far.
    pub fn stream(&self) -> String {
        self.inner.lock().unwrap().0.clone()
    }

    /// Whether raw mode is on.
    pub fn raw(&self) -> bool {
        self.inner.lock().unwrap().1
    }
}

impl crate::guard::Tty for Recording {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.inner.lock().unwrap().0.push_str(&String::from_utf8_lossy(bytes));
        Ok(())
    }
    fn raw(&mut self, on: bool) -> std::io::Result<()> {
        self.inner.lock().unwrap().1 = on;
        Ok(())
    }
}
