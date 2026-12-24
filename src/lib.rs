//! `tui-story`: the shared ratatui toolkit under a set of terminal apps.
//!
//! A toolkit, not a framework: an app keeps its own state, loop and drawing, and calls these parts.
//! Every part is a default the app may restyle, redraw or skip. Why, and the keymap it enforces:
//! ADRs `2026-12-07_tui-story-shared-crate` and `2026-12-04_terminal-keymap-contract`.

//!
//! The core is always built: the terminal guard, [`Field`], keys and the contract, the status line,
//! natural sort, the path codec and the [`theme::Theme`] every default drawing takes. The optional
//! modules sit behind Cargo features of the same name (all on by default): `keybar`, `help`, `menu`,
//! `dialog`, `list` and `displays` (the module [`display`]). Each keeps its state and keys apart from its default drawing, so an app may
//! draw the state its own way (`docs/adr/2026-12-07_defaults-not-a-lock.md`).

pub mod contract;
#[cfg(feature = "dialog")]
pub mod dialog;
#[cfg(feature = "displays")]
pub mod display;
#[cfg(any(feature = "help", feature = "menu", feature = "dialog"))]
pub mod draw;
pub mod field;
pub mod guard;
#[cfg(feature = "help")]
pub mod help;
#[cfg(feature = "keybar")]
pub mod keybar;
pub mod keys;
#[cfg(feature = "list")]
pub mod list;
#[cfg(feature = "menu")]
pub mod menu;
pub mod natural;
pub mod paths;
pub mod status;
#[cfg(feature = "testing")]
pub mod testing;
pub mod theme;

pub use field::{Edit, Field};
pub use guard::Guard;
pub use natural::natural;
/// The one ratatui (and its crossterm) every app builds on, so their versions can't diverge.
pub use ratatui;
pub use ratatui::crossterm;
pub use theme::Theme;
