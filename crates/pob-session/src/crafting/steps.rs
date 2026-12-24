//! What the pages read from the steps of a method.

use std::collections::{BTreeSet, HashSet};
use std::slice;

use pob_craft::Crafting;
use pob_craft::item::{CraftItem, ItemMod, Rarity};
use pob_craft::pool::{AffixId, PoolRule, Slot};
use pob_craft::sampler::Sampler;
use pob_craft::step::Step;

use super::CraftingGame;

/// Whether the result of `step` is not random.
const fn is_certain(step: &Step) -> bool {
    matches!(
        step,
        Step::SetRarity(_) | Step::AddInfluence(_) | Step::Corrupt | Step::Clear(_)
    )
}

/// `item` after the steps before the first random one.
pub(super) fn before_random(engine: &Crafting, item: &CraftItem, steps: &[Step]) -> CraftItem {
    let mut item = item.clone();
    let mut sampler = Sampler::new(engine, 0);
    for step in steps.iter().take_while(|step| is_certain(step)) {
        sampler.apply(&mut item, slice::from_ref(step), &|_, _| 0);
    }
    item
}

/// Whether `item` is a normal item as the base price means it.
pub(super) fn is_plain(game: &CraftingGame, item: &CraftItem) -> bool {
    let new = CraftItem::new(item.base, item.item_level);
    *item == new || game.plain_item(item.base, item.item_level).as_ref() == Some(item)
}

/// `item` without modifiers in each rarity, and as a rare item with an unrevealed modifier on each
/// side. Together, they take every method that an item of the base can take.
pub(super) fn plain_items(item: &CraftItem) -> Vec<CraftItem> {
    let plain = |rarity, mods| CraftItem {
        rarity,
        mods,
        implicits: Vec::new(),
        corrupted: false,
        ..item.clone()
    };
    let empty = [Rarity::Normal, Rarity::Magic, Rarity::Rare].map(|rarity| plain(rarity, vec![]));
    let hidden = Slot::ALL.map(|slot| plain(Rarity::Rare, vec![ItemMod::Unrevealed { slot }]));
    empty.into_iter().chain(hidden).collect()
}

/// Collects the modifiers that steps can add. It reads each pool once.
#[derive(Default)]
pub(super) struct AddedAffixes {
    pub(super) affixes: BTreeSet<AffixId>,
    seen: HashSet<PoolRule>,
}

impl AddedAffixes {
    pub(super) fn add_pool(&mut self, engine: &Crafting, item: &CraftItem, rule: &PoolRule) {
        if self.seen.insert(rule.clone()) {
            let pool = engine.build_pool(item, rule);
            self.affixes.extend(pool.entries().map(|entry| entry.affix));
        }
    }

    pub(super) fn add_steps(&mut self, engine: &Crafting, item: &CraftItem, steps: &[Step]) {
        let item = before_random(engine, item, steps);
        for step in steps {
            match step {
                Step::AddOneOf { affixes, .. } | Step::SetImplicit { affixes, .. } => {
                    self.affixes.extend(affixes.iter().map(|&(affix, _)| affix));
                }
                Step::ReplaceOneOf(pairs) => {
                    self.affixes.extend(pairs.iter().map(|&(_, affix)| affix));
                }
                Step::Roll { rule, .. } | Step::Reveal { rule, .. } => {
                    self.add_pool(engine, &item, rule);
                }
                Step::Chance { steps, .. } => self.add_steps(engine, &item, steps),
                Step::SetRarity(_)
                | Step::AddInfluence(_)
                | Step::Corrupt
                | Step::Clear(_)
                | Step::Remove { .. }
                | Step::AddUnrevealed { .. }
                | Step::Fracture(_) => {}
            }
        }
    }
}
