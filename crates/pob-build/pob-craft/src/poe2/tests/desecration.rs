//! Bones, reveals, and their omens.

use super::fixtures::{
    HELMET, RING, RUBY, TestResult, assert_adds, assert_chance, bone_of, crafting, has, item, steps,
};
use crate::item::{ItemMod, ModKind, Rarity};
use crate::method::NotUsable;
use crate::pool::Slot;

const PREFIX: &str = "OmenOnAbyssAddPrefixes";
const SUFFIX: &str = "OmenOnAbyssAddSuffixes";
const ULAMAN: &str = "OmenOnAbyssLichTypeMod1";
const KURGAL: &str = "OmenOnAbyssLichTypeMod3";
const REROLL: &str = "OmenOnAbyssRerollOptions";
const HIDE_ALL: &str = "OmenOnAbyssVeilAllAndCorrupt";

#[test]
fn a_reveal_shows_three_modifiers_of_the_side() -> TestResult {
    let game = crafting()?;
    let ring = item(&game, RING, Rarity::Rare, &["Fire"]);
    // Cold, Speed, Caster, FireRes, UlamanSuffix, and KurgalSuffix have the same weight.
    assert_adds(
        &game,
        &ring,
        &bone_of("Bone", &[SUFFIX]),
        "KurgalSuffix",
        0.5,
    )?;
    // Both sides have the same chance.
    assert_adds(&game, &ring, &bone_of("Bone", &[]), "KurgalSuffix", 0.25)?;
    // The player can see three new ones.
    let reroll = bone_of("Bone", &[SUFFIX, REROLL]);
    assert_adds(&game, &ring, &reroll, "KurgalSuffix", 0.75)?;
    // Only Life has a tier below level 40 and one above it.
    let high = bone_of("BoneHigh", &[PREFIX]);
    assert_adds(&game, &ring, &high, "Life1", 0.0)?;
    let high = bone_of("BoneHigh", &[SUFFIX]);
    assert_adds(&game, &ring, &high, "KurgalSuffix", 0.5)?;
    let mut low = ring;
    low.item_level = 39;
    assert_eq!(steps(&game, &low, &high), Err(NotUsable::ItemLevel));
    Ok(())
}

#[test]
fn an_omen_guarantees_a_lich_modifier() -> TestResult {
    let game = crafting()?;
    let ring = item(&game, RING, Rarity::Rare, &["Fire"]);
    let ulaman = bone_of("Bone", &[PREFIX, ULAMAN]);
    assert_adds(&game, &ring, &ulaman, "UlamanPrefix", 1.0)?;
    // The other two options are of the other five suffixes.
    let with_kurgal = bone_of("Bone", &[SUFFIX, KURGAL]);
    assert_adds(&game, &ring, &with_kurgal, "Cold", 2.0 / 5.0)?;
    // Kurgal has no prefix.
    assert_adds(
        &game,
        &ring,
        &bone_of("Bone", &[KURGAL]),
        "KurgalSuffix",
        1.0,
    )?;
    let no_prefix = steps(&game, &ring, &bone_of("Bone", &[PREFIX, KURGAL]));
    assert_eq!(no_prefix, Err(NotUsable::EmptyPool));
    let helmet = item(&game, HELMET, Rarity::Rare, &[]);
    let on_armour = steps(&game, &helmet, &bone_of("Bone", &[ULAMAN]));
    assert_eq!(on_armour, Err(NotUsable::ItemClass));
    Ok(())
}

#[test]
fn a_full_item_loses_a_modifier() -> TestResult {
    let game = crafting()?;
    let mods = ["Fire", "Mana", "Life1", "Cold", "Speed", "Caster"];
    let full = item(&game, RING, Rarity::Rare, &mods);
    let removes_cold = |omens: &[&str], chance| {
        assert_chance(&game, &full, &bone_of("Bone", omens), "", chance, |ring| {
            let desecrated = |item_mod: &&ItemMod| item_mod.is(ModKind::Desecrated);
            assert_eq!(ring.mods.iter().filter(desecrated).count(), 1);
            let rest = ring.mods.iter().filter(|item_mod| !desecrated(item_mod));
            !rest
                .filter_map(|item_mod| item_mod.affix())
                .any(|affix| affix == super::fixtures::id_of(&game, "Cold"))
        })
    };
    removes_cold(&[], 1.0 / 6.0)?;
    removes_cold(&[SUFFIX], 1.0 / 3.0)?;
    removes_cold(&[PREFIX], 0.0)?;
    let open = item(
        &game,
        RING,
        Rarity::Rare,
        &["Fire", "Mana", "Life1", "Cold"],
    );
    assert_chance(&game, &open, &bone_of("Bone", &[]), "", 1.0, |ring| {
        ring.mods.len() == 5 && ring.count(Slot::Suffix) == 2
    })
}

#[test]
fn an_omen_replaces_every_modifier() -> TestResult {
    let game = crafting()?;
    let ring = item(&game, RING, Rarity::Rare, &["Fire", "!Cold"]);
    let hide_all = bone_of("Bone", &[HIDE_ALL]);
    let is_result = |ring: &crate::item::CraftItem| {
        ring.corrupted
            && has(&game, ring, "Cold")
            && ring.mods[1..].iter().copied().all(is_desecrated)
    };
    // A new rare item has 4, 5, or 6 modifiers.
    assert_chance(&game, &ring, &hide_all, "", 1.0 / 3.0, |ring| {
        assert!(is_result(ring), "{ring:?}");
        ring.mods.len() == 6
    })?;
    assert!(steps(&game, &ring, &bone_of("Bone", &[HIDE_ALL, REROLL])).is_ok());
    let one_side = steps(&game, &ring, &bone_of("Bone", &[HIDE_ALL, PREFIX]));
    assert_eq!(one_side, Err(NotUsable::UnknownChances));
    Ok(())
}

fn is_desecrated(item_mod: ItemMod) -> bool {
    item_mod.is(ModKind::Desecrated)
}

#[test]
fn a_bone_has_limits() -> TestResult {
    let game = crafting()?;
    let ring = item(&game, RING, Rarity::Rare, &["Fire"]);
    let blocked = |item: &_, bone: &str| steps(&game, item, &bone_of(bone, &[])).err();
    assert_eq!(blocked(&ring, "BoneLow"), Some(NotUsable::ItemLevel));
    assert_eq!(blocked(&ring, "BoneTagged"), Some(NotUsable::Unknown));
    let jewel = item(&game, RUBY, Rarity::Rare, &[]);
    assert_eq!(blocked(&jewel, "Bone"), Some(NotUsable::ItemClass));
    let magic = item(&game, RING, Rarity::Magic, &["Fire"]);
    assert_eq!(blocked(&magic, "Bone"), Some(NotUsable::Rarity));
    let twice = item(&game, RING, Rarity::Rare, &["~UlamanSuffix"]);
    assert_eq!(blocked(&twice, "Bone"), Some(NotUsable::TooManyCrafted));
    Ok(())
}
