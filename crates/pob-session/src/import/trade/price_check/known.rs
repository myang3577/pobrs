//! Whether the data of pobrs has an item. The data comes with the app, so it does not have an item
//! that a later update of the game added.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;

use super::category::{HEIST_EQUIPMENT, category};
use crate::Sessions;
use crate::assets::item_art::is_same_name;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};

/// Whether the game data has each base of the trade category `category`.
fn has_all_bases(category: &str) -> bool {
    !category.starts_with(HEIST_EQUIPMENT)
        && !matches!(
            category,
            "accessory.trinket"
                | "azmeri.charm"
                | "heistmission.contract"
                | "map.waystone"
                | "sanctum.relic"
        )
}

/// Whether `data` has the base `name`. It has more than one base for a name such as
/// `Two-Toned Boots`, with the difference in parentheses.
fn has_base(data: &GameDataBundle, name: &str) -> bool {
    data.bases.iter().any(|base| is_base(&base.name, name))
}

/// Whether the game writes `name` for the base `base` of the game data.
pub(super) fn is_base(base: &str, name: &str) -> bool {
    let common = base.split_once(" (").map(|(common, _)| common);
    is_same_name(base, name) || common.is_some_and(|common| is_same_name(common, name))
}

/// Whether `data` has the gem `name`. It has a support gem without the last word of its name.
fn has_gem(data: &GameDataBundle, name: &str) -> bool {
    let names = [Some(name), name.strip_suffix(" Support")];
    let mut names = names.into_iter().flatten();
    names.any(|name| data.gems.iter().any(|gem| is_same_name(&gem.name, name)))
}

impl Sessions {
    /// Whether the data of pobrs lacks `item`, because the game is newer than the data. `false`
    /// also for an item of a kind that the data does not have completely, such as a map or a
    /// fragment, and while the data loads.
    #[must_use]
    pub fn lacks_game_item(&self, game: Game, item: &GameItem) -> bool {
        let loaded = self.game_data();
        let games = loaded.games();
        let Some(data) = games.iter().find(|data| data.game == game) else {
            return false;
        };
        let data = &data.data;
        if item.rarity == GameItemRarity::Gem {
            return !has_gem(data, &item.base_type);
        }
        if item.rarity == GameItemRarity::Other {
            // The data has only the currency of the exchange for `PoE` 1.
            let is_listed = game == Game::Poe2 && item.class == "Stackable Currency";
            return is_listed && !self.has_currency(game, &item.base_type);
        }
        if !category(game, item).is_some_and(has_all_bases) {
            return false;
        }
        match &item.title {
            Some(title) if item.rarity == GameItemRarity::Unique => {
                !self.has_unique(game, data, title)
            }
            _ => !has_base(data, &item.base_type),
        }
    }

    /// Whether the trade data has the currency `name`. `true` when the trade data does not load.
    fn has_currency(&self, game: Game, name: &str) -> bool {
        let trade = self
            .game_data()
            .trade(game, self.assets().data_dir(game).as_deref());
        trade.map_or(true, |trade| {
            trade.currency_names.values().any(|known| known == name)
        })
    }

    /// Whether the game data or the art of the items has the unique item `title`.
    fn has_unique(&self, game: Game, data: &GameDataBundle, title: &str) -> bool {
        let name = title.strip_prefix("Foulborn ").unwrap_or(title);
        let mut uniques = data.uniques.iter();
        if uniques.any(|unique| is_same_name(&unique.name, name)) {
            return true;
        }
        let art = self.assets().item_art_manifest(game).ok().flatten();
        art.is_some_and(|art| art.uniques.keys().any(|known| is_same_name(known, name)))
    }
}
