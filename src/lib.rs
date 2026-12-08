//! `tui-story`: the shared ratatui toolkit under a set of terminal apps.
//!
//! A toolkit, not a framework: an app keeps its own state, loop and drawing, and calls these parts.
//! Every part is a default the app may restyle, redraw or skip. Why, and the keymap it enforces:
//! ADRs `2026-12-07_tui-story-shared-crate` and `2026-12-04_terminal-keymap-contract`.

pub mod contract;
pub mod field;
pub mod guard;
pub mod keys;
pub mod natural;
pub mod paths;
pub mod status;
#[cfg(feature = "testing")]
pub mod testing;

pub use field::{Edit, Field};
pub use guard::Guard;
pub use natural::natural;
/// The one ratatui (and its crossterm) every app builds on, so their versions can't diverge.
pub use ratatui;
pub use ratatui::crossterm;
