//! Reforges with a guaranteed modifier or other weights.

use super::fixtures::{
    Checked, Small, TestResult, fractured, gloves, has, influenced, with_implicits,
};
use crate::item::{CraftItem, Influence, Rarity};
use crate::method::NotUsable;
use crate::poe1::Method;

fn essence(id: &str) -> Method {
    Method::Essence(id.to_owned())
}

fn fossils(small: &Small, ids: &[&str]) -> Checked<Method> {
    let ids = ids.iter().map(|&id| id.to_owned()).collect();
    let rare = gloves(Rarity::Rare, &[]);
    Ok(Method::fossils(&small.crafting, &rare, ids).ok_or("no resonator")?)
}

#[test]
fn essences_guarantee_a_modifier() -> TestResult {
    let small = Small::with_count(2)?;
    let normal = gloves(Rarity::Normal, &[]);
    // After Fire: prefixes 400, Cold 1 100 (Cold 2 is above the limit), Speed 150, Cast 50.
    small.assert_chance(&normal, &essence("Whispering"), 200.0 / 700.0, |result| {
        assert!(has(result, "Fire1") && !has(result, "Cold2"));
        has(result, "Phys")
    })?;
    let rare = gloves(Rarity::Rare, &["Life", "Speed"]);
    small.assert_chance(&rare, &essence("Deafening"), 200.0 / 800.0, |result| {
        assert!(has(result, "Fire2"));
        has(result, "Phys")
    })
}

#[test]
fn essences_name_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let rare = gloves(Rarity::Rare, &["Fire1"]);
    let locked = fractured(rare.clone(), "Fire1");
    let jewel = CraftItem::new(1, 100);
    for (item, id, reason) in [
        (&rare, "Whispering", NotUsable::Rarity),
        (&locked, "Deafening", NotUsable::TakenFamily),
        (&jewel, "Deafening", NotUsable::ItemClass),
    ] {
        assert_eq!(small.blocked(item, &essence(id)), Some(reason), "{id}");
    }
    Ok(())
}

#[test]
fn fossils_multiply_the_weights() -> TestResult {
    let small = Small::with_count(1)?;
    let rare = gloves(Rarity::Rare, &["Life"]);
    let fire = |item: &CraftItem| {
        assert!(!has(item, "Cold1") && !has(item, "Cold2"));
        has(item, "Fire1") || has(item, "Fire2")
    };
    let scorched = fossils(&small, &["Scorched"])?;
    small.assert_chance(&rare, &scorched, 2000.0 / 2600.0, fire)?;
    // Attack x10 and physical x10 on Phys, attack x10 on Speed, and caster x0.15 on Cast.
    let both = fossils(&small, &["Serrated", "Jagged"])?;
    let total = 20_000.0 + 200.0 + 400.0 + 1500.0 + 7.5;
    small.assert_chance(&rare, &both, 20_000.0 / total, |item| has(item, "Phys"))
}

#[test]
fn fossils_add_modifiers() -> TestResult {
    let small = Small::with_count(1)?;
    let rare = gloves(Rarity::Rare, &["Life"]);
    for (id, chance, added) in [
        ("Faceted", 0.8, "DelveGem"),
        ("Hollow", 1.0, "DelveSocket"),
        ("Glyphic", 0.3, "Rage:EssenceRage"),
    ] {
        let method = fossils(&small, &[id])?;
        small.assert_chance(&rare, &method, chance, |item| has(item, added))?;
    }
    let fractures = fossils(&small, &["Fractured"])?;
    small.assert_chance(&rare, &fractures, 1.0, |item| {
        item.mods.iter().all(|own| own.is_fractured())
    })?;
    let corrupts = fossils(&small, &["Bloodstained"])?;
    let eldritch = with_implicits(rare, &["ExarchA6"]);
    small.assert_chance(&eldritch, &corrupts, 0.25, |item| {
        assert!(item.corrupted && item.implicits.len() == 1);
        has(item, "VaalA")
    })
}

#[test]
fn fossils_name_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let rare = gloves(Rarity::Rare, &["Life"]);
    let normal = gloves(Rarity::Normal, &[]);
    let shaper = influenced(rare.clone(), Influence::Shaper);
    for (item, ids, reason) in [
        (&normal, &["Scorched"][..], NotUsable::Rarity),
        (&rare, &["Scorched", "Frigid"], NotUsable::Contradiction),
        (&rare, &["Scorched", "Scorched"], NotUsable::Contradiction),
        (&rare, &["Sanctified"], NotUsable::UnknownChances),
        (&rare, &["Contract"], NotUsable::ItemClass),
        (&CraftItem::new(1, 100), &["Hollow"], NotUsable::ItemClass),
        (&shaper, &["Fractured"], NotUsable::Influenced),
    ] {
        let method = fossils(&small, ids)?;
        assert_eq!(small.blocked(item, &method), Some(reason), "{ids:?}");
    }
    let half_empty = Method::Fossils {
        resonator: "Two".to_owned(),
        fossils: vec!["Scorched".to_owned()],
    };
    assert_eq!(
        small.blocked(&rare, &half_empty),
        Some(NotUsable::Contradiction)
    );
    Ok(())
}
