//! Tests of the pool lists on the committed game data.

use pob_build::CancelToken;
use pob_core::Game;
use pob_craft::item::{CraftItem, ItemMod, ModKind, Rarity};
use pob_craft::method::NotUsable;
use pob_craft::pool::Slot;

use super::{PoolView, TierGroup, method_pool, next_modifier_pool};
use crate::crafting::EstimateReason;
use crate::crafting::tests::{TestResult, affix, base, method, shipped};

const LIFE: &str = "+# to maximum Life";

fn sum(pool: &PoolView) -> f64 {
    pool.groups.iter().map(|group| group.chance).sum()
}

fn life(pool: &PoolView) -> Result<&TierGroup, &'static str> {
    let mut groups = pool.side(Slot::Prefix, "maximum life");
    groups.find(|group| group.text == LIFE).ok_or("no life")
}

#[test]
fn lists_each_tier_with_its_chance_and_why_it_cannot_roll() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let mut item = CraftItem::new(base(&game, "Vaal Regalia")?, 60);
    let pool = next_modifier_pool(&game, &item);
    assert!((sum(&pool) - 1.0).abs() < 1e-9);
    assert_eq!(pool.reasons, []);
    let group = life(&pool)?;
    let tiers: f64 = group.tiers.iter().map(|tier| tier.chance).sum();
    assert!((tiers - group.chance).abs() < 1e-12 && group.chance > 0.0);
    let best = &group.tiers[0];
    assert_eq!(best.tier, Some((1, group.tiers.len())));
    assert_eq!(
        (best.blocked, best.chance),
        (Some(NotUsable::ItemLevel), 0.0)
    );
    assert!(group.tiers.iter().any(|tier| tier.blocked.is_none()));

    item.rarity = Rarity::Rare;
    item.mods.push(ItemMod::Known {
        affix: affix(&game, "IncreasedLife5")?,
        slot: Slot::Prefix,
        kind: ModKind::Rolled,
        fractured: false,
    });
    let pool = next_modifier_pool(&game, &item);
    let last = life(&pool)?.tiers.last().ok_or("no tier")?;
    assert_eq!(last.blocked, Some(NotUsable::TakenFamily));
    assert!((sum(&pool) - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn an_essence_always_gives_its_modifier() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let item = CraftItem::new(base(&game, "Vaal Regalia")?, 86);
    let essence = method(&game, &item, "Deafening Essence of Greed")?;
    let assumptions = game.engine().equal_assumptions();
    let cancel = CancelToken::new();
    let pool = method_pool(&game, &item, &essence, &assumptions, &cancel);
    let pool = pool
        .map_err(|reason| reason.to_string())?
        .ok_or("canceled")?;
    let group = life(&pool)?;
    assert_eq!(group.chance_text, "100%");
    assert!(pool.reasons.contains(&EstimateReason::ModCounts));
    let chaos = method(&game, &item, "Chaos Orb")?;
    let blocked = method_pool(&game, &item, &chaos, &assumptions, &cancel);
    assert_eq!(blocked, Err(NotUsable::Rarity));
    cancel.cancel();
    let canceled = method_pool(&game, &item, &essence, &assumptions, &cancel);
    assert_eq!(canceled, Ok(None));
    Ok(())
}

#[test]
fn implicit_modifiers_with_other_effects_have_their_own_rows() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let item = CraftItem::new(base(&game, "Sorcerer Boots")?, 86);
    let assumptions = game.engine().equal_assumptions();
    let cancel = CancelToken::new();
    let names = ["Grand Eldritch Ember", "Vaal Orb: implicit outcome"];
    let [ember, orb] = names.map(|name| {
        let method = method(&game, &item, name)?;
        let pool = method_pool(&game, &item, &method, &assumptions, &cancel);
        pool.map_err(|reason| reason.to_string())?
            .ok_or_else(|| "canceled".to_owned())
    });
    let ember = ember?;
    assert!((sum(&ember) - 1.0).abs() < 1e-9);
    let speed = |group: &&TierGroup| group.text.contains("Action Speed");
    let speed: Vec<&TierGroup> = ember.groups.iter().filter(speed).collect();
    assert_eq!(speed.len(), 3);
    for group in &ember.groups {
        for tier in &group.tiers {
            assert_eq!(game.tier_group_text(tier.affix), group.text);
        }
    }
    assert_eq!(ember.reasons, []);
    assert_eq!(orb?.reasons, [EstimateReason::OneOutcome]);
    Ok(())
}

#[test]
fn the_weights_of_poe2_are_estimates() -> TestResult {
    let game = shipped(Game::Poe2)?;
    let item = CraftItem::new(base(&game, "Sapphire Ring")?, 80);
    let pool = next_modifier_pool(&game, &item);
    assert_eq!(pool.reasons, [EstimateReason::Weights]);
    assert_eq!(pool.side(Slot::Prefix, "no such text").count(), 0);
    Ok(())
}
