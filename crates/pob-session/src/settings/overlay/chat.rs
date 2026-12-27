//! The chat keys: each sends one line of text to the chat of the game.

use std::fmt;

use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::OverlayKey;
use super::key::function_key;

/// Why a text is not a chat message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ChatTextError {
    /// The text is empty.
    #[error("Type a command or a message.")]
    Empty,
    /// The text has more than one line. Each key press may send only one message.
    #[error("A key can send only one line.")]
    ManyLines,
}

/// The text of one chat message: one line that is not empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct ChatText(String);

impl ChatText {
    /// The text with no spaces at its ends.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is empty or has more than one line.
    pub fn new(text: &str) -> Result<Self, ChatTextError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ChatTextError::Empty);
        }
        let ends_line = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
        if text.contains(ends_line) {
            return Err(ChatTextError::ManyLines);
        }
        Ok(Self(text.to_owned()))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChatText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ChatText {
    type Error = ChatTextError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ChatText> for String {
    fn from(text: ChatText) -> Self {
        text.0
    }
}

/// The games in which a chat key works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatGames {
    /// Path of Exile 1 only.
    Poe1,
    /// Path of Exile 2 only.
    Poe2,
    /// Both games.
    Both,
}

impl ChatGames {
    /// The choices in the order of the settings page.
    pub const ALL: [Self; 3] = [Self::Poe1, Self::Poe2, Self::Both];

    /// The label of the choice on the settings page.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Poe1 => "PoE 1",
            Self::Poe2 => "PoE 2",
            Self::Both => "Both",
        }
    }

    /// Whether the key works in `game`.
    #[must_use]
    pub const fn includes(self, game: Game) -> bool {
        matches!(
            (self, game),
            (Self::Both, _) | (Self::Poe1, Game::Poe1) | (Self::Poe2, Game::Poe2)
        )
    }

    /// Whether a game has both keys.
    pub(super) const fn overlaps(self, other: Self) -> bool {
        (self.includes(Game::Poe1) && other.includes(Game::Poe1))
            || (self.includes(Game::Poe2) && other.includes(Game::Poe2))
    }
}

/// A key that sends one chat message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatKey {
    /// The key.
    pub key: OverlayKey,
    /// The message.
    pub text: ChatText,
    /// The games in which the key works.
    #[serde(rename = "game")]
    pub games: ChatGames,
}

/// The chat keys until the user changes them.
pub(super) fn default_keys() -> Vec<ChatKey> {
    let row = |number, text: &str, games| ChatKey {
        key: function_key(number),
        text: ChatText(text.to_owned()),
        games,
    };
    vec![
        row(4, "/monastery", ChatGames::Poe1),
        row(5, "/hideout", ChatGames::Both),
        row(7, "/global 1", ChatGames::Both),
        row(8, "/global 820", ChatGames::Both),
        row(9, "/exit", ChatGames::Both),
        row(10, "/sanctum", ChatGames::Poe1),
        row(11, "/kingsmarch", ChatGames::Poe1),
    ]
}
