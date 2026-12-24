//! Orbs and their omens.

use super::fixtures::{
    CHARM, HELMET, RING, RUBY, TestResult, assert_adds, assert_chance, crafting, currency, has,
    item, steps,
};
use crate::item::{ItemMod, ModKind, Rarity};
use crate::method::NotUsable;
use crate::pool::Slot;

#[test]
fn transmutation_and_augmentation_add_one_modifier() -> TestResult {
    let game = crafting()?;
    let normal = item(&game, RING, Rarity::Normal, &[]);
    assert_adds(
        &game,
        &normal,
        &currency("Transmute", &[]),
        "Fire",
        1.0 / 8.0,
    )?;
    // Life loses the tier below level 44. The other six types have only lower tiers and keep them.
    let greater = currency("Transmute2", &[]);
    assert_adds(&game, &normal, &greater, "Life1", 0.0)?;
    assert_adds(&game, &normal, &greater, "Life2", 1.0 / 7.0)?;
    let mut low = normal.clone();
    low.item_level = 43;
    assert_eq!(steps(&game, &low, &greater), Err(NotUsable::ItemLevel));
    let magic = item(&game, RING, Rarity::Magic, &["Fire"]);
    assert_adds(&game, &magic, &currency("Augment", &[]), "Cold", 0.25)?;
    let full = item(&game, RING, Rarity::Magic, &["Fire", "Cold"]);
    let augment = steps(&game, &full, &currency("Augment", &[]));
    assert_eq!(augment, Err(NotUsable::NoOpenSlot));
    let transmute = steps(&game, &full, &currency("Transmute", &[]));
    assert_eq!(transmute, Err(NotUsable::Rarity));
    Ok(())
}

#[test]
fn a_regal_orb_keeps_the_modifiers_and_adds_one() -> TestResult {
    let game = crafting()?;
    let magic = item(&game, RING, Rarity::Magic, &["Fire", "Cold"]);
    // Life1, Life2, Mana, Speed, Caster, and FireRes are left.
    assert_adds(&game, &magic, &currency("Regal", &[]), "Speed", 1.0 / 6.0)?;
    let prefix = currency("Regal", &["OmenOnRegalPrefix"]);
    assert_adds(&game, &magic, &prefix, "Mana", 1.0 / 3.0)?;
    let same_type = currency("Regal", &["OmenOnRegalAddExistingModType"]);
    assert_adds(&game, &magic, &same_type, "FireRes", 1.0)?;
    Ok(())
}

#[test]
fn an_orb_of_alchemy_adds_four_modifiers() -> TestResult {
    let game = crafting()?;
    let magic = item(&game, RING, Rarity::Magic, &["Fire"]);
    assert_chance(&game, &magic, &currency("Alchemy", &[]), "", 1.0, |ring| {
        ring.mods.len() == 4
    })?;
    // There are three prefix families, so the item gets all of them and one suffix.
    let prefixes = currency("Alchemy", &["OmenOnAlchemyMaximumPrefixes"]);
    assert_chance(&game, &magic, &prefixes, "", 1.0, |ring| {
        ring.count(Slot::Prefix) == 3 && ring.count(Slot::Suffix) == 1
    })?;
    assert_adds(&game, &magic, &prefixes, "Cold", 0.25)?;
    // A jewel has two prefixes and two suffixes.
    let jewel = item(&game, RUBY, Rarity::Normal, &[]);
    assert_adds(
        &game,
        &jewel,
        &currency("Alchemy", &[]),
        "JewelLife",
        2.0 / 3.0,
    )?;
    let suffixes = currency("Alchemy", &["OmenOnAlchemyMaximumSuffixes"]);
    assert_adds(&game, &jewel, &suffixes, "JewelCold", 2.0 / 3.0)?;
    let charm = item(&game, CHARM, Rarity::Normal, &[]);
    let on_charm = steps(&game, &charm, &currency("Alchemy", &[]));
    assert_eq!(on_charm, Err(NotUsable::ItemClass));
    Ok(())
}

#[test]
fn an_exalted_orb_adds_one_modifier_or_two() -> TestResult {
    let game = crafting()?;
    let rare = item(&game, RING, Rarity::Rare, &["Fire", "Life1", "Cold"]);
    // Mana, Speed, Caster, and FireRes are left.
    assert_adds(&game, &rare, &currency("Exalt", &[]), "Speed", 0.25)?;
    let empty = item(&game, RING, Rarity::Rare, &[]);
    assert_adds(&game, &empty, &currency("Exalt2", &[]), "Life1", 0.0)?;
    let two = currency("Exalt", &["OmenOnExaltAddTwoMods"]);
    assert_adds(&game, &rare, &two, "Mana", 0.5)?;
    let two_suffixes = currency(
        "Exalt",
        &["OmenOnExaltAddTwoMods", "OmenOnExaltAddSuffixes"],
    );
    assert_adds(&game, &rare, &two_suffixes, "Speed", 2.0 / 3.0)?;
    let same_type = currency("Exalt", &["OmenOnExaltAddExistingModType"]);
    assert_adds(&game, &rare, &same_type, "FireRes", 1.0)?;
    let no_types = item(&game, RING, Rarity::Rare, &["Mana"]);
    assert_eq!(
        steps(&game, &no_types, &same_type),
        Err(NotUsable::EmptyPool)
    );
    let full = item(&game, RING, Rarity::Rare, &["Fire", "Life1", "Mana"]);
    let prefix = currency("Exalt", &["OmenOnExaltAddPrefixes"]);
    assert_eq!(steps(&game, &full, &prefix), Err(NotUsable::NoOpenSlot));
    let helmet = item(&game, HELMET, Rarity::Rare, &[]);
    let no_pool = steps(&game, &helmet, &currency("Exalt", &[]));
    assert_eq!(no_pool, Err(NotUsable::EmptyPool));
    Ok(())
}

