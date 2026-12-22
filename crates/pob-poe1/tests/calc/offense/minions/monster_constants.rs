//! Base values of minions from the client monster constants.

use serde_json::json;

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
