//! Base values of minions from the client monster constants.

use serde_json::{Value, json};

use super::fixtures::{World, group, modifier};
use crate::TestResult;
use crate::calc::fixtures::assert_close;

const SUMMON: &str = "SummonTestMinion";

#[test]
fn minion_crit_multiplier_applies_to_dot_above_the_monster_base() -> TestResult {
    let mut world = World::new()?;
    let mods = [
        modifier("CritMultiplier", "BASE", &json!(20), &json!([])),
        modifier(
            "CritMultiplierAppliesToDegen",
            "BASE",
            &json!(30),
            &json!([]),
        ),
    ];
    world.skill("MinionStrike", json!({"base_mods": mods}));
    // Only the 20% above the base applies, at 30% of its value.
    let out = world.run(&group(SUMMON, "", ""))?;
    assert_close(out.stat("Minion.BonusCritDotMultiplier"), 0.06);
    world.constants.monster.base_critical_strike_multiplier = 160.0;
    let out = world.run(&group(SUMMON, "", ""))?;
    assert_close(out.stat("Minion.BonusCritDotMultiplier"), 0.06);
    Ok(())
}

#[test]
fn minion_trap_mine_and_brand_limits_read_the_client_monster_constants() -> TestResult {
    let mut world = World::new()?;
    world.skill(
        "MinionStrike",
        json!({"skill_types": ["Attack", "Melee", "Brand"]}),
    );
    let limits = |world: &World| -> Result<[f64; 3], Box<dyn std::error::Error>> {
        let out = world.run(&group(SUMMON, "", ""))?;
        Ok(["ActiveTrapLimit", "ActiveMineLimit", "ActiveBrandLimit"]
            .map(|key| out.stat(&format!("Minion.{key}"))))
    };
    assert_eq!(limits(&world)?, [3.0, 5.0, 3.0]);
    world.constants.monster.base_number_of_traps_allowed = 2.0;
    world.constants.monster.base_number_of_remote_mines_allowed = 4.0;
    world.constants.monster.base_total_number_of_sigils_allowed = 1.0;
    assert_eq!(limits(&world)?, [2.0, 4.0, 1.0]);
    Ok(())
}

/// A minion strike that always inflicts the ailment `chance`, with `extra` modifiers.
fn ailment_world(chance: &str, extra: &[Value]) -> Result<World, Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    let mut mods = vec![
        modifier(chance, "BASE", &json!(100), &json!([])),
        modifier("PhysicalCanIgnite", "FLAG", &json!(true), &json!([])),
    ];
    mods.extend_from_slice(extra);
    world.skill("MinionStrike", json!({"base_mods": mods}));
    Ok(world)
}

#[test]
fn minion_ailments_deal_the_client_monster_ailment_damage() -> TestResult {
    for (chance, key, percent) in [
        ("BleedChance", "Minion.BleedDPS", -86.0),
        ("EnemyIgniteChance", "Minion.IgniteDPS", -72.0),
        ("PoisonChance", "Minion.PoisonDPS", -50.0),
    ] {
        let mut world = ailment_world(chance, &[])?;
        let full = world.run(&group(SUMMON, "", ""))?.stat(key);
        assert!(full > 0.0, "{key}");
        let monster = &mut world.constants.monster;
        match chance {
            "BleedChance" => monster.bleeding_damage_final = percent,
            "PoisonChance" => monster.poison_damage_final = percent,
            _ => monster.ignite_damage_final = percent,
        }
        let out = world.run(&group(SUMMON, "", ""))?;
        assert_close(out.stat(key), full * (1.0 + percent / 100.0));
    }
    Ok(())
}

#[test]
fn a_monster_skill_adds_to_the_monster_poison_damage() -> TestResult {
    let poison = |skill: f64, monster: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let extra = modifier("MonsterPoisonDamage", "BASE", &json!(skill), &json!([]));
        let mut world = ailment_world("PoisonChance", &[extra])?;
        world.constants.monster.poison_damage_final = monster;
        Ok(world.run(&group(SUMMON, "", ""))?.stat("Minion.PoisonDPS"))
    };
    assert_close(poison(33.0, -50.0)?, poison(0.0, 0.0)? * 0.83);
    Ok(())
}
