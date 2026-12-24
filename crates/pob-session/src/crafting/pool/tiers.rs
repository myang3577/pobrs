//! The tier numbers of the modifiers that a base rolls.

use std::collections::HashMap;

use pob_craft::item::CraftItem;
use pob_craft::pool::{AffixId, GroupId, Slot};

use crate::crafting::CraftingGame;

/// Tier numbers in the pool of an item at the highest item level. Tier 1 has the highest level.
#[derive(Debug, Clone, Default)]
pub(in crate::crafting) struct BaseTiers(HashMap<AffixId, (usize, usize)>);

impl BaseTiers {
    pub(in crate::crafting) fn of(game: &CraftingGame, item: &CraftItem) -> Self {
        let engine = game.engine();
        let mut item = item.clone();
        item.item_level = u16::MAX;
        let mut groups: HashMap<(GroupId, Slot), Vec<AffixId>> = HashMap::new();
        if let Some(rule) = engine.base_rule(&item) {
            for entry in engine.build_pool(&item, &rule).entries() {
                let key = (engine.affix(entry.affix).group, entry.slot);
                groups.entry(key).or_default().push(entry.affix);
            }
        }
        let mut tiers = HashMap::new();
        for mut group in groups.into_values() {
            group.sort_by_key(|&id| (std::cmp::Reverse(engine.affix(id).level), id));
            let count = group.len();
            tiers.extend(group.into_iter().zip((1..).map(|tier| (tier, count))));
        }
        Self(tiers)
    }

    /// The tier of `affix` and the number of tiers, or `None` when the base does not roll it.
    pub(in crate::crafting) fn get(&self, affix: AffixId) -> Option<(usize, usize)> {
        self.0.get(&affix).copied()
    }
}
