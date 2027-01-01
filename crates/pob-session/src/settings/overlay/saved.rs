//! The overlay settings as the settings file has them. The user can edit the file, and a later
//! version can refuse a key that an earlier one saved. The overlay skips such a key, so that the
//! other settings of the file stay.

use serde::Deserialize;

use super::{ChatGames, ChatKey, ChatText, OverlayKey, OverlaySettings};

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct SavedOverlay {
    enabled: bool,
    poe1_league: Option<String>,
    poe2_league: Option<String>,
    check_price_key: Option<String>,
    open_wiki_key: Option<String>,
    open_database_key: Option<String>,
    #[serde(rename = "open_settings_key")]
    open_app_key: Option<String>,
    chat_keys: Option<Vec<SavedChatKey>>,
}

#[derive(Deserialize)]
struct SavedChatKey {
    key: String,
    text: String,
    game: ChatGames,
}

impl SavedChatKey {
    fn read(self) -> Option<ChatKey> {
        Some(ChatKey {
            key: self.key.parse().ok()?,
            text: ChatText::new(&self.text).ok()?,
            games: self.game,
        })
    }
}

impl From<SavedOverlay> for OverlaySettings {
    fn from(saved: SavedOverlay) -> Self {
        let key = |key: Option<String>| key.and_then(|key| key.parse::<OverlayKey>().ok());
        Self {
            enabled: saved.enabled,
            poe1_league: saved.poe1_league,
            poe2_league: saved.poe2_league,
            check_price_key: key(saved.check_price_key),
            open_wiki_key: key(saved.open_wiki_key),
            open_database_key: key(saved.open_database_key),
            open_app_key: key(saved.open_app_key),
            chat_keys: saved
                .chat_keys
                .map(|keys| keys.into_iter().filter_map(SavedChatKey::read).collect()),
        }
        .without_conflicts()
    }
}
