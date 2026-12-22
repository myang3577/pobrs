//! Items that minions use.

use pob_core::build_xml::ItemSet;
use serde_json::json;

use super::fixtures::{World, ZERO_ENEMY_MITIGATION, group, skill_data};
use crate::calc::fixtures::{START_NODE, assert_close, rusted_sword};
use crate::{Gear, Node, Spec, TestResult, base_json, item};

const SUMMON: &str = "SummonTestMinion";

/// DPS of a minion with the sword: 15 damage, 1.5 attacks per second, and 5% critical strikes.
const SWORD_DPS: f64 = 15.0 * 1.015 * 1.5;

#[test]
fn a_minion_uses_the_weapon_of_the_player() -> TestResult {
    let mut world = World::new()?;
    let summon = group(SUMMON, "", "");
    let spec = Spec {
        gear: &rusted_sword(),
        groups: &summon,
        config: &ZERO_ENEMY_MITIGATION,
        ..Spec::default()
    };
    let own = world.run_edited(&spec, &[START_NODE], |_| {})?;
    assert_close(own.stat("Minion.TotalDPS"), 101.5);
    world.skill(SUMMON, json!({"minion_uses": ["Weapon 1"]}));
    let used = world.run_edited(&spec, &[START_NODE], |_| {})?;
    assert_close(used.stat("Minion.TotalDPS"), SWORD_DPS);
    Ok(())
}

#[test]
fn a_minion_uses_the_item_set_of_the_gem() -> TestResult {
    let mut world = World::new()?;
    world.skill(
        SUMMON,
        json!({"minion_uses": ["Weapon 1"], "minion_item_source": "item_set"}),
    );
    // The player wears nothing. The second item set has the sword.
    for (attrs, dps) in [
        ("skillMinionItemSet=\"2\"", SWORD_DPS),
        ("skillMinionItemSet=\"1\"", 101.5),
    ] {
        let summon = group(SUMMON, attrs, "");
        let spec = Spec {
            gear: &rusted_sword(),
            groups: &summon,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        };
        let out = world.run_edited(&spec, &[START_NODE], |doc| {
            let second: Vec<ItemSet> = doc.item_sets.clone();
            for set in &mut doc.item_sets {
                set.slots.clear();
            }
            doc.item_sets.extend(second.into_iter().map(|mut set| {
                set.id = 2;
                set
            }));
        })?;
        assert_close(out.stat("Minion.TotalDPS"), dps);
    }
    Ok(())
}

#[test]
fn a_minion_uses_the_bow_and_the_quiver_with_the_flag_of_the_skill() -> TestResult {
    let mut world = World::new()?;
    let none = json!(null);
    let bow = json!({"phys_min": 50, "phys_max": 50, "fire_min": 0, "fire_max": 0,
        "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0,
        "chaos_max": 0, "crit_chance_base": 5.0, "attack_rate_base": 2.0, "range": 120,
        "reload_time_base": null});
    world.base(base_json("Test Bow", "Bow", &none, &bow));
    world.base(base_json("Test Quiver", "Quiver", &none, &none));
    let summon = group(SUMMON, "", "");
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Test Bow", &["Quality: 0"]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Test Quiver", &["40% increased Damage"]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        groups: &summon,
        config: &ZERO_ENEMY_MITIGATION,
        ..Spec::default()
    };
    let plain = world.run_edited(&spec, &[START_NODE], |_| {})?;
    assert_close(plain.stat("Minion.TotalDPS"), 101.5);
    world.skill(
        SUMMON,
        json!({"base_mods": [skill_data("minionUseBowAndQuiver", &json!(true))]}),
    );
    let armed = world.run_edited(&spec, &[START_NODE], |_| {})?;
    assert_close(armed.stat("Minion.TotalDPS"), 50.0 * 1.4 * 1.015 * 2.0);
    Ok(())
}

#[test]
fn necromantic_aegis_gives_the_shield_to_the_minion() -> TestResult {
    let world = World::new()?;
    let summon = group(SUMMON, "", "");
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["+100 to maximum Life"]),
    }];
    let calculate = |nodes: &[u32]| {
        let spec = Spec {
            gear: &gear,
            groups: &summon,
            nodes,
            ..Spec::default()
        };
        let line = &["All bonuses from an Equipped Shield apply to your Minions instead of you"];
        let aegis = Node(45_175, "Necromantic Aegis", "keystone", line);
        world.run_edited(&spec, &[START_NODE, aegis], |_| {})
    };
    let (own, given) = (calculate(&[])?, calculate(&[45_175])?);
    assert_close(own.stat("Life") - given.stat("Life"), 100.0);
    assert!(given.stat("Minion.Life") > own.stat("Minion.Life"));
    assert!(own.stat("BlockChance") > 0.0);
    assert_close(given.stat("BlockChance"), 0.0);
    assert!(given.stat("Minion.BlockChance") > own.stat("Minion.BlockChance"));
    Ok(())
}

#[test]
fn a_minion_has_the_defenses_of_its_armor_slots() -> TestResult {
    // Upstream `calcs.defenceForConditionals` runs for the minion too (`CalcPerform.lua:3598`): an
    // Animate Guardian with a body armor of 284 energy shield has `EnergyShieldOnBody Armour` 284.
    let mut world = World::new()?;
    world.skill(SUMMON, json!({"minion_uses": ["Body Armour"]}));
    let summon = group(SUMMON, "", "");
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: &summon,
        config: &ZERO_ENEMY_MITIGATION,
        ..Spec::default()
    };
    let out = world.run_edited(&spec, &[START_NODE], |_| {})?;
    assert_eq!(out.stat("ArmourOnBody Armour"), 100.0);
    assert_eq!(out.stat("Minion.ArmourOnBody Armour"), 100.0);
    Ok(())
}
