//! The status line: one message, there until the next key or the next message. The app calls
//! [`Status::key`] as it starts handling each key, so a message the key sets shows after it.

use ratatui::style::{Color, Style};
use ratatui::text::Line;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub level: Level,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    message: Option<Message>,
}

impl Status {
    pub fn info(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), level: Level::Info });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), level: Level::Error });
    }

    /// A key was pressed: the message has been seen.
    pub fn key(&mut self) {
        self.message = None;
    }

    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }

    pub fn text(&self) -> Option<&str> {
        self.message.as_ref().map(|m| m.text.as_str())
    }

    /// The message as a line, an error in red, in the terminal's own colours otherwise.
    pub fn line(&self) -> Line<'_> {
        match &self.message {
            None => Line::default(),
            Some(m) => {
                let style = if m.level == Level::Error { Style::new().fg(Color::Red) } else { Style::new() };
                Line::styled(m.text.as_str(), style)
            }
        }
    }
}
