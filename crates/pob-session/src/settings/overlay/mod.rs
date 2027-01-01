//! The settings of the in-game overlay: whether it is on, the league of each game, and its keys.

mod chat;
mod key;
mod saved;
#[cfg(test)]
mod tests;

pub use chat::{ChatGames, ChatKey, ChatText, ChatTextError};
pub use key::{KeyModifiers, OverlayKey, OverlayKeyError};

use pob_core::Game;
use serde::{Deserialize, Serialize};

/// What the overlay does when the user presses one of its keys that are not chat keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayAction {
    /// Checks the price of the item under the cursor.
    CheckPrice,
    /// Opens the wiki page of the item under the cursor.
    OpenWiki,
    /// Opens the item under the cursor in the Database, over the game.
    OpenDatabase,
    /// Opens or closes the app over the game.
    OpenApp,
}

impl OverlayAction {
    /// The actions in the order of the settings page.
    pub const ALL: [Self; 4] = [
        Self::OpenApp,
        Self::CheckPrice,
        Self::OpenDatabase,
        Self::OpenWiki,
    ];

    /// The key of the action until the user changes it.
    #[must_use]
    pub const fn default_key(self) -> OverlayKey {
        match self {
            Self::CheckPrice => key::CTRL_D,
            Self::OpenWiki => key::CTRL_ALT_W,
            Self::OpenDatabase => key::CTRL_ALT_D,
            Self::OpenApp => key::SHIFT_SPACE,
        }
    }
}

/// A key that the overlay already uses in the same game.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyInUse {
    /// The key belongs to an action.
    #[error("{}", action_in_use(*key, *action))]
    Action {
        /// The key.
        key: OverlayKey,
        /// The action that has it.
        action: OverlayAction,
    },
    /// The key sends a chat command.
    #[error("{key} already sends {text}. Pick another key.")]
    Chat {
        /// The key.
        key: OverlayKey,
        /// The text that it sends.
        text: ChatText,
    },
}

fn action_in_use(key: OverlayKey, action: OverlayAction) -> String {
    match action {
        OverlayAction::CheckPrice => format!("{key} is the price check key. Pick another key."),
        OverlayAction::OpenWiki => format!("{key} opens the wiki. Pick another key."),
        OverlayAction::OpenDatabase => {
            format!("{key} opens the item in the Database. Pick another key.")
        }
        OverlayAction::OpenApp => {
            format!("{key} opens pobrs in game. Pick another key.")
        }
    }
}

/// The settings of the in-game overlay, which is off until the user turns it on. A key has no saved
/// value until the user changes it, so that a new version of the app can change a default.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "saved::SavedOverlay")]
pub struct OverlaySettings {
    enabled: bool,
    poe1_league: Option<String>,
    poe2_league: Option<String>,
    check_price_key: Option<OverlayKey>,
    open_wiki_key: Option<OverlayKey>,
    open_database_key: Option<OverlayKey>,
    #[serde(rename = "open_settings_key")]
    open_app_key: Option<OverlayKey>,
    chat_keys: Option<Vec<ChatKey>>,
}

impl OverlaySettings {
    /// Whether the overlay is on.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Turns the overlay on or off.
    pub const fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// The league that the user chose for the prices of `game`. `None` for the current league.
    #[must_use]
    pub fn league(&self, game: Game) -> Option<&str> {
        match game {
            Game::Poe1 => self.poe1_league.as_deref(),
            Game::Poe2 => self.poe2_league.as_deref(),
        }
    }

    /// Chooses the league for the prices of `game`. `None` follows the current league.
    pub fn set_league(&mut self, game: Game, league: Option<String>) {
        match game {
            Game::Poe1 => self.poe1_league = league,
            Game::Poe2 => self.poe2_league = league,
        }
    }

    /// The key of `action`.
    #[must_use]
    pub fn key(&self, action: OverlayAction) -> OverlayKey {
        match action {
            OverlayAction::CheckPrice => self.check_price_key,
            OverlayAction::OpenWiki => self.open_wiki_key,
            OverlayAction::OpenDatabase => self.open_database_key,
            OverlayAction::OpenApp => self.open_app_key,
        }
        .unwrap_or_else(|| action.default_key())
    }

