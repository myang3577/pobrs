//! Rules in the implicit text of the committed bases, and the client names that rules read.

use pob_data_gen::game_data::AffixSource;

use super::client_data::crafting;
use super::fixtures::TestResult;
use crate::Crafting;
use crate::item::{CraftItem, Rarity};
use crate::method::{NotUsable, Rules};
use crate::poe1::Method;
use crate::poe1::essence::CORRUPTED;
use crate::poe1::protection::{COUNT_LOCKS, EXCLUDED, LOCKS, MORE_CRAFTED, TWO};
use crate::pool::Slot;
use crate::sampler::Sampler;

/// A rare item of the base `name` without modifiers.
fn rare(crafting: &Crafting, name: &str) -> Result<CraftItem, String> {
    let index = (0..)
        .map_while(|index| crafting.base(index).map(|base| (index, base)))
        .find(|(_, base)| base.def.name == name)
        .map(|(index, _)| index)
        .ok_or_else(|| format!("no {name}"))?;
    Ok(CraftItem {
        rarity: Rarity::Rare,
        ..CraftItem::new(index, 84)
    })
}

fn currency(crafting: &Crafting, name: &str) -> Result<Method, String> {
    let mut currencies = crafting.data().currencies.iter();
    let def = currencies.find(|def| def.name == name);
    Ok(Method::Currency(
        def.ok_or_else(|| format!("no {name}"))?.base_id.clone(),
    ))
}

#[test]
fn fixed_implicit_modifiers_take_no_corrupted_one() -> TestResult {
    let crafting = crafting()?;
    let assumptions = crafting.equal_assumptions();
    let fossil = crafting
        .data()
        .fossils
        .iter()
        .find(|def| def.name == "Bloodstained Fossil")
        .ok_or("no fossil")?;
    for (base, expected) in [
        ("Cogwork Ring", Some(NotUsable::ItemClass)),
        ("Ruby Ring", None),
    ] {
        let item = rare(crafting, base)?;
        let vaal = currency(crafting, "Vaal Orb")?;
        let fossils = Method::fossils(crafting, &item, vec![fossil.base_id.clone()]);
        for method in [vaal, fossils.ok_or("no resonator")?] {
            let blocked = method.steps(crafting, &item, &assumptions).err();
            assert_eq!(blocked, expected, "{base} {method:?}");
        }
    }
    Ok(())
}

#[test]
fn a_base_without_prefixes_rolls_only_suffixes() -> TestResult {
    let crafting = crafting()?;
    let assumptions = crafting.equal_assumptions();
    // "-3 Prefix Modifiers allowed" and "+3 Suffix Modifiers allowed".
    let item = rare(crafting, "Ratcheting Ring")?;
    let chaos = currency(crafting, "Chaos Orb")?;
    let steps = chaos
        .steps(crafting, &item, &assumptions)
        .map_err(|reason| reason.to_string())?;
    let mut sampler = Sampler::new(crafting, 5);
    for _ in 0..200 {
        let mut result = item.clone();
        sampler.apply(&mut result, &steps, &|_, _| 0);
        assert_eq!(result.count(Slot::Prefix), 0, "{result:?}");
        assert!((4..=6).contains(&result.count(Slot::Suffix)), "{result:?}");
    }
    Ok(())
}

#[test]
fn the_client_has_the_names_that_rules_read() -> TestResult {
    let crafting = crafting()?;
    let locks = LOCKS.iter().chain(&COUNT_LOCKS).map(|(group, _)| *group);
    let excluded = EXCLUDED.iter().map(|(group, _)| *group);
    for group in locks.chain(excluded).chain([MORE_CRAFTED]) {
        let mut bench = crafting.affixes_of(AffixSource::Master).iter();
        let found = bench.any(|&id| crafting.group_name(crafting.affix(id).group) == group);
        assert!(found, "{group}");
    }
    for (_, tag) in EXCLUDED {
        assert!(crafting.tag(tag).is_some(), "{tag}");
    }
    let data = crafting.data();
    assert!(data.bench.iter().any(|def| def.mod_id.contains(TWO)));
    for id in CORRUPTED {
        let found = data.essences.iter().any(|def| def.base_id.ends_with(id));
        assert!(found, "{id}");
    }
    Ok(())
}
