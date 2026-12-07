//! Item metadata reads that share one item base table across many items.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::ParseOptions;

use super::controls::{
    ItemControlsMeta, poe1_controls_meta, poe1_parse_options, poe2_controls_meta,
};
use super::craft::{ItemCraftState, craft_state_of};
use super::pool::compatible_item_slots;

/// Reads the metadata of items of one game. It builds the `PoE` 1 item base table once, so
/// reading many items does not build it again for each item.
#[derive(Debug)]
pub struct ItemReader<'a> {
    game: Game,
    data: Option<&'a GameDataBundle>,
    poe1_options: ParseOptions,
}

impl<'a> ItemReader<'a> {
    /// Creates a reader for items of `game`, resolving bases from `data` when loaded.
    #[must_use]
    pub fn new(game: Game, data: Option<&'a GameDataBundle>) -> Self {
        let poe1_options = match game {
            Game::Poe1 => poe1_parse_options(data),
            Game::Poe2 => ParseOptions::default(),
        };
        Self {
            game,
            data,
            poe1_options,
        }
    }

    /// Game of the items.
    #[must_use]
    pub(in crate::state::items) const fn game(&self) -> Game {
        self.game
    }

    /// Loaded game data, if any.
    #[must_use]
    pub(in crate::state::items) const fn data(&self) -> Option<&'a GameDataBundle> {
        self.data
    }

    /// `PoE` 1 parser options with the item base table of the game data.
    pub(in crate::state::items) const fn poe1_options(&self) -> &ParseOptions {
        &self.poe1_options
    }

    /// Variant, rollable modifier, and `PoE` 2 rune socket metadata of `raw`.
    #[must_use]
    pub fn controls(&self, raw: &RawItem) -> ItemControlsMeta {
        match self.game {
            Game::Poe1 => poe1_controls_meta(raw, &self.poe1_options),
            Game::Poe2 => poe2_controls_meta(raw, self.data),
        }
    }

    /// Crafting properties of `raw`.
    #[must_use]
    pub fn craft_state(&self, raw: &RawItem) -> ItemCraftState {
        craft_state_of(raw, self)
    }

    /// Equipment slots that can accept `raw`.
    #[must_use]
    pub fn compatible_slots(&self, raw: &RawItem) -> Vec<String> {
        compatible_item_slots(self.game, raw, self.data)
    }
}
