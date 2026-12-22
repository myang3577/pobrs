//! Item metadata reads that share one item base table across many items.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_core::item::card::ItemCard;
use pob_data_gen::constants::GameConstants;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::ItemBases;

use super::controls::{
    ItemControlsMeta, poe1_controls_meta, poe1_parse_options, poe2_controls_meta,
};
use super::craft::{ItemCraftState, craft_state_of};
use super::new_raw_item;
use super::pool::compatible_item_slots;
use crate::build_state::BuildState;
use crate::{BuildError, GameData};

/// Reads the metadata of items of one game. It builds the `PoE` 1 item base table once, so
/// reading many items does not build it again for each item.
#[derive(Debug)]
pub struct ItemReader<'a> {
    game: Game,
    data: Option<&'a GameDataBundle>,
    poe1_options: ItemBases,
}

impl<'a> ItemReader<'a> {
    /// Creates a reader for items of `game`, resolving bases from `data` when loaded.
    #[must_use]
    pub fn new(game: Game, data: Option<&'a GameDataBundle>) -> Self {
        let poe1_options = match game {
            Game::Poe1 => poe1_parse_options(data),
            Game::Poe2 => ItemBases::default(),
        };
        Self {
            game,
            data,
            poe1_options,
        }
    }

    /// Game of the items.
    #[must_use]
    pub(in crate::build_state::items) const fn game(&self) -> Game {
        self.game
    }

    /// Loaded game data, if any.
    #[must_use]
    pub(in crate::build_state::items) const fn data(&self) -> Option<&'a GameDataBundle> {
        self.data
    }

    /// `PoE` 1 parser options with the item base table of the game data.
    pub(in crate::build_state::items) const fn poe1_options(&self) -> &ItemBases {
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

    /// Computed card content of `raw` for a character of `level`. `None` when `game_data` is not
    /// of the game of the reader or no game data is loaded.
    #[must_use]
    pub fn card(&self, raw: &RawItem, game_data: &GameData, level: u32) -> Option<ItemCard> {
        let data = self.data?;
        match (self.game, &game_data.constants) {
            (Game::Poe1, GameConstants::Poe1(constants)) => Some(pob_poe1::calc::item_card(
                raw,
                data,
                &self.poe1_options,
                (&game_data.tree, constants),
            )),
            (Game::Poe2, GameConstants::Poe2(constants)) => {
                Some(pob_poe2::calc::item_card(raw, data, constants, level))
            }
            _ => None,
        }
    }

    /// Equipment slots that can accept `raw`.
    #[must_use]
    pub fn compatible_slots(&self, raw: &RawItem) -> Vec<String> {
        compatible_item_slots(self.game, raw, self.data)
    }
}

impl BuildState {
    /// Computed card content of item text for the active build, with what the last calculation of
    /// the build gives it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or the data of its game is not loaded.
    pub fn item_card(&self, raw_text: &str) -> Result<ItemCard, BuildError> {
        let doc = self.active_build_ref()?;
        let not_loaded = || BuildError::GameDataNotLoaded(doc.game);
        let game_data = self.game_data(doc.game).ok_or_else(not_loaded)?;
        let mut card = ItemReader::new(doc.game, Some(&game_data.data))
            .card(&new_raw_item(0, raw_text), game_data, doc.meta.level)
            .ok_or_else(not_loaded)?;
        if let Some(context) = self
            .cached_active_output_arc()
            .and_then(|output| output.item_card.clone())
        {
            context.apply(&mut card);
        }
        Ok(card)
    }
}
