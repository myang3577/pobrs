//! The database of a game: the gems, items, passives, and other things of the game data, without a
//! build. Each entry has a row in a list and its details.

mod atlas;
mod base_items;
mod details;
mod entries;
mod filters;
mod item_entry;
mod mechanics;
mod modifiers;
mod odds;
mod search;
mod special;
#[cfg(test)]
mod tests;

use pob_build::{BuildError, GemPick};
use pob_core::Game;
use pob_data_gen::game_data::TieredCurrencyDef;
use serde::{Deserialize, Serialize};

pub use self::details::{
    AdditionalQuality, AffixList, ColumnGroup, DetailSection, EffectGroup, EntryCard, EntryDetails,
    EntryEffect, EntryLink, GemCard, GemPreview, ItemText, LevelTable, MinionStats, PassiveCard,
    PoolPart, SectionBody, Table, TextBlock, VariantChoice, has_known_weights,
};
pub use self::filters::{Attribute, EntryFilter, filters};
pub(crate) use self::item_entry::named_entry;
pub use self::mechanics::timeless::ConqueredPassive;
pub use self::odds::{AffixId, DEFAULT_ITEM_LEVEL, Odds, OddsChoices, OpenSlot, chance};
pub use self::search::{MatchRank, Matches, matching};
pub use self::special::{ModifierList, ModifierRow, ModifierTier};
use crate::{BuildSession, SessionError};

/// A kind of entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseCategory {
    /// Skill gems and support gems.
    Gems,
    /// Unique items.
    Uniques,
    /// Base items.
    Bases,
    /// The modifiers of each type of item.
    Modifiers,
    /// The passives of the passive tree.
    Passives,
    /// The passives of the Atlas tree.
    Atlas,
    /// The keywords that the game explains.
    Keywords,
    /// Runes, soul cores, and the other things that go into a rune socket (`PoE` 2).
    Runes,
    /// Tattoos and runegrafts (`PoE` 1).
    Tattoos,
    /// The gods of the pantheon (`PoE` 1).
    Pantheon,
    /// The monsters that the player can raise as spectres.
    Monsters,
}

impl DatabaseCategory {
    /// The categories of `game`, in the order of the page.
    #[must_use]
    pub const fn for_game(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[
                Self::Gems,
                Self::Uniques,
                Self::Bases,
                Self::Modifiers,
                Self::Passives,
                Self::Atlas,
                Self::Tattoos,
                Self::Pantheon,
                Self::Monsters,
                Self::Keywords,
            ],
            Game::Poe2 => &[
                Self::Gems,
                Self::Uniques,
                Self::Bases,
                Self::Modifiers,
                Self::Passives,
                Self::Atlas,
                Self::Runes,
                Self::Monsters,
                Self::Keywords,
            ],
        }
    }

    /// The label of the category.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Gems => "Gems",
            Self::Uniques => "Uniques",
            Self::Bases => "Base items",
            Self::Modifiers => "Modifiers",
            Self::Passives => "Passives",
            Self::Atlas => "Atlas",
            Self::Keywords => "Keywords",
            Self::Runes => "Runes",
            Self::Tattoos => "Tattoos",
            Self::Pantheon => "Pantheon",
            Self::Monsters => "Monsters",
        }
    }
}

/// Names an entry of the database of a game.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntryId {
    /// The kind of the entry.
    pub category: DatabaseCategory,
    /// The key of the entry, which is unique in its category.
    pub key: String,
}

/// The picture of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryArt {
    /// The art of a gem, with its color: `str`, `dex`, `int`, or `none`.
    Gem {
        /// The base item ID of the gem.
        base_id: String,
        /// The color of the gem.
        color: String,
    },
    /// The art of an item with a text, such as a unique item.
    Item {
        /// The item text.
        raw: String,
        /// The name of the base item.
        base_name: String,
        /// The base item ID, when the game data has the base.
        base_id: Option<String>,
    },
    /// The art of a base item.
    Base(String),
    /// An icon of the passive tree.
    TreeIcon(String),
    /// An icon of the Atlas tree.
    AtlasIcon(String),
    /// The interface icon with this key, which all entries of the same type have.
    Kind(String),
    /// The entry has no picture.
    None,
}

/// A row of the list of a category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseEntry {
    /// The key of the entry, which is unique in its category.
    pub key: String,
    /// The name.
    pub name: String,
    /// The text below the name.
    pub detail: String,
    /// The group of entries under one title that the entry belongs to. `None` in a category
    /// without groups. The entries of a group are next to each other, the best one first.
    pub group: Option<String>,
    /// The level that a base item needs. `None` in the other categories.
    pub level: Option<u32>,
    /// The filters of its category that the entry passes.
    pub filters: Vec<EntryFilter>,
    /// More text that a search finds.
    pub lines: Vec<String>,
    /// The text of legacy modifiers, which a search finds after all other entries.
    pub legacy_lines: Vec<String>,
    /// The picture.
    pub art: EntryArt,
}

impl DatabaseEntry {
    /// The type of the entry inside its category, for example the item type. `None` in a category
    /// without types.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.filters.iter().find_map(|filter| match filter {
            EntryFilter::Kind(kind) => Some(kind.as_str()),
            _ => None,
        })
    }
}

/// The entries of one category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryEntries {
    /// The category.
    pub category: DatabaseCategory,
    /// The entries, in the order of the list.
    pub entries: Vec<DatabaseEntry>,
}

impl BuildSession {
    /// The entries of each category of `game`. `None` while the game data is not loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn database_entries(
        &self,
        game: Game,
    ) -> Result<Option<Vec<CategoryEntries>>, SessionError> {
        let Some(game_data) = self.lock()?.game_data_shared(game) else {
            return Ok(None);
        };
        DatabaseCategory::for_game(game)
            .iter()
            .map(|&category| {
                Ok(CategoryEntries {
                    category,
                    entries: entries::entries(self, &game_data, category)?,
                })
            })
            .collect::<Result<_, SessionError>>()
            .map(Some)
    }

    /// The details of the entry `id` of `game`, an item with variants at the one of `choice`.
    /// `None` when the game data does not have it.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the item does not have the variant.
    pub fn database_details(
        &self,
        game: Game,
        id: &EntryId,
        choice: &VariantChoice,
    ) -> Result<Option<EntryDetails>, SessionError> {
        let Some(game_data) = self.lock()?.game_data_shared(game) else {
            return Ok(None);
        };
        details::details(self, &game_data, id, choice)
    }

    /// The currency of `game` whose new modifiers have a minimum level. `PoE` 1 has none.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn tiered_currency(&self, game: Game) -> Result<Vec<TieredCurrencyDef>, SessionError> {
        let game_data = self.lock()?.game_data_shared(game);
        Ok(game_data.map_or_else(Vec::new, |game_data| game_data.data.tiered_currency.clone()))
    }

    /// The tooltip and minions of `gem` at `level` and `quality` without a build.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the game data does not have the gem.
    pub fn database_gem_preview(
        &self,
        game: Game,
        gem: &GemPick<'_>,
        level: u32,
        quality: u32,
    ) -> Result<GemPreview, SessionError> {
        let not_loaded = BuildError::GameDataNotLoaded(game);
        let game_data = self.lock()?.game_data_shared(game).ok_or(not_loaded)?;
        GemPreview::read(&game_data, gem, level, quality)
    }
}
