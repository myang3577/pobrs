//! The method list, the costs, and random sequences of methods.

use super::fixtures::{CHARM, RING, RUBY, TestResult, crafting, currency, essence_of, item, steps};
use crate::item::{CraftItem, Rarity};
use crate::method::{Method, NotUsable, Rules};
use crate::poe2;
use crate::sampler::Sampler;

#[test]
fn the_list_has_the_methods_of_the_class() -> TestResult {
    let game = crafting()?;
    let names = |item: &CraftItem| -> Vec<String> {
        let methods = game.methods(item);
        methods.into_iter().map(|info| info.name).collect()
    };
    let ring = names(&item(&game, RING, Rarity::Rare, &["Fire"]));
    assert!(ring.iter().any(|name| name == "Bone"));
    assert!(ring.iter().any(|name| name == "EssenceStrong"));
    assert!(
        !ring
            .iter()
            .any(|name| name == "Divine" || name == "EmotionOne")
    );
    let ruby = names(&item(&game, RUBY, Rarity::Rare, &[]));
    assert!(ruby.iter().any(|name| name == "EmotionOne"));
    assert!(
        !ruby
            .iter()
            .any(|name| name == "Bone" || name == "EssenceStrong")
    );
    let charm = names(&item(&game, CHARM, Rarity::Normal, &[]));
    assert!(!charm.iter().any(|name| name == "Exalt"));
    Ok(())
}

#[test]
fn omens_must_fit_the_method_and_each_other() -> TestResult {
    let game = crafting()?;
    let rare = item(&game, RING, Rarity::Rare, &["Fire", "Cold"]);
    let blocked = |omens: &[&str]| steps(&game, &rare, &currency("Exalt", omens)).err();
    let both_sides = blocked(&["OmenOnExaltAddPrefixes", "OmenOnExaltAddSuffixes"]);
    assert_eq!(both_sides, Some(NotUsable::Contradiction));
    let twice = blocked(&["OmenOnExaltAddTwoMods", "OmenOnExaltAddTwoMods"]);
    assert_eq!(twice, Some(NotUsable::Contradiction));
    assert_eq!(
        blocked(&["OmenOnChaosPrefix"]),
        Some(NotUsable::Contradiction)
    );
    assert_eq!(blocked(&["NoSuchOmen"]), Some(NotUsable::Unknown));
    let quality = blocked(&["OmenOnExaltConsumeQuality"]);
    assert_eq!(quality, Some(NotUsable::UnknownChances));
    let possible = |method: &poe2::Method| method.possible_omens(&game).len();
    assert_eq!(possible(&currency("Exalt", &[])), 4);
    assert_eq!(possible(&currency("Augment", &[])), 0);
    assert_eq!(possible(&essence_of("EssenceLesser", &[])), 0);
    assert_eq!(possible(&essence_of("EssenceStrong", &[])), 2);
    Ok(())
}

#[test]
fn a_method_costs_its_item_and_omens() -> TestResult {
    let game = crafting()?;
    let method = currency("Exalt", &["OmenOnExaltAddTwoMods"]);
    let cost = method.cost(&game);
    let ids: Vec<&str> = cost.iter().map(|cost| cost.base_id.as_str()).collect();
    assert_eq!(ids, ["Exalt", "OmenOnExaltAddTwoMods"]);
    assert!(cost.iter().all(|cost| cost.count == 1));
    let json = serde_json::to_string(&Method::Poe2(method.clone()))?;
    assert_eq!(serde_json::from_str::<Method>(&json)?, Method::Poe2(method));
    Ok(())
}

/// `method` with up to two random omens that can change it.
fn with_random_omens(
    game: &crate::Crafting,
    sampler: &mut Sampler<'_>,
    mut method: poe2::Method,
) -> poe2::Method {
    let possible = method.possible_omens(game);
    let picked: Vec<String> = (0..sampler.rng().below(3))
        .filter(|_| !possible.is_empty())
        .map(|_| {
            possible[sampler.rng().below(possible.len())]
                .base_id
                .clone()
        })
        .collect();
    match &mut method {
        poe2::Method::Currency { omens, .. }
        | poe2::Method::Essence { omens, .. }
        | poe2::Method::Bone { omens, .. } => *omens = picked,
        poe2::Method::Emotion { .. } => {}
    }
    method
}

#[test]
fn random_methods_never_make_an_invalid_item() -> TestResult {
    let game = crafting()?;
    let mut sampler = Sampler::new(&game, 23);
    let mut used = std::collections::BTreeSet::new();
    for walk in 0..600 {
        let mut item = CraftItem::new(walk % 5, 100);
        for _ in 0..12 {
            let usable: Vec<poe2::Method> = game
                .methods(&item)
                .into_iter()
                .filter(|info| info.blocked.is_none())
                .filter_map(|info| match info.method {
                    Method::Poe2(method) => Some(method),
                    Method::Poe1(_) => None,
                })
                .collect();
            if usable.is_empty() {
                break;
            }
            let method = usable[sampler.rng().below(usable.len())].clone();
            let method = with_random_omens(&game, &mut sampler, method);
            let before = item.clone();
            let Ok(steps) = steps(&game, &item, &method) else {
                continue;
            };
            sampler.apply(&mut item, &steps, &|_, _| 0);
            assert!(game.is_valid(&item), "{method:?} on {before:?}: {item:?}");
            used.insert(method.base_id().to_owned());
        }
    }
    // Every usable method of the game is in some walk.
    assert!(used.len() >= 19, "{used:?}");
    Ok(())
}
