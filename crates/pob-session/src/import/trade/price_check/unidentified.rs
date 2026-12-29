//! The unique items that an unidentified unique item can be. The game shows only its base.

use pob_core::Game;
use pob_data_gen::game_data::UniqueItemDef;

use super::known::is_base;
use crate::Sessions;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity, GameItemState};

/// Whether `unique` can have the base `name`. The data has a variant with the name of the base for
/// a unique item with more than one, such as `Precursor's Emblem`.
fn can_have_base(unique: &UniqueItemDef, name: &str) -> bool {
    let mut variants = unique.raw.lines();
    is_base(&unique.base_name, name)
        || variants.any(|line| {
            line.strip_prefix("Variant: ")
                .is_some_and(|variant| is_base(variant, name))
        })
}

impl Sessions {
    /// The names of the unique items that `item` can be, in the order of the alphabet. Empty for
    /// an item whose name is known, and while the data loads.
    #[must_use]
    pub fn possible_uniques(&self, game: Game, item: &GameItem) -> Vec<String> {
        let is_hidden = item.rarity == GameItemRarity::Unique
            && item.title.is_none()
            && item.facts.has(GameItemState::Unidentified);
        let loaded = self.game_data();
        let data = loaded.games().iter().find(|data| data.game == game);
        let Some(data) = data.filter(|_| is_hidden) else {
            return Vec::new();
        };
        let uniques = data.data.uniques.iter();
        let mut names: Vec<String> = uniques
            .filter(|unique| can_have_base(unique, &item.base_type))
            .map(|unique| unique.name.clone())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}
