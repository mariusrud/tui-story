//! The terminal guard: every app enters and leaves the terminal the same way. Built from `atlas`'s
//! setup. Entering turns on raw mode, the alternate screen, bracketed paste (a paste arrives as one
//! event, never as keys) and, where the terminal supports them, kitty's `DISAMBIGUATE_ESCAPE_CODES`
//! (so Option and Cmd keys arrive as themselves). While a field has focus the cursor is a bar
//! (DECSCUSR) that keeps the user's blink, read once at start (DECRQSS). Mouse capture is on only
//! while an app asks for it, so the terminal keeps its own text selection everywhere else.
//!
//! Everything is put back on drop, on a panic (before the panic message prints, so it lands on the
//! main screen) and around a suspended `$EDITOR` ([`Guard::suspend`]). The guard writes through a
//! [`Tty`], so tests record the escape-sequence stream instead of driving a terminal.

use std::io::{self, Stdout, Write, stdout};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::Command;
use ratatui::crossterm::cursor::{SetCursorStyle, Show};
use ratatui::crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, KeyboardEnhancementFlags,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode, supports_keyboard_enhancement,
};

/// Where the guard's escape sequences go, and who switches raw mode: the real terminal, or a
/// recording in tests (`testing::Recording`).
pub trait Tty: Send + 'static {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn raw(&mut self, on: bool) -> io::Result<()>;
}

/// The process's own terminal.
struct Stdio;

impl Tty for Stdio {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut out = stdout();
        out.write_all(bytes)?;
        out.flush()
    }
    fn raw(&mut self, on: bool) -> io::Result<()> {
        if on { enable_raw_mode() } else { disable_raw_mode() }
    }
}

/// What the terminal supports, read once on entering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The kitty keyboard protocol is there.
    pub kitty: bool,
    /// The user's cursor blinks, so the typing bar does too.
    pub blinks: bool,
}

struct State {
    tty: Box<dyn Tty>,
    /// The app has the terminal (not left, not suspended).
    on: bool,
    options: Options,
    typing: bool,
    mouse: bool,
}

fn ansi(cmd: impl Command) -> String {
    let mut s = String::new();
    let _ = cmd.write_ansi(&mut s);
    s
}

impl State {
    fn bar(&self) -> SetCursorStyle {
        if self.options.blinks { SetCursorStyle::BlinkingBar } else { SetCursorStyle::SteadyBar }
    }

    fn enter(&mut self) -> io::Result<()> {
        self.tty.raw(true)?;
        let mut s = ansi(EnterAlternateScreen) + &ansi(EnableBracketedPaste);
        if self.options.kitty {
            s += &ansi(PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES));
        }
        if self.mouse {
            s += &ansi(EnableMouseCapture);
        }
        if self.typing {
            s += &ansi(self.bar());
        }
        if let Err(e) = self.tty.write(s.as_bytes()) {
            // Half on is worse than off: the shell would be left without echo.
            let _ = self.tty.raw(false);
            return Err(e);
        }
        self.on = true;
        Ok(())
    }

    /// Puts the terminal back; does nothing when it already is.
    fn leave(&mut self) -> io::Result<()> {
        if !self.on {
            return Ok(());
        }
        self.on = false;
        let mut s = String::new();
        if self.mouse {
            s += &ansi(DisableMouseCapture);
        }
        if self.options.kitty {
            s += &ansi(PopKeyboardEnhancementFlags);
        }
        s += &(ansi(DisableBracketedPaste)
            + &ansi(SetCursorStyle::DefaultUserShape)
            + &ansi(LeaveAlternateScreen)
            + &ansi(Show));
        // Raw mode goes off even if the write fails, so the shell is usable.
        let wrote = self.tty.write(s.as_bytes());
        self.tty.raw(false)?;
        wrote
    }
}

/// Guards entered on each thread, for the panic hook.
static ENTERED: Mutex<Vec<(ThreadId, Weak<Mutex<State>>)>> = Mutex::new(Vec::new());
static HOOK: OnceLock<()> = OnceLock::new();

/// Installs, once, a panic hook that restores the terminal of every guard the panicking thread
/// entered before the message prints. A worker thread's panic leaves the app's screen alone.
fn install_hook() {
    HOOK.get_or_init(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let me = thread::current().id();
            let entered = ENTERED.lock().unwrap_or_else(|e| e.into_inner());
            for state in entered.iter().filter(|(t, _)| *t == me).filter_map(|(_, s)| s.upgrade()) {
                // A panic inside the guard's own call holds its lock: nothing safe to do then.
                if let Ok(mut s) = state.try_lock() {
                    let _ = s.leave();
                }
            }
            drop(entered);
            previous(info);
        }));
    });
}

