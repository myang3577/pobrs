//! Pools and steps for the tests of the odds.

use std::sync::atomic::AtomicBool;

use pob_core::Game;
use pob_data_gen::crafting::CraftMod;
use pob_data_gen::game_data::{AffixSource, AffixType, ItemAffixDef};
use serde_json::from_value;

use crate::Crafting;
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::odds::Stop;
use crate::pool::{AffixId, PoolRule, Slot};
use crate::rng::Rng;
use crate::sampler::Sampler;
use crate::step::{CountChances, ModFilter, RollCount, Step};
use crate::target::{Requirement, Target};
use crate::tests::fixtures::{ring, rules};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The flag of a run that nobody cancels.
pub(super) static RUN: AtomicBool = AtomicBool::new(false);

/// One modifier with its families.
#[derive(Debug, Clone)]
pub(super) struct TestAffix {
    pub(super) kind: AffixType,
    pub(super) families: Vec<String>,
    pub(super) level: u16,
    pub(super) weights: Vec<(String, u32)>,
    pub(super) tags: Vec<String>,
    pub(super) adds: Vec<String>,
    pub(super) lines: Vec<String>,
}

/// A modifier of one family that every item can roll.
pub(super) fn affix(kind: AffixType, family: &str, weight: u32) -> TestAffix {
    TestAffix {
        kind,
        families: vec![family.to_owned()],
        level: 1,
        weights: vec![("default".to_owned(), weight)],
        tags: Vec::new(),
        adds: Vec::new(),
        lines: Vec::new(),
    }
}

/// A game with the prefixes A, B, C, and D, all with the same weight.
pub(super) fn four_prefixes() -> Result<Crafting, Box<dyn std::error::Error>> {
    game(&["A", "B", "C", "D"].map(|family| affix(AffixType::Prefix, family, 1)))
}

/// A game with one ring, whose modifiers have the ids 0, 1, 2, ...
pub(super) fn game(affixes: &[TestAffix]) -> Result<Crafting, Box<dyn std::error::Error>> {
    let mut data = rules(Game::Poe1, &[]);
    let mut defs = Vec::new();
    for (at, affix) in affixes.iter().enumerate() {
        let id = format!("Mod{at}");
        let facts = CraftMod {
            families: affix.families.clone(),
            adds_tags: affix.adds.clone(),
        };
        data.mods.insert(id.clone(), facts);
        defs.push(ItemAffixDef {
            id,
            affix_type: affix.kind,
            source: AffixSource::Explicit,
            affix_name: String::new(),
            lines: affix.lines.clone(),
            level: affix.level,
            group: affix.families.join(" "),
            mod_tags: affix.tags.clone(),
            stat_order: Vec::new(),
            weight_keys: affix.weights.iter().map(|(tag, _)| tag.clone()).collect(),
            weight_vals: affix.weights.iter().map(|&(_, weight)| weight).collect(),
            weight_multiplier_keys: Vec::new(),
            weight_multiplier_vals: Vec::new(),
            allowed_types: Vec::new(),
        });
    }
    let types = from_value(pob_fixtures::item_types("poe1"))?;
    Ok(Crafting::new(data, &[ring()?], &types, &defs)?)
}

pub(super) fn rare(mods: Vec<ItemMod>) -> CraftItem {
    CraftItem {
        rarity: Rarity::Rare,
        mods,
        ..CraftItem::new(0, 86)
    }
}

pub(super) const fn rolled(affix: u32, slot: Slot) -> ItemMod {
    ItemMod::Known {
        affix: AffixId(affix),
        slot,
        kind: ModKind::Rolled,
        fractured: false,
    }
}

pub(super) fn explicit() -> PoolRule {
    PoolRule::of(&[AffixSource::Explicit])
}

pub(super) fn add(count: u8) -> Step {
    Step::Roll {
        count: RollCount::Add(count),
        rule: explicit(),
    }
}

/// Removes the modifiers and rolls new ones until the item has one of the counts.
pub(super) fn reforge(rarity: Rarity, counts: CountChances, rule: PoolRule) -> Vec<Step> {
    vec![
        Step::Clear(ModFilter::default()),
        Step::SetRarity(rarity),
        Step::Roll {
            count: RollCount::Total(counts),
            rule,
        },
    ]
}

/// A target that needs one modifier of each group.
pub(super) fn all_of(groups: &[&[u32]]) -> Target {
    let need = |ids: &&[u32]| Requirement(ids.iter().map(|&id| AffixId(id)).collect());
    Target::all(groups.iter().map(need).collect())
}

/// The exact chance. Fails when the exact way gives up.
pub(super) fn exact(
    crafting: &Crafting,
    item: &CraftItem,
    steps: &[Step],
    target: &Target,
) -> Result<f64, String> {
    crafting
        .exact_odds(item, steps, target, &RUN)
        .map_err(|stop: Stop| format!("no exact chance: {stop:?}"))
}

pub(super) fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12,
        "{actual} is not {expected}"
    );
}

/// The number of `items` random items that `hit` accepts.
pub(super) fn count_hits(
    crafting: &Crafting,
    (item, steps, target): (&CraftItem, &[Step], &Target),
    items: u32,
    mut hit: impl FnMut(&CraftItem),
) {
    let mut sampler = Sampler::new(crafting, 77);
    for _ in 0..items {
        let mut item = item.clone();
        sampler.apply(&mut item, steps, &|item, shown| target.choose(item, shown));
        hit(&item);
    }
}

/// Fails when a share of random items is more than `limit` standard errors from `chance`.
pub(super) fn assert_share(hits: u32, items: u32, chance: f64, limit: f64, case: &str) {
    let items = f64::from(items);
    let share = f64::from(hits) / items;
    let error = (chance * (1.0 - chance)).max(0.0).sqrt() / items.sqrt();
    // A chance near 0 or 1 gives whole hits, not a normal distribution.
    let tolerance = limit.mul_add(error, limit / items);
    assert!(
        (share - chance).abs() <= tolerance,
        "{case}: the share {share} is not {chance}"
    );
    assert!(chance > 0.0 || hits == 0, "{case}: a hit without a chance");
}

/// One of `values`, or `None` when it is empty.
pub(super) fn one_of<T: Copy>(rng: &mut Rng, values: &[T]) -> Option<T> {
    values.get(rng.below(values.len())).copied()
}
