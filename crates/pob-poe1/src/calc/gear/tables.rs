//! Lookup tables of the game data that every calculation reads.

use std::collections::HashMap;
use std::sync::Arc;

use pob_data_gen::game_data::GameDataBundle;

use crate::calc::setup::gem_game_ids;
use crate::item::ItemBases;

/// Tables that are made once for a game data bundle.
#[derive(Debug)]
pub(in crate::calc) struct Tables {
    /// Bases for the item parser.
    pub(in crate::calc) item_bases: Arc<ItemBases>,
    /// Lowercase gem name to game ID.
    pub(in crate::calc) gem_game_ids: Arc<HashMap<String, String>>,
}

/// Returns the tables of a bundle.
pub(in crate::calc) fn tables(data: &GameDataBundle) -> Arc<Tables> {
    data.engine_tables.get_or_init(|| Tables {
        item_bases: Arc::new(ItemBases::from_bundle(data)),
        gem_game_ids: Arc::new(gem_game_ids(&data.gems)),
    })
}
