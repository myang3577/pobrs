//! The art of an item that the game copied, and of an item of which only the name is known.

use pob_core::Game;

use super::AssetStore;
use super::item_art::{resolve_item_art_from_raw, unique_arts};
use crate::settings::data_load::LoadedGameData;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};
use crate::{BuildSession, Sessions};

/// The orb that shows a captured beast.
const BEAST_ID: &str = "Metadata/Items/Currency/CurrencyItemisedCapturedMonster";

/// The short trade IDs of the currencies of most prices, with their names.
const PRICE_CURRENCIES: [(&str, &str); 14] = [
    ("alch", "Orb of Alchemy"),
    ("alt", "Orb of Alteration"),
    ("annul", "Orb of Annulment"),
    ("aug", "Orb of Augmentation"),
    ("chance", "Orb of Chance"),
    ("chaos", "Chaos Orb"),
    ("divine", "Divine Orb"),
    ("exalted", "Exalted Orb"),
    ("fusing", "Orb of Fusing"),
    ("gcp", "Gemcutter's Prism"),
    ("mirror", "Mirror of Kalandra"),
    ("regal", "Regal Orb"),
    ("transmute", "Orb of Transmutation"),
    ("vaal", "Vaal Orb"),
];

impl Sessions {
    /// The path of the art of an item that the game copied (under `assets/<game>/`). It needs no
    /// open build. `None` when the item has no art.
    #[must_use]
    pub fn game_item_art(&self, game: Game, item: &GameItem) -> Option<String> {
        if let Some(path) = self.currency_name_art(game, &item.base_type) {
            return Some(path);
        }
        let manifest = self.assets().item_art_manifest(game).ok().flatten()?;
        if item.is_beast() {
            return self.beast_art(game);
        }
        let games = self.game_data().games();
        let data = games.iter().find(|loaded| loaded.game == game);
        let data = data.map(|loaded| &loaded.data);
        if item.rarity == GameItemRarity::Gem {
            let gem = data?.gem_by_name(&item.base_type)?;
            return manifest.bases.get(&gem.game_id).cloned();
        }
        let art = resolve_item_art_from_raw(&manifest, data, item.into())?;
        Some(art.path)
    }

    /// The path of the art of a captured beast (under `assets/<game>/`).
    pub(crate) fn beast_art(&self, game: Game) -> Option<String> {
        let manifest = self.assets().item_art_manifest(game).ok().flatten()?;
        manifest.bases.get(BEAST_ID).cloned()
    }

    /// The path of the art of the item `name` (under `assets/<game>/`), of which only the name is
    /// known. `None` when the item has no art.
    pub(crate) fn named_item_art(
        &self,
        game: Game,
        rarity: GameItemRarity,
        name: &str,
    ) -> Option<String> {
        if let Some(path) = self.currency_name_art(game, name) {
            return Some(path);
        }
        let manifest = self.assets().item_art_manifest(game).ok().flatten()?;
        if rarity == GameItemRarity::Unique {
            return unique_arts(&manifest, name)?.first().cloned();
        }
        let games = self.game_data().games();
        let data = &games.iter().find(|loaded| loaded.game == game)?.data;
        manifest
            .bases
            .get(&data.gem_by_name(name)?.game_id)
            .cloned()
    }

    /// The path of the art of the currency with the short trade ID `id` (under `assets/<game>/`).
    /// `None` for a currency that few prices use.
    #[must_use]
    pub fn currency_art(&self, game: Game, id: &str) -> Option<String> {
        currency_art(self.assets(), self.game_data(), game, id)
    }

    /// The path of the art of the currency with `name` (under `assets/<game>/`).
    pub(crate) fn currency_name_art(&self, game: Game, name: &str) -> Option<String> {
        currency_name_art(self.assets(), self.game_data(), game, name)
    }
}

impl BuildSession {
    /// The path of the art of a currency, as [`Sessions::currency_art`] finds it.
    #[must_use]
    pub fn currency_art(&self, game: Game, id: &str) -> Option<String> {
        currency_art(&self.assets, &self.game_data, game, id)
    }
}

fn currency_art(
    assets: &AssetStore,
    game_data: &LoadedGameData,
    game: Game,
    id: &str,
) -> Option<String> {
    let (_, name) = PRICE_CURRENCIES.iter().find(|(known, _)| *known == id)?;
    currency_name_art(assets, game_data, game, name)
}

fn currency_name_art(
    assets: &AssetStore,
    game_data: &LoadedGameData,
    game: Game,
    name: &str,
) -> Option<String> {
    let data_dir = assets.data_dir(game);
    let trade = game_data.trade(game, data_dir.as_deref()).ok()?;
    let manifest = assets.item_art_manifest(game).ok().flatten()?;
    let mut names = trade.currency_names.iter();
    let (id, _) = names.find(|(_, known)| *known == name)?;
    manifest.bases.get(id).cloned()
}
