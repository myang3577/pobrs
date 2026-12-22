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
