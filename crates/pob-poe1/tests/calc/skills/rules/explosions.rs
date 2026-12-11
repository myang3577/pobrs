//! Monster explosions (`EnemyExplode`): a share of the life of the monster, with a chance.

use serde_json::{Value, json};

use super::{CalcResult, bundle_with, skill_data};
use crate::calc::fixtures::{START_NODE, assert_close, eval_bundle};
use crate::{Gear, Node, Spec, TestResult, item};

/// Calculates part `part` of the explosion of a monster of 1000 life, with the passive `lines`.
fn explosion(part: u32, lines: &'static [&'static str]) -> CalcResult {
    explosion_of_gem(1, part, (lines, &[]), false)
}

/// Calculates part `part` of the gem `gem` of the explosion group. The sources are the passive
/// `lines` and `gear`. `second_weapon_set` makes the second weapon set active.
fn explosion_of_gem(
    gem: u32,
    part: u32,
    (lines, gear): (&'static [&'static str], &[Gear]),
    second_weapon_set: bool,
) -> CalcResult {
    let bundle = bundle_with("EnemyExplode", |skill| {
        skill["stat_sets"][0]["base_flags"] = json!(["area", "monsterExplode"]);
        skill["parts"] = json!([
            {"name": "This Source Only", "flags": {}},
            {"name": "This Source Only, Ignoring Chance", "flags": {}},
            {"name": "Average Of All Sources", "flags": {}},
        ]);
        let mut mods = skill_data(&[
            ("corpseLife", json!(1000)),
            ("explodeCorpse", json!(true)),
            ("corpseExplosionLifeMultiplier", json!(0)),
            ("hitChanceIsExplodeChance", json!(true)),
        ]);
        mods[3]["tags"] = json!([{"type": "SkillPart", "skillPart": 1}]);
        skill["base_mods"] = Value::Array(mods);
    })?;
    let groups = format!(
        r#"<Skill enabled="true" source="Explode" mainActiveSkill="{gem}"><Gem skillId="EnemyExplode" level="1" quality="0" enabled="true" count="1" skillPart="{part}"/></Skill>"#
    );
    let spec = Spec {
        nodes: &[2],
        gear,
        groups: &groups,
        config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
        second_weapon_set,
        ..Spec::default()
    };
    eval_bundle(
        &spec,
        &[START_NODE, Node(2, "Explode", "notable", lines)],
        &bundle,
    )
}

const QUARTER: &[&str] = &[
    "Enemies you Kill have a 20% chance to Explode, dealing a quarter of their maximum Life as Chaos Damage",
];

#[test]
fn an_explosion_deals_a_share_of_the_life_of_the_monster() -> TestResult {
    let out = explosion(1, QUARTER)?;
    assert_close(out.stat("AverageHit"), 250.0);
    assert_close(out.stat("AverageHitToMonsterLifePercentage"), 25.0);
    assert_close(out.stat("ExplodeChance"), 20.0);
    // The chance to explode is the chance to hit.
    assert_close(out.stat("HitChance"), 20.0);
    assert_close(out.stat("AverageDamage"), 50.0);
    Ok(())
}

#[test]
fn a_part_can_ignore_the_chance_or_average_the_sources() -> TestResult {
    let ignore = explosion(2, QUARTER)?;
    assert_close(ignore.stat("ExplodeChance"), 100.0);
    assert_close(ignore.stat("AverageHit"), 250.0);
    let average = explosion(3, QUARTER)?;
    assert_close(average.stat("ExplodeChance"), 20.0);
    // A quarter of the life with a chance of 20%.
    assert_close(average.stat("AverageHit"), 50.0);
    Ok(())
}

#[test]
fn without_a_source_there_is_no_explosion() -> TestResult {
    let out = explosion(1, &[])?;
    assert!(!out.stats.contains_key("ExplodeChance"));
    Ok(())
}

/// An item in `slot` with a chance of `chance`% to let enemies explode for a tenth of their life.
fn source(slot: &'static str, base: &str, chance: u32) -> Gear {
    let line = format!(
        "Enemies you Kill have a {chance}% chance to Explode, dealing a tenth of their maximum Life as Chaos Damage"
    );
    Gear {
        slot,
        text: item(base, &[&line]),
    }
}

const TREE_SOURCE: &[&str] = &[
    "Enemies you Kill have a 5% chance to Explode, dealing a tenth of their maximum Life as Chaos Damage",
];

#[test]
fn the_passives_come_first_and_then_the_items_in_slot_order() -> TestResult {
    // The item set lists the slots in another order. An item of the inactive weapon set is a
    // source too, but none of its modifiers apply (upstream: ExplodeChance 0).
    let gear = [
        source("Ring 1", "Gold Ring", 30),
        source("Amulet", "Gold Amulet", 10),
        source("Body Armour", "Plate Vest", 15),
        source("Weapon 1 Swap", "Rusted Sword", 20),
    ];
    let chances = (1..=5)
        .map(|gem| Ok(explosion_of_gem(gem, 1, (TREE_SOURCE, &gear), false)?.stat("ExplodeChance")))
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    assert_eq!(chances, [5.0, 0.0, 15.0, 10.0, 30.0]);
    Ok(())
}

#[test]
fn the_inactive_weapon_set_is_a_source_without_a_chance() -> TestResult {
    let gear = [
        source("Weapon 1", "Rusted Sword", 20),
        source("Weapon 1 Swap", "Rusted Sword", 40),
    ];
    let first = explosion_of_gem(1, 1, (&[], &gear), true)?;
    assert_close(first.stat("ExplodeChance"), 0.0);
    let second = explosion_of_gem(2, 1, (&[], &gear), true)?;
    assert_close(second.stat("ExplodeChance"), 40.0);
    Ok(())
}

#[test]
fn equal_sources_add_their_chances_in_the_average() -> TestResult {
    let gear = [
        source("Ring 1", "Gold Ring", 10),
        source("Ring 2", "Gold Ring", 10),
    ];
    let out = explosion_of_gem(1, 3, (&[], &gear), false)?;
    // Upstream: 20, not 1 - 0.9 * 0.9 = 19.
    assert_close(out.stat("ExplodeChance"), 20.0);
    // A tenth of the life with a chance of 20%.
    assert_close(out.stat("AverageHit"), 20.0);
    Ok(())
}

#[test]
fn a_flask_is_a_source_with_the_modifiers_of_its_effect() -> TestResult {
    let line = "Enemies you Kill during Effect have a 25% chance to Explode, dealing a tenth of their maximum Life as Damage of a Random Element";
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Granite Flask", &[line]),
    }];
    let out = explosion_of_gem(2, 1, (TREE_SOURCE, &gear), false)?;
    assert_close(out.stat("ExplodeChance"), 25.0);
    Ok(())
}
