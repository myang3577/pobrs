//! The sampler gives the chances that the weights say, and never an invalid item.

use pob_data_gen::game_data::AffixSource;

use super::fixtures::{crafting, id_of};
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::pool::{PoolRule, Slot};
use crate::sampler::Sampler;
use crate::step::{CountChances, ModFilter, RollCount, Step};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ITEMS: u32 = 100_000;

fn roll(count: RollCount) -> Step {
    Step::Roll {
        count,
        rule: PoolRule::of(&[AffixSource::Explicit]),
    }
}

fn reforge(rarity: Rarity, counts: CountChances) -> Vec<Step> {
    vec![
        Step::Clear(ModFilter::default()),
        Step::SetRarity(rarity),
        roll(RollCount::Total(counts)),
    ]
}

/// The share of sampled items that `hit` accepts. Every item must be valid.
fn share(
    steps: &[Step],
    hit: impl Fn(&CraftItem) -> bool,
) -> Result<f64, Box<dyn std::error::Error>> {
    let crafting = crafting()?;
    let mut sampler = Sampler::new(&crafting, 11);
    let mut hits = 0;
    for _ in 0..ITEMS {
        let mut item = CraftItem::new(0, 100);
        sampler.apply(&mut item, steps, &|_, _| 0);
        assert!(crafting.is_valid(&item), "{item:?}");
        hits += u32::from(hit(&item));
    }
    Ok(f64::from(hits) / f64::from(ITEMS))
}

/// Fails when a share is more than 5 standard errors from `chance`.
fn assert_share(share: f64, chance: f64) {
    let error = (chance * (1.0 - chance) / f64::from(ITEMS)).sqrt();
    assert!(
        (share - chance).abs() <= 5.0 * error,
        "{share} is not {chance}"
    );
}

fn has(item: &CraftItem, id: &str) -> bool {
    item.affixes().any(|affix| affix == id_of(id))
}

#[test]
fn one_roll_follows_the_weights() -> TestResult {
    let steps = reforge(Rarity::Magic, CountChances::exactly(1));
    assert_share(share(&steps, |item| has(item, "Fire"))?, 400.0 / 2500.0);
    Ok(())
}

#[test]
fn a_second_roll_uses_the_weights_that_are_left() -> TestResult {
    let steps = reforge(Rarity::Magic, CountChances::exactly(2));
    // Fire first, or a suffix first and then Fire among the prefixes.
    let chance = 400.0 / 2500.0 + 1500.0 / 2500.0 * (400.0 / 1000.0);
    assert_share(share(&steps, |item| has(item, "Fire"))?, chance);
    // Speed excludes Caster, but a magic item has only one suffix, so both have the same chance.
    let suffix = 500.0 / 2500.0 + 1000.0 / 2500.0 * (500.0 / 1500.0);
    assert_share(share(&steps, |item| has(item, "Caster"))?, suffix);
    Ok(())
}

#[test]
fn counts_follow_their_chances() -> TestResult {
    let steps = reforge(Rarity::Rare, CountChances(vec![(3, 3), (4, 1)]));
    assert_share(share(&steps, |item| item.mods.len() == 4)?, 0.25);
    Ok(())
}

#[test]
fn removals_have_equal_chances_and_keep_fractured_modifiers() -> TestResult {
    let known = |id: &str, slot, fractured| ItemMod::Known {
        affix: id_of(id),
        slot,
        kind: ModKind::Rolled,
        fractured,
    };
    let crafting = crafting()?;
    let mut sampler = Sampler::new(&crafting, 3);
    let start = CraftItem {
        rarity: Rarity::Rare,
        mods: vec![
            known("Life2", Slot::Prefix, true),
            known("Mana", Slot::Prefix, false),
            known("Fire", Slot::Prefix, false),
            known("Cold", Slot::Suffix, false),
        ],
        ..CraftItem::new(0, 100)
    };
    let remove = |filter, lowest_level| {
        vec![Step::Remove {
            count: 1,
            filter,
            lowest_level,
        }]
    };
    let mut removed_mana = 0;
    for _ in 0..ITEMS {
        let mut item = start.clone();
        sampler.apply(&mut item, &remove(ModFilter::default(), false), &|_, _| 0);
        assert!(has(&item, "Life2"));
        removed_mana += u32::from(!has(&item, "Mana"));
    }
    assert_share(f64::from(removed_mana) / f64::from(ITEMS), 1.0 / 3.0);
    let mut item = start;
    sampler.apply(
        &mut item,
        &remove(ModFilter::side(Slot::Suffix), false),
        &|_, _| 0,
    );
    assert!(!has(&item, "Cold"));
    sampler.apply(&mut item, &[Step::Clear(ModFilter::default())], &|_, _| 0);
    assert_eq!(item.mods.len(), 1);
    Ok(())
}

