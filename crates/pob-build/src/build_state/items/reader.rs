//! Item metadata reads that share one item base table across many items.

use std::borrow::Cow;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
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
use crate::game_data::tree_versions::is_ruthless_build;
use crate::{BuildError, GameData, GameModParser};

/// The character that an item card is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardCharacter {
    /// The character level, which the requirements of a `PoE` 2 card read.
    pub level: u32,
    /// Whether the build uses the Ruthless rules, which change some reminder texts.
    pub ruthless: bool,
}

impl CardCharacter {
    /// The character of `doc`.
    #[must_use]
    pub fn of(doc: &BuildDocument) -> Self {
        Self {
            level: doc.meta.level,
            ruthless: is_ruthless_build(doc),
        }
    }
}

/// Reads the metadata of items of one game. It builds the `PoE` 1 item base table once, so
/// reading many items does not build it again for each item.
#[derive(Debug)]
pub struct ItemReader<'a> {
    game: Game,
    game_data: Option<&'a GameData>,
    poe1_options: ItemBases,
    mod_parser: Cow<'a, GameModParser>,
}

impl<'a> ItemReader<'a> {
    /// Creates a reader for items of `game`, resolving bases and modifier names from `game_data`
    /// when loaded.
    #[must_use]
    pub fn new(game: Game, game_data: Option<&'a GameData>) -> Self {
        let game_data = game_data.filter(|gd| gd.game == game);
        let data = game_data.map(|gd| &gd.data);
        let poe1_options = match game {
            Game::Poe1 => poe1_parse_options(data),
            Game::Poe2 => ItemBases::default(),
        };
        let mod_parser = game_data.map_or_else(
            || Cow::Owned(GameModParser::empty(game)),
            |gd| Cow::Borrowed(&gd.mod_parser),
        );
        Self {
            game,
            game_data,
            poe1_options,
            mod_parser,
        }
    }

    /// Game of the items.
    #[must_use]
    pub(in crate::build_state::items) const fn game(&self) -> Game {
        self.game
    }

    /// Loaded game data bundle, if any.
    #[must_use]
    pub(in crate::build_state::items) fn data(&self) -> Option<&'a GameDataBundle> {
        self.game_data.map(|gd| &gd.data)
    }

    /// Loaded game data, if any.
    #[must_use]
    pub(in crate::build_state::items) const fn game_data(&self) -> Option<&'a GameData> {
        self.game_data
    }

    /// Modifier parser for the reader's game.
    pub(in crate::build_state::items) fn mod_parser(&self) -> &GameModParser {
        &self.mod_parser
    }

    /// `PoE` 1 parser options with the item base table of the game data.
    pub(in crate::build_state::items) const fn poe1_options(&self) -> &ItemBases {
        &self.poe1_options
    }

    /// Variant, rollable modifier, and `PoE` 2 rune socket metadata of `raw`.
    #[must_use]
    pub fn controls(&self, raw: &RawItem) -> ItemControlsMeta {
        match &*self.mod_parser {
            GameModParser::Poe1(parser) => poe1_controls_meta(raw, &self.poe1_options, parser),
            GameModParser::Poe2(parser) => poe2_controls_meta(raw, self.data(), parser),
        }
    }

    /// Crafting properties of `raw`.
    #[must_use]
    pub fn craft_state(&self, raw: &RawItem) -> ItemCraftState {
        craft_state_of(raw, self)
    }

    /// Computed card content of `raw` for `character`. `None` when `game_data` is not of the game
    /// of the reader or no game data is loaded.
    #[must_use]
    pub fn card(
        &self,
        raw: &RawItem,
        game_data: &GameData,
        character: CardCharacter,
    ) -> Option<ItemCard> {
        let data = self.data()?;
        match (self.game, &game_data.constants, &game_data.mod_parser) {
            (Game::Poe1, GameConstants::Poe1(constants), GameModParser::Poe1(parser)) => {
                Some(pob_poe1::calc::item_card(
                    raw,
                    data,
                    &self.poe1_options,
                    (&game_data.tree, constants),
                    parser,
                    character.ruthless,
                ))
            }
            (Game::Poe2, GameConstants::Poe2(constants), GameModParser::Poe2(parser)) => Some(
                pob_poe2::calc::item_card(raw, data, constants, parser, character.level),
            ),
            _ => None,
        }
    }

    /// Equipment slots that can accept `raw`.
    #[must_use]
    pub fn compatible_slots(&self, raw: &RawItem) -> Vec<String> {
        compatible_item_slots(self.game, raw, self.data())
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
        let mut card = ItemReader::new(doc.game, Some(game_data))
            .card(
                &new_raw_item(0, raw_text),
                game_data,
                CardCharacter::of(doc),
            )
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