#[test]
fn a_chaos_orb_replaces_one_modifier() -> TestResult {
    let game = crafting()?;
    let rare = item(
        &game,
        RING,
        Rarity::Rare,
        &["Life2", "Mana", "Cold", "Caster"],
    );
    let removes = |omens: &[&str], id: &str, chance| {
        // The new modifier can be the removed one, so the check is on the first three positions.
        assert_chance(
            &game,
            &rare,
            &currency("Chaos", omens),
            "",
            chance,
            |ring| {
                let mut rest = ring.clone();
                rest.mods.pop();
                !has(&game, &rest, id)
            },
        )
    };
    removes(&[], "Mana", 0.25)?;
    removes(&["OmenOnChaosPrefix"], "Mana", 0.5)?;
    removes(&["OmenOnChaosSuffix"], "Mana", 0.0)?;
    // Mana and Cold have level 1, Caster 40, and Life2 50.
    removes(&["OmenOnChaosLowestLevelMod"], "Cold", 0.5)?;
    removes(
        &["OmenOnChaosLowestLevelMod", "OmenOnChaosSuffix"],
        "Cold",
        1.0,
    )?;
    let locked = item(&game, RING, Rarity::Rare, &["!Life2"]);
    let chaos = steps(&game, &locked, &currency("Chaos", &[]));
    assert_eq!(chaos, Err(NotUsable::NothingToChange));
    Ok(())
}

#[test]
fn an_orb_of_annulment_removes_modifiers() -> TestResult {
    let game = crafting()?;
    let mods = ["Fire", "Mana", "Cold", "~UlamanSuffix"];
    let rare = item(&game, RING, Rarity::Rare, &mods);
    let removes = |omens: &[&str], id: &str, chance| {
        assert_chance(
            &game,
            &rare,
            &currency("Annul", omens),
            "",
            chance,
            |ring| !has(&game, ring, id),
        )
    };
    removes(&[], "Fire", 0.25)?;
    removes(&["OmenOnAnnulRemoveTwoMods"], "Fire", 0.5)?;
    removes(&["OmenOnAnnulRemovePrefixes"], "Fire", 0.5)?;
    let two_prefixes = ["OmenOnAnnulRemoveTwoMods", "OmenOnAnnulRemovePrefixes"];
    removes(&two_prefixes, "Fire", 1.0)?;
    removes(&["OmenOnAnnulRemoveAbyssMod"], "UlamanSuffix", 1.0)?;
    let rolled = item(&game, RING, Rarity::Rare, &["Fire"]);
    let light = currency("Annul", &["OmenOnAnnulRemoveAbyssMod"]);
    assert_eq!(
        steps(&game, &rolled, &light),
        Err(NotUsable::NothingToChange)
    );
    Ok(())
}

#[test]
fn a_fracturing_orb_needs_four_modifiers_that_can_fracture() -> TestResult {
    let game = crafting()?;
    let orb = currency("Fracture", &[]);
    let mods = ["Fire", "Mana", "Cold", "+Speed", "~UlamanSuffix"];
    let rare = item(&game, RING, Rarity::Rare, &mods);
    for (at, chance) in [(0, 0.25), (3, 0.25), (4, 0.0)] {
        assert_chance(&game, &rare, &orb, "", chance, |ring| {
            // The lock keeps the kind.
            assert!(ring.mods[3].is(ModKind::Crafted));
            ring.mods[at].is_fractured()
        })?;
    }
    let three = item(
        &game,
        RING,
        Rarity::Rare,
        &["Fire", "Mana", "Cold", "~UlamanSuffix"],
    );
    assert_eq!(steps(&game, &three, &orb), Err(NotUsable::NothingToChange));
    let locked = item(
        &game,
        RING,
        Rarity::Rare,
        &["!Fire", "Mana", "Cold", "Speed"],
    );
    assert_eq!(steps(&game, &locked, &orb), Err(NotUsable::Fractured));
    let mut hidden = item(
        &game,
        RING,
        Rarity::Rare,
        &["Fire", "Mana", "Cold", "Speed"],
    );
    hidden.mods.push(ItemMod::Unrevealed { slot: Slot::Prefix });
    assert_eq!(steps(&game, &hidden, &orb), Err(NotUsable::Unrevealed));
    Ok(())
}

#[test]
fn a_vaal_orb_adds_an_enchantment_of_the_base() -> TestResult {
    let game = crafting()?;
    let rare = item(&game, RING, Rarity::Rare, &["Fire"]);
    let orb = currency("Vaal", &[]);
    assert_chance(&game, &rare, &orb, "", 0.5, |ring| {
        ring.corrupted && has(&game, ring, "RingEnchant1") && has(&game, ring, "Fire")
    })?;
    let mut corrupted = rare;
    corrupted.corrupted = true;
    for id in ["Vaal", "Exalt", "Chaos", "Annul"] {
        let blocked = steps(&game, &corrupted, &currency(id, &[]));
        assert_eq!(blocked, Err(NotUsable::Corrupted), "{id}");
    }
    Ok(())
}
