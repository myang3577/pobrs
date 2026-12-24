//! The crafting engine of one game with the data that its texts need.

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_build::{BaseItemOption, GameData};
use pob_core::Game;
use pob_craft::Crafting;
use pob_craft::item::CraftItem;
use pob_craft::pool::AffixId;
use pob_data_gen::crafting::CraftingData;
use pob_data_gen::game_data::ItemAffixDef;

use crate::{BuildSession, SessionError};

/// The crafting engine of one game, and the names and texts of its data.
#[derive(Debug)]
pub struct CraftingGame {
    engine: Crafting,
    game_data: Arc<GameData>,
    /// Names of the items that methods use, by `BaseItemTypes.Id`.
    item_names: BTreeMap<String, String>,
}

impl CraftingGame {
    /// Joins the loaded game data and the crafting `rules` of a game. `currency_names` has the name
    /// of each currency base type.
    ///
    /// # Errors
    ///
    /// Returns an error if the rules and the game data do not fit.
    pub fn new(
        game_data: Arc<GameData>,
        rules: CraftingData,
        currency_names: &BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let currencies = rules.currencies.iter().map(|def| (&def.base_id, &def.name));
        let essences = rules.essences.iter().map(|def| (&def.base_id, &def.name));
        let fossils = rules.fossils.iter().map(|def| (&def.base_id, &def.name));
        let resonators = rules.resonators.iter().map(|def| (&def.base_id, &def.name));
        let omens = rules.omens.iter().map(|def| (&def.base_id, &def.name));
        let bones = rules.bones.iter().map(|def| (&def.base_id, &def.name));
        let item_names = currency_names
            .iter()
            .chain(currencies)
            .chain(essences)
            .chain(fossils)
            .chain(resonators)
            .chain(omens)
            .chain(bones)
            .map(|(id, name)| (id.clone(), name.clone()))
            .collect();
        let data = &game_data.data;
        let engine = Crafting::new(rules, &data.bases, &data.item_types, &data.item_affixes)?;
        Ok(Self {
            engine,
            game_data,
            item_names,
        })
    }

    /// The game.
    #[must_use]
    pub const fn game(&self) -> Game {
        self.engine.game()
    }

    /// The crafting engine.
    #[must_use]
    pub const fn engine(&self) -> &Crafting {
        &self.engine
    }

    /// The game data that the engine reads.
    #[must_use]
    pub fn game_data(&self) -> &GameData {
        &self.game_data
    }

    /// Names of the items that methods use, by `BaseItemTypes.Id`.
    #[must_use]
    pub const fn item_names(&self) -> &BTreeMap<String, String> {
        &self.item_names
    }

    /// The bases that a player can craft, with their positions in the game data, sorted by class,
    /// level, and name.
    #[must_use]
    pub fn bases(&self) -> Vec<(u32, BaseItemOption)> {
        let mut bases: Vec<_> = (0..)
            .zip(&self.game_data.data.bases)
            .filter(|(_, def)| !def.hidden)
            .filter(|&(index, _)| self.can_craft(index))
            .map(|(index, def)| (index, BaseItemOption::from_def(def, &self.game_data.data)))
            .collect();
        bases.sort_by(|(_, a), (_, b)| {
            (&a.item_type, a.req_level, &a.label).cmp(&(&b.item_type, b.req_level, &b.label))
        });
        bases
    }

    /// Whether the base rolls a modifier at any item level.
    fn can_craft(&self, base: u32) -> bool {
        let item = CraftItem::new(base, u16::MAX);
        self.engine.base_rule(&item).is_some_and(|rule| {
            let pool = self.engine.build_pool(&item, &rule);
            pool.entries().next().is_some()
        })
    }

    pub(super) fn base_option(&self, base: u32) -> Option<BaseItemOption> {
        let def = &self.engine.base(base)?.def;
        Some(BaseItemOption::from_def(def, &self.game_data.data))
    }

    pub(super) fn affix_def(&self, affix: AffixId) -> &ItemAffixDef {
        &self.game_data.data.item_affixes[affix.index()]
    }
}

impl BuildSession {
    /// The crafting engine of `game`. The first call for a game loads it, which takes some time, so
    /// call it on a background thread. All sessions share it.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is not loaded or the crafting rules cannot be read.
    pub fn crafting(&self, game: Game) -> Result<Arc<CraftingGame>, SessionError> {
        self.game_data
            .crafting(game, self.assets.data_dir(game).as_deref())
    }
}
