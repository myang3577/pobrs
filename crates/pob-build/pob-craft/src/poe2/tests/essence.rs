//! Essences and Liquid Emotions.

use super::fixtures::{
    QUARTERSTAFF, RING, RUBY, TestResult, assert_adds, assert_chance, crafting, currency, emotion,
    essence_of, has, item, steps,
};
use crate::item::{ModKind, Rarity};
use crate::method::NotUsable;

#[test]
fn an_essence_upgrades_a_magic_item() -> TestResult {
    let game = crafting()?;
    let essence = essence_of("EssenceLesser", &[]);
    let magic = item(&game, RING, Rarity::Magic, &["Fire", "Cold"]);
    assert_chance(&game, &magic, &essence, "", 1.0, |ring| {
        ring.rarity == Rarity::Rare
            && ring.mods.len() == 3
            && has(&game, ring, "Mana")
            && has(&game, ring, "Fire")
    })?;
    let taken = item(&game, RING, Rarity::Magic, &["Mana"]);
    assert_eq!(steps(&game, &taken, &essence), Err(NotUsable::TakenFamily));
    let rare = item(&game, RING, Rarity::Rare, &["Fire"]);
    assert_eq!(steps(&game, &rare, &essence), Err(NotUsable::Rarity));
    let staff = item(&game, QUARTERSTAFF, Rarity::Magic, &[]);
    let staves = steps(&game, &staff, &essence_of("EssenceStaves", &[]));
    assert_eq!(staves, Err(NotUsable::ItemClass));
    Ok(())
}

#[test]
fn an_essence_that_replaces_a_modifier_makes_room_on_its_side() -> TestResult {
    let game = crafting()?;
    let essence = essence_of("EssenceStrong", &[]);
    let removes_cold = |mods: &[&str], omens: &[&str], chance| {
        let rare = item(&game, RING, Rarity::Rare, mods);
        let essence = essence_of("EssenceStrong", omens);
        assert_chance(&game, &rare, &essence, "", chance, |ring| {
            assert!(has(&game, ring, "Strong"));
            !has(&game, ring, "Cold")
        })
    };
    removes_cold(&["Fire", "Mana", "Cold", "Speed"], &[], 0.25)?;
    // The prefixes are full, so the essence removes one of them.
    let full = ["Fire", "Mana", "Life1", "Cold"];
    removes_cold(&full, &[], 0.0)?;
    let suffix = ["OmenOnPerfectEssenceSuffix"];
    removes_cold(&["Fire", "Mana", "Cold", "Speed"], &suffix, 0.5)?;
    let rare = item(&game, RING, Rarity::Rare, &full);
    let blocked = steps(&game, &rare, &essence_of("EssenceStrong", &suffix));
    assert_eq!(blocked, Err(NotUsable::NoOpenSlot));
    let empty = item(&game, RING, Rarity::Rare, &["!Fire"]);
    assert_eq!(
        steps(&game, &empty, &essence),
        Err(NotUsable::NothingToChange)
    );
    let missing = steps(&game, &rare, &essence_of("EssenceMissing", &[]));
    assert_eq!(missing, Err(NotUsable::Unknown));
    Ok(())
}

#[test]
fn an_essence_with_several_modifiers_uses_their_weights() -> TestResult {
    let game = crafting()?;
    let rare = item(&game, RING, Rarity::Rare, &["Fire", "Cold"]);
    let essence = essence_of("EssenceMixed", &[]);
    assert_adds(&game, &rare, &essence, "Speed", 0.75)?;
    assert_adds(&game, &rare, &essence, "Strong", 0.25)
}

#[test]
fn an_essence_adds_only_modifiers_that_can_spawn() -> TestResult {
    let game = crafting()?;
    let essence = essence_of("EssenceSpawnable", &[]);
    let magic = item(&game, RING, Rarity::Magic, &["Mana"]);
    assert_adds(&game, &magic, &essence, "Fire", 1.0)
}

#[test]
fn an_emotion_adds_the_crafted_modifier_of_the_jewel() -> TestResult {
    let game = crafting()?;
    let jewel = item(&game, RUBY, Rarity::Rare, &["JewelLife", "JewelCold"]);
    assert_chance(&game, &jewel, &emotion("EmotionOne"), "", 0.5, |ruby| {
        assert!(has(&game, ruby, "EmotionPrefix"));
        assert!(
            ruby.mods
                .iter()
                .any(|item_mod| item_mod.is(ModKind::Crafted))
        );
        has(&game, ruby, "JewelLife")
    })?;
    assert_adds(&game, &jewel, &emotion("EmotionTwo"), "EmotionLeft", 0.5)?;
    let crafted = item(&game, RUBY, Rarity::Rare, &["JewelLife", "+EmotionPrefix"]);
    let second = steps(&game, &crafted, &emotion("EmotionTwo"));
    assert_eq!(second, Err(NotUsable::TooManyCrafted));
    let ring = item(&game, RING, Rarity::Rare, &["Fire"]);
    let on_ring = steps(&game, &ring, &emotion("EmotionOne"));
    assert_eq!(on_ring, Err(NotUsable::ItemClass));
    Ok(())
}

#[test]
fn a_crafted_modifier_that_is_fractured_stays_the_only_crafted_one() -> TestResult {
    let game = crafting()?;
    let jewel = item(&game, RUBY, Rarity::Rare, &["JewelLife", "JewelCold"]);
    assert_chance(&game, &jewel, &emotion("EmotionLock"), "", 1.0, |ruby| {
        ruby.mods
            .iter()
            .any(|own| own.is(ModKind::Crafted) && own.is_fractured())
    })?;
    let locked = item(&game, RUBY, Rarity::Rare, &["JewelLife", "!+EmotionRoom"]);
    let second = steps(&game, &locked, &emotion("EmotionOne"));
    assert_eq!(second, Err(NotUsable::TooManyCrafted));
    Ok(())
}

#[test]
fn a_modifier_can_allow_a_third_suffix_on_a_jewel() -> TestResult {
    let game = crafting()?;
    let mods = ["JewelLife", "JewelMana", "JewelCold", "JewelSpeed"];
    let full = item(&game, RUBY, Rarity::Rare, &mods);
    let orb = currency("Exalt", &[]);
    assert_eq!(steps(&game, &full, &orb), Err(NotUsable::NoOpenSlot));
    let mods = ["!+EmotionRoom", "JewelLife", "JewelCold", "JewelSpeed"];
    let room = item(&game, RUBY, Rarity::Rare, &mods);
    assert_adds(&game, &room, &orb, "JewelCaster", 1.0)
}
