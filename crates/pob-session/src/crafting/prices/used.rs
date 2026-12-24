//! The items whose prices matter for one item.

use std::collections::BTreeSet;

use pob_craft::item::CraftItem;
use pob_craft::method::Method;

use crate::crafting::CraftingGame;
use crate::crafting::calculator::combined_methods;

/// `BaseItemTypes.Id` of the base of `item` and of the items that its methods use, with fossils,
/// resonators, and omens.
#[must_use]
pub fn items_for(game: &CraftingGame, item: &CraftItem) -> BTreeSet<String> {
    let engine = game.engine();
    let listed = engine.methods(item).into_iter().map(|info| info.method);
    let methods: Vec<Method> = listed.chain(combined_methods(game, item)).collect();
    let mut ids: BTreeSet<String> = methods
        .iter()
        .flat_map(|method| engine.cost(method))
        .map(|line| line.base_id)
        .collect();
    ids.insert(game.price_id(item));
    ids
}
