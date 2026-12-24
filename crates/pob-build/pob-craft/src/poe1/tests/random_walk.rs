//! No sequence of methods makes an item that breaks a rule.

use super::fixtures::{Small, TestResult};
use crate::Crafting;
use crate::item::{CraftItem, ModKind, Rarity};
use crate::method::Assumptions;
use crate::pool::Slot;
use crate::sampler::Sampler;
use crate::step::CountChances;

const WALKS: u32 = 150;
const METHODS: usize = 12;

/// The rules that every method keeps.
fn check(crafting: &Crafting, item: &CraftItem) {
    assert!(crafting.is_valid(item), "{item:?}");
    let count = |kind| item.mods.iter().filter(|own| own.is(kind)).count();
    assert!(count(ModKind::Crafted) <= 3, "{item:?}");
    let fractured = item.mods.iter().filter(|own| own.is_fractured());
    assert!(fractured.count() <= 1, "{item:?}");
    assert!(item.influences.len() <= 2, "{item:?}");
    assert!(item.influences.is_empty() || item.implicits.is_empty() || item.corrupted);
    if item.rarity == Rarity::Normal {
        assert!(item.mods.is_empty(), "{item:?}");
    }
    let hidden = item.mods.iter().filter(|own| own.affix().is_none());
    assert!(hidden.count() <= 1, "{item:?}");
}

#[test]
fn usable_methods_never_make_an_invalid_item() -> TestResult {
    let small = Small::with_count(4)?;
    let crafting = &small.crafting;
    let assumptions = Assumptions {
        magic_mods: CountChances::equal(1, 2),
        rare_mods: CountChances::equal(4, 6),
    };
    let mut sampler = Sampler::new(crafting, 5);
    let mut applied = std::collections::BTreeSet::new();
    for walk in 0..WALKS {
        let mut item = CraftItem::new(if walk % 5 == 0 { 1 + walk / 5 % 2 } else { 0 }, 100);
        for _ in 0..METHODS {
            let mut usable = crafting.methods(&item);
            usable.retain(|info| info.blocked.is_none());
            if usable.is_empty() {
                break;
            }
            let info = usable.swap_remove(sampler.rng().below(usable.len()));
            let steps = crafting
                .steps(&item, &info.method, &assumptions)
                .map_err(|reason| reason.to_string())?;
            sampler.apply(&mut item, &steps, &|_, _| 0);
            check(crafting, &item);
            applied.insert(info.name);
        }
        assert!(item.count(Slot::Prefix) <= 3);
    }
    assert!(applied.len() > 40, "only {} methods ran", applied.len());
    Ok(())
}