#[test]
fn a_reveal_offers_different_families_of_its_side() -> TestResult {
    let crafting = crafting()?;
    let mut sampler = Sampler::new(&crafting, 5);
    let rule = PoolRule::of(&[AffixSource::Explicit]);
    for _ in 0..1000 {
        let mut item = CraftItem {
            rarity: Rarity::Rare,
            ..CraftItem::new(0, 100)
        };
        let hide = [Step::AddUnrevealed {
            count: RollCount::Add(1),
            slot: Some(Slot::Prefix),
        }];
        sampler.apply(&mut item, &hide, &|_, _| 0);
        let shown = sampler.reveal_options(&item, 3, &[], &rule);
        assert_eq!(shown.len(), 3);
        let families: std::collections::BTreeSet<_> = shown
            .iter()
            .flat_map(|affix| crafting.affix(*affix).families.clone())
            .collect();
        assert_eq!(families.len(), 3);
        let step = Step::Reveal {
            options: 3,
            guaranteed: Vec::new(),
            rerolls: 0,
            rule: rule.clone(),
            kind: ModKind::Rolled,
        };
        sampler.apply(&mut item, &[step], &|_, shown| shown.len() - 1);
        assert_eq!(item.affixes().count(), 1);
    }
    Ok(())
}

#[test]
fn a_reveal_offers_a_guaranteed_modifier_and_new_options() -> TestResult {
    let crafting = crafting()?;
    let mut sampler = Sampler::new(&crafting, 7);
    let fire = crafting.tag("fire").ok_or("no tag")?;
    let hidden = CraftItem {
        rarity: Rarity::Rare,
        mods: vec![ItemMod::Unrevealed { slot: Slot::Prefix }],
        ..CraftItem::new(0, 100)
    };
    let mut share_of_fire = |guaranteed: Vec<_>, rerolls| {
        let step = [Step::Reveal {
            options: 1,
            guaranteed,
            rerolls,
            rule: PoolRule::of(&[AffixSource::Explicit]),
            kind: ModKind::Desecrated,
        }];
        let choose = |_: &CraftItem, shown: &[_]| {
            shown
                .iter()
                .position(|affix| *affix == id_of("Fire"))
                .unwrap_or(0)
        };
        let mut hits = 0;
        for _ in 0..ITEMS {
            let mut item = hidden.clone();
            sampler.apply(&mut item, &step, &choose);
            hits += u32::from(has(&item, "Fire"));
        }
        f64::from(hits) / f64::from(ITEMS)
    };
    assert_share(share_of_fire(Vec::new(), 0), 0.4);
    assert_share(share_of_fire(Vec::new(), 1), 0.4 + 0.6 * 0.4);
    assert_share(share_of_fire(vec![fire], 0), 1.0);
    Ok(())
}

#[test]
fn the_same_seed_gives_the_same_items() -> TestResult {
    let crafting = crafting()?;
    let steps = reforge(Rarity::Rare, crafting.equal_assumptions().rare_mods);
    let run = || {
        let mut sampler = Sampler::new(&crafting, 42);
        (0..50)
            .map(|_| {
                let mut item = CraftItem::new(0, 100);
                sampler.apply(&mut item, &steps, &|_, _| 0);
                item
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
    Ok(())
}

#[test]
fn an_item_has_an_implicit_modifier_once() {
    let mut item = CraftItem::new(0, 100);
    item.add_implicit(id_of("Life1"));
    item.add_implicit(id_of("Life1"));
    assert_eq!(item.implicits, [id_of("Life1")]);
}
