//! The exact odds of every method agree with random items, on the committed data of both games.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;

use pob_core::Game;
use pob_data_gen::crafting::CraftingData;
use pob_fixtures::{shipped_bundle, workspace_data_dir};

use crate::Crafting;
use crate::item::CraftItem;
use crate::method::MethodInfo;
use crate::odds::Basis;
use crate::pool::AffixId;
use crate::sampler::Sampler;
use crate::step::Step;
use crate::target::{Requirement, Target};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ITEMS: u32 = 1_000;
static RUN: AtomicBool = AtomicBool::new(false);

fn shipped(game: Game) -> Result<Crafting, Box<dyn std::error::Error>> {
    let bundle = shipped_bundle(game)?;
    Ok(Crafting::new(
        CraftingData::from_data_dir(&workspace_data_dir(), game)?,
        &bundle.bases,
        &bundle.item_types,
        &bundle.item_affixes,
    )?)
}

/// `base` as a normal item, and the items after one use of each currency from there on, one for
/// each rarity and number of modifiers.
fn items(crafting: &Crafting, base: &str) -> Vec<CraftItem> {
    let bases = (0..).map_while(|index| crafting.base(index).map(|own| (index, own)));
    let assumptions = crafting.equal_assumptions();
    let mut sampler = Sampler::new(crafting, 17);
    let mut found = BTreeMap::new();
    let mut new: Vec<CraftItem> = bases
        .filter(|(_, own)| own.def.name == base)
        .map(|(index, _)| CraftItem::new(index, 84))
        .take(1)
        .collect();
    while let Some(item) = new.pop() {
        for info in usable(crafting, &item) {
            let Ok(steps) = crafting.steps(&item, &info.method, &assumptions) else {
                continue;
            };
            let mut next = item.clone();
            sampler.apply(&mut next, &steps, &|_, _| 0);
            if next.corrupted {
                continue;
            }
            let key = (next.rarity, next.mods.len());
            if let Entry::Vacant(place) = found.entry(key) {
                place.insert(next.clone());
                new.push(next);
            }
        }
        found.entry((item.rarity, item.mods.len())).or_insert(item);
    }
    found.into_values().collect()
}

fn usable(crafting: &Crafting, item: &CraftItem) -> Vec<MethodInfo> {
    let mut methods = crafting.methods(item);
    methods.retain(|info| info.blocked.is_none());
    methods
}

/// Compares the chance of the modifier in the middle of the list of `steps`, and of a pair with it.
fn check(crafting: &Crafting, item: &CraftItem, steps: &[Step], name: &str) -> TestResult {
    let mut list = crafting
        .chance_by_affix(item, steps, &RUN)
        .ok_or("cancelled")?;
    list.sort_by(|(_, one), (_, two)| two.chance.total_cmp(&one.chance));
    let picks: Vec<AffixId> = [list.len() / 8, list.len() / 2]
        .iter()
        .filter_map(|&at| list.get(at).map(|(affix, _)| *affix))
        .collect();
    let target = Target {
        min_required: 1,
        ..Target::all(picks.iter().map(|&pick| Requirement(vec![pick])).collect())
    };
    let odds = crafting
        .odds(item, steps, &target, &RUN)
        .ok_or("cancelled")?;
    if odds.basis != Basis::Exact {
        return Ok(());
    }
    let mut sampler = Sampler::new(crafting, 23);
    let mut hits = 0;
    for _ in 0..ITEMS {
        let mut result = item.clone();
        sampler.apply(&mut result, steps, &|item, shown| {
            target.choose(item, shown)
        });
        assert!(crafting.is_valid(&result), "{name}: {result:?}");
        hits += u32::from(target.met(&result));
    }
    let share = f64::from(hits) / f64::from(ITEMS);
    let error = (odds.chance * (1.0 - odds.chance) / f64::from(ITEMS)).sqrt();
    // The share of a small chance moves in steps of one item.
    let allowed = 5.0 * error + 2.0 / f64::from(ITEMS);
    assert!(
        (share - odds.chance).abs() <= allowed,
        "{name}: {share} is not {} on {item:?}",
        odds.chance
    );
    Ok(())
}

fn every_method_agrees(game: Game, bases: &[&str], fewest: usize) -> TestResult {
    let crafting = shipped(game)?;
    let assumptions = crafting.equal_assumptions();
    let mut names = BTreeSet::new();
    for base in bases {
        // One item for each method keeps the test short.
        let mut done = BTreeSet::new();
        for item in items(&crafting, base) {
            for info in usable(&crafting, &item) {
                if !done.insert(info.name.clone()) {
                    continue;
                }
                let steps = crafting
                    .steps(&item, &info.method, &assumptions)
                    .map_err(|reason| format!("{}: {reason}", info.name))?;
                check(&crafting, &item, &steps, &info.name)?;
                names.insert(info.name);
            }
        }
    }
    assert!(names.len() >= fewest, "only {} methods", names.len());
    Ok(())
}

#[test]
fn poe1_methods_agree_with_random_items() -> TestResult {
    every_method_agrees(Game::Poe1, &["Vaal Regalia", "Ratcheting Ring"], 150)
}

#[test]
fn poe2_methods_agree_with_random_items() -> TestResult {
    every_method_agrees(Game::Poe2, &["Vile Robe", "Ruby", "Dusk Ring"], 60)
}
