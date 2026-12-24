//! The exact way against random items, for bases and weights of both games.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_data_gen::crafting::{CraftMod, mod_id};
use pob_data_gen::game_data::AffixSource;

use super::fixtures::{TestResult, add, assert_share, count_hits, exact, explicit, reforge};
use crate::Crafting;
use crate::item::{CraftItem, Influence, Rarity};
use crate::pool::{PoolEntry, PoolRule};
use crate::step::{CountChances, ModFilter, Step};
use crate::target::{Requirement, Target};
use crate::tests::fixtures::rules;

const ITEMS: u32 = 15_000;

/// The shipped modifiers. Each tier group stands for a family.
fn shipped(game: Game) -> Result<Crafting, Box<dyn std::error::Error>> {
    let bundle = pob_fixtures::shipped_bundle(game)?;
    let mut data = rules(game, &[]);
    data.mods = bundle
        .item_affixes
        .iter()
        .map(|affix| {
            let facts = CraftMod {
                families: vec![affix.group.clone()],
                adds_tags: Vec::new(),
            };
            (mod_id(&affix.id).to_owned(), facts)
        })
        .collect::<BTreeMap<_, _>>();
    let affixes = &bundle.item_affixes;
    Ok(Crafting::new(
        data,
        &bundle.bases,
        &bundle.item_types,
        affixes,
    )?)
}

fn item(game: Game, name: &str) -> Result<CraftItem, Box<dyn std::error::Error>> {
    let bundle = pob_fixtures::shipped_bundle(game)?;
    let at = bundle.bases.iter().position(|base| base.name == name);
    Ok(CraftItem::new(u32::try_from(at.ok_or("no base")?)?, 86))
}

/// The tiers of a prefix and of a suffix of the pool.
fn prefix_and_suffix(crafting: &Crafting, item: &CraftItem, rule: &PoolRule) -> Target {
    let pool = crafting.build_pool(item, rule);
    let all: Vec<_> = pool.entries().map(|entry| entry.affix).collect();
    let middle = |side: &[PoolEntry]| side.get(side.len() / 2).map(|entry| entry.affix);
    let required: Vec<Requirement> = crate::pool::Slot::ALL
        .into_iter()
        .filter_map(|slot| middle(pool.side(slot)))
        .map(|affix| crafting.tiers_from(affix, &all))
        .collect();
    Target::all(required)
}

fn check(crafting: &Crafting, item: &CraftItem, rule: &PoolRule, name: &str) -> TestResult {
    let one_new = [
        reforge(Rarity::Rare, CountChances::equal(4, 6), rule.clone()),
        vec![
            Step::Remove {
                count: 1,
                filter: ModFilter::default(),
                lowest_level: false,
            },
            Step::Roll {
                count: crate::step::RollCount::Add(1),
                rule: rule.clone(),
            },
        ],
    ];
    let both = prefix_and_suffix(crafting, item, rule);
    assert_eq!(both.required.len(), 2, "{name}");
    let any = Target {
        min_required: 1,
        ..both.clone()
    };
    let mut start = item.clone();
    for steps in one_new {
        for target in [&both, &any] {
            let chance = exact(crafting, &start, &steps, target)?;
            let mut hits = 0;
            count_hits(crafting, (&start, &steps, target), ITEMS, |item| {
                hits += u32::from(target.met(item));
            });
            assert_share(hits, ITEMS, chance, 4.0, name);
        }
        // The second method starts from a rare item.
        crate::sampler::Sampler::new(crafting, 9).apply(&mut start, &steps, &|_, _| 0);
    }
    Ok(())
}

#[test]
fn poe1_bases() -> TestResult {
    let crafting = shipped(Game::Poe1)?;
    for name in ["Ruby Ring", "Vaal Regalia", "Titan Gauntlets"] {
        let mut item = item(Game::Poe1, name)?;
        check(&crafting, &item, &explicit(), name)?;
        item.add_influence(Influence::Shaper);
        check(&crafting, &item, &explicit(), name)?;
    }
    let jewel = PoolRule::of(&[AffixSource::Jewel]);
    check(
        &crafting,
        &item(Game::Poe1, "Cobalt Jewel")?,
        &jewel,
        "Cobalt Jewel",
    )
}

#[test]
fn poe2_bases() -> TestResult {
    let crafting = shipped(Game::Poe2)?;
    for name in ["Ruby Ring", "Solar Amulet"] {
        check(&crafting, &item(Game::Poe2, name)?, &explicit(), name)?;
    }
    // Every weight is 1, so a modifier has the share of its tiers.
    let mut ring = item(Game::Poe2, "Ruby Ring")?;
    ring.rarity = Rarity::Rare;
    let pool = crafting.pool(&ring, &explicit());
    let Some(first) = pool.first() else {
        return Err("no pool".into());
    };
    let target = Target::all(vec![Requirement(vec![first.entry.affix])]);
    let chance = exact(&crafting, &ring, &[add(1)], &target)?;
    assert!((chance - first.chance).abs() < 1e-12);
    Ok(())
}