    /// Changes the key of `action`.
    ///
    /// # Errors
    ///
    /// Returns an error and changes nothing if another action or a chat key has the key.
    pub fn set_key(&mut self, action: OverlayAction, key: OverlayKey) -> Result<(), KeyInUse> {
        self.check_actions(key, Some(action))?;
        check_chat_keys(&self.chat_keys(), key, ChatGames::Both)?;
        *self.saved_key(action) = Some(key).filter(|key| *key != action.default_key());
        Ok(())
    }

    const fn saved_key(&mut self, action: OverlayAction) -> &mut Option<OverlayKey> {
        match action {
            OverlayAction::CheckPrice => &mut self.check_price_key,
            OverlayAction::OpenWiki => &mut self.open_wiki_key,
            OverlayAction::OpenDatabase => &mut self.open_database_key,
            OverlayAction::OpenApp => &mut self.open_app_key,
        }
    }

    /// The chat keys in the order of the settings page.
    #[must_use]
    pub fn chat_keys(&self) -> Vec<ChatKey> {
        self.chat_keys.clone().unwrap_or_else(chat::default_keys)
    }

    /// Fails if an action or a chat key uses `key` in one of `games`. The chat key at the position
    /// `except`, which gets the key, does not count.
    ///
    /// # Errors
    ///
    /// Returns what has the key.
    pub fn check_chat_key(
        &self,
        key: OverlayKey,
        games: ChatGames,
        except: Option<usize>,
    ) -> Result<(), KeyInUse> {
        self.check_actions(key, None)?;
        let mut others = self.chat_keys();
        if let Some(position) = except.filter(|position| *position < others.len()) {
            others.remove(position);
        }
        check_chat_keys(&others, key, games)
    }

    /// Changes the chat keys.
    ///
    /// # Errors
    ///
    /// Returns an error and changes nothing if an action has one of the keys, or if two chat keys
    /// use the same key in one game.
    pub fn set_chat_keys(&mut self, keys: Vec<ChatKey>) -> Result<(), KeyInUse> {
        for (position, chat) in keys.iter().enumerate() {
            self.check_actions(chat.key, None)?;
            check_chat_keys(&keys[..position], chat.key, chat.games)?;
        }
        self.chat_keys = Some(keys).filter(|keys| *keys != chat::default_keys());
        Ok(())
    }

    /// Gives the actions their default keys, and restores the default chat keys.
    pub fn reset_keys(&mut self) {
        for action in OverlayAction::ALL {
            *self.saved_key(action) = None;
        }
        self.chat_keys = None;
    }

    /// The settings with only the chat keys that the overlay can use. An action keeps its key, and
    /// the first of two chat keys keeps it. Of two actions with one key, one that the user changed
    /// gets its default key.
    fn without_conflicts(mut self) -> Self {
        // A default key can be one that the user chose for another action in an earlier version.
        while let Some(action) = OverlayAction::ALL.into_iter().find(|action| {
            let key = self.key(*action);
            key != action.default_key() && self.check_actions(key, Some(*action)).is_err()
        }) {
            *self.saved_key(action) = None;
        }
        if let Some(keys) = self.chat_keys.take() {
            let mut usable: Vec<ChatKey> = Vec::new();
            for chat in keys {
                if self.check_actions(chat.key, None).is_ok()
                    && check_chat_keys(&usable, chat.key, chat.games).is_ok()
                {
                    usable.push(chat);
                }
            }
            self.chat_keys = Some(usable);
        }
        self
    }

    /// Fails if an action other than `except` has `key`.
    fn check_actions(
        &self,
        key: OverlayKey,
        except: Option<OverlayAction>,
    ) -> Result<(), KeyInUse> {
        OverlayAction::ALL
            .into_iter()
            .filter(|action| Some(*action) != except)
            .find(|action| self.key(*action) == key)
            .map_or(Ok(()), |action| Err(KeyInUse::Action { key, action }))
    }
}

/// Fails if one of `chat_keys` uses `key` in one of `games`.
fn check_chat_keys(
    chat_keys: &[ChatKey],
    key: OverlayKey,
    games: ChatGames,
) -> Result<(), KeyInUse> {
    chat_keys
        .iter()
        .find(|chat| chat.key == key && chat.games.overlaps(games))
        .map_or(Ok(()), |chat| {
            Err(KeyInUse::Chat {
                key,
                text: chat.text.clone(),
            })
        })
}