/// The app's hold on the terminal. Dropping it restores the terminal.
pub struct Guard {
    state: Arc<Mutex<State>>,
}

/// The terminal ratatui draws on, under a [`Guard`].
pub type Tui = Terminal<CrosstermBackend<Stdout>>;

impl Guard {
    /// Takes the process's terminal: raw mode, then reads the user's blink and whether the kitty
    /// protocol is there, then turns everything on. Returns the guard and the terminal to draw on.
    pub fn enter() -> io::Result<(Guard, Tui)> {
        enable_raw_mode()?;
        let options = Options { blinks: user_blinks(), kitty: supports_keyboard_enhancement().unwrap_or(false) };
        let guard = Guard::with_tty(Stdio, options).inspect_err(|_| {
            let _ = disable_raw_mode();
        })?;
        Ok((guard, Terminal::new(CrosstermBackend::new(stdout()))?))
    }

    /// Takes the terminal behind `tty`, with what it supports.
    pub fn with_tty(tty: impl Tty, options: Options) -> io::Result<Guard> {
        install_hook();
        let mut state = State { tty: Box::new(tty), on: false, options, typing: false, mouse: false };
        state.enter()?;
        let state = Arc::new(Mutex::new(state));
        let mut entered = ENTERED.lock().unwrap_or_else(|e| e.into_inner());
        entered.retain(|(_, s)| s.strong_count() > 0);
        entered.push((thread::current().id(), Arc::downgrade(&state)));
        Ok(Guard { state })
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> io::Result<R>) -> io::Result<R> {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// A field has focus (`true`): the cursor is the bar. Call it every frame; it writes only on a
    /// change.
    pub fn typing(&self, on: bool) -> io::Result<()> {
        self.with(|s| {
            if s.typing == on {
                return Ok(());
            }
            s.typing = on;
            let shape = if on { s.bar() } else { SetCursorStyle::DefaultUserShape };
            if s.on { s.tty.write(ansi(shape).as_bytes()) } else { Ok(()) }
        })
    }

    /// Mouse capture on for a screen that wants it, off again after. Writes only on a change.
    pub fn mouse(&self, on: bool) -> io::Result<()> {
        self.with(|s| {
            if s.mouse == on {
                return Ok(());
            }
            s.mouse = on;
            let seq = if on { ansi(EnableMouseCapture) } else { ansi(DisableMouseCapture) };
            if s.on { s.tty.write(seq.as_bytes()) } else { Ok(()) }
        })
    }

    /// Hands the terminal to `f` (`$EDITOR`), restored, and takes it back after with the app's modes
    /// as they were. The app then clears and redraws everything (its terminal is stale). If `f`
    /// panics the terminal stays restored.
    pub fn suspend<R>(&self, f: impl FnOnce() -> R) -> io::Result<R> {
        self.with(State::leave)?;
        let r = f();
        self.with(State::enter)?;
        Ok(r)
    }

    /// Restores the terminal now, as dropping the guard would.
    pub fn leave(&self) -> io::Result<()> {
        self.with(State::leave)
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.leave();
    }
}

/// Whether the user's cursor blinks, from the terminal's DECRQSS reply to `CSI SP q`
/// (`ESC P 1 $ r <n> SP q ESC \`): 2, 4 and 6 are steady, anything else (0, 1, 3, 5) blinks. No
/// reply, or a refusal, counts as blinking, DECSCUSR's own default.
pub fn blinks_from_reply(reply: &[u8]) -> bool {
    let s = String::from_utf8_lossy(reply);
    let Some(at) = s.find("1$r") else { return true };
    let digits: String = s[at + 3..].chars().take_while(char::is_ascii_digit).collect();
    !matches!(digits.parse::<u8>(), Ok(2 | 4 | 6))
}

/// Asks the terminal for its cursor style (raw mode on, before anything else reads the input) and
/// waits briefly for the answer.
fn user_blinks() -> bool {
    let mut out = stdout();
    if write!(out, "\x1bP$q q\x1b\\").and_then(|_| out.flush()).is_err() {
        return true;
    }
    let mut reply = Vec::new();
    let deadline = Instant::now() + Duration::from_millis(150);
    while !reply.ends_with(b"\x1b\\") {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let mut fd = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd for the duration of the call.
        if unsafe { libc::poll(&mut fd, 1, left.as_millis().max(1) as libc::c_int) } <= 0 {
            break;
        }
        let mut chunk = [0u8; 64];
        // SAFETY: reads at most `chunk.len()` bytes into `chunk`.
        let n = unsafe { libc::read(libc::STDIN_FILENO, chunk.as_mut_ptr().cast(), chunk.len()) };
        if n <= 0 {
            break;
        }
        reply.extend_from_slice(&chunk[..n as usize]);
    }
    blinks_from_reply(&reply)
}
