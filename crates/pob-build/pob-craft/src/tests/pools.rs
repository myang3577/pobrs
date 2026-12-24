//! Pools: weights, levels, tags, and influences.

use pob_data_gen::game_data::AffixSource;

use super::fixtures::{crafting, id_of};
use crate::Crafting;
use crate::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use crate::pool::{PoolRule, Slot};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn rare_ring(item_level: u16) -> CraftItem {
    CraftItem {
        rarity: Rarity::Rare,
        ..CraftItem::new(0, item_level)
    }
}

fn explicit() -> PoolRule {
    PoolRule::of(&[AffixSource::Explicit])
}

fn chance(crafting: &Crafting, item: &CraftItem, rule: &PoolRule, id: &str) -> f64 {
    crafting
        .pool(item, rule)
        .iter()
        .find(|line| line.entry.affix == id_of(id))
        .map_or(0.0, |line| line.chance)
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12,
        "{actual} is not {expected}"
    );
}

fn known(id: &str, slot: Slot) -> ItemMod {
    ItemMod::Known {
        affix: id_of(id),
        slot,
        kind: ModKind::Rolled,
        fractured: false,
    }
}

#[test]
fn chances_are_the_shares_of_the_weights() -> TestResult {
    let crafting = crafting()?;
    let ring = rare_ring(100);
    let total = 100.0 + 300.0 + 200.0 + 400.0 + 3.0 * 500.0;
    assert_near(
        chance(&crafting, &ring, &explicit(), "Life1"),
        100.0 / total,
    );
    assert_near(chance(&crafting, &ring, &explicit(), "Cold"), 500.0 / total);
    // Only a Shaper item can roll it.
    assert_near(chance(&crafting, &ring, &explicit(), "Echo"), 0.0);
    // The item level excludes the higher tier.
    let low = rare_ring(49);
    assert_near(chance(&crafting, &low, &explicit(), "Life2"), 0.0);
    assert_near(
        chance(&crafting, &low, &explicit(), "Life1"),
        100.0 / (total - 300.0),
    );
    Ok(())
}

#[test]
fn an_influence_adds_its_modifiers() -> TestResult {
    let crafting = crafting()?;
    let mut ring = rare_ring(100);
    ring.add_influence(Influence::Shaper);
    assert_near(
        chance(&crafting, &ring, &explicit(), "Echo"),
        1000.0 / 3500.0,
    );
    let only_shaper = PoolRule {
        weight_from: crafting.influence_tag_ids(0, Influence::Shaper).to_vec(),
        ..explicit()
    };
    assert_near(chance(&crafting, &ring, &only_shaper, "Echo"), 1.0);
    Ok(())
}

#[test]
fn modifiers_of_the_item_exclude_their_family_and_full_sides() -> TestResult {
    let crafting = crafting()?;
    let mut ring = rare_ring(100);
    ring.mods.push(known("Life1", Slot::Prefix));
    assert_near(chance(&crafting, &ring, &explicit(), "Life2"), 0.0);
    assert_near(
        chance(&crafting, &ring, &explicit(), "Fire"),
        400.0 / 2100.0,
    );
    ring.rarity = Rarity::Magic;
    assert_near(chance(&crafting, &ring, &explicit(), "Fire"), 0.0);
    assert_near(
        chance(&crafting, &ring, &explicit(), "Cold"),
        500.0 / 1500.0,
    );
    Ok(())
}

#[test]
fn a_tag_of_a_modifier_changes_later_weights() -> TestResult {
    let crafting = crafting()?;
    let mut ring = rare_ring(100);
    assert_near(
        chance(&crafting, &ring, &explicit(), "Caster"),
        500.0 / 2500.0,
    );
    ring.mods.push(known("Speed", Slot::Suffix));
    assert_near(chance(&crafting, &ring, &explicit(), "Caster"), 0.0);
    assert_near(
        chance(&crafting, &ring, &explicit(), "Cold"),
        500.0 / 1500.0,
    );
    Ok(())
}

#[test]
fn rules_scale_and_exclude_modifiers() -> TestResult {
    let crafting = crafting()?;
    let ring = rare_ring(100);
    let tag = |name: &str| crafting.tag(name).ok_or("unknown tag");
    let more_fire = PoolRule {
        tag_percent: vec![(tag("fire")?, 1000), (tag("cold")?, 0)],
        ..explicit()
    };
    let total = 100.0 + 300.0 + 200.0 + 4000.0 + 2.0 * 500.0;
    assert_near(chance(&crafting, &ring, &more_fire, "Fire"), 4000.0 / total);
    assert_near(chance(&crafting, &ring, &more_fire, "Cold"), 0.0);
    let high = PoolRule {
        min_level: 50,
        ..explicit()
    };
    // Life loses its low tier. The other types have no tier of level 50 and keep their highest.
    let total = 300.0 + 200.0 + 400.0 + 3.0 * 500.0;
    assert_near(chance(&crafting, &ring, &high, "Life1"), 0.0);
    assert_near(chance(&crafting, &ring, &high, "Life2"), 300.0 / total);
    // At a lower item level, Life1 is the highest tier of its type.
    let total = 100.0 + 200.0 + 400.0 + 3.0 * 500.0;
    let low = rare_ring(49);
    assert_near(chance(&crafting, &low, &high, "Life1"), 100.0 / total);
    let tagged = PoolRule {
        no_tagless: true,
        ..explicit()
    };
    assert_near(chance(&crafting, &ring, &tagged, "Fire"), 400.0 / 1900.0);
    Ok(())
}
