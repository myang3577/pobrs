//! Supports of a skill that summons minions.

use serde_json::json;

use super::fixtures::{World, gem, group, modifier, stat_sets};
use crate::TestResult;
use crate::calc::fixtures::assert_close;

const SUMMON: &str = "SummonTestMinion";

/// The DPS of a minion whose summoning skill has a support with 50% more damage.
fn supported_dps(supported_actor: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    let more = modifier("Damage", "MORE", &json!(50), &json!([]));
    world.skill(
        "TestSupport",
        json!({"is_support": true, "skill_types": [], "supported_actor": supported_actor,
            "stat_sets": stat_sets(&[], more)}),
    );
    let out = world.run(&group(SUMMON, "", &gem("TestSupport", "")))?;
    assert_close(out.stat("FullDPS"), out.stat("Minion.TotalDPS"));
    Ok(out.stat("FullDPS"))
}

#[test]
fn a_support_also_supports_the_skills_of_the_minions() -> TestResult {
    assert_close(supported_dps("any")?, 152.25);
    Ok(())
}

#[test]
fn a_trigger_support_does_not_support_the_skills_of_the_minions() -> TestResult {
    assert_close(supported_dps("player")?, 101.5);
    Ok(())
}
