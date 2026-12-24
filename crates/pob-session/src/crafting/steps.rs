//! What the pages read from the steps of a method.

use std::slice;

use pob_craft::Crafting;
use pob_craft::item::CraftItem;
use pob_craft::sampler::Sampler;
use pob_craft::step::Step;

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
