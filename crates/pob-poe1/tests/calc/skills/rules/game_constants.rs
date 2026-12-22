//! Skill values from the client game constants and `constants.toml`: active trap, mine, and
//! brand limits, Scorching Ray stages, the base critical strike multiplier, and the base stun
//! duration.

use serde_json::json;

use super::{bundle_with, part_group};
use crate::calc::fixtures::{START_NODE, assert_close, eval_main};
use crate::{Node, Spec, TestResult, constants};

#[test]
fn trap_mine_and_brand_limits_read_the_client_character_constants() -> TestResult {
    let bundle = bundle_with("BrandSpell", |skill| {
        skill["skill_types"] = json!(["Spell", "Damage", "Fire", "Brand"]);
    })?;
    let groups = part_group("BrandSpell", 1);
    let spec = Spec {
        groups: &groups,
        ..Spec::default()
    };
    let limits = |consts| -> Result<[f64; 3], Box<dyn std::error::Error>> {
        let out = eval_main(&bundle, &consts, &spec, &[START_NODE])?;
        Ok(["ActiveTrapLimit", "ActiveMineLimit", "ActiveBrandLimit"].map(|key| out.stat(key)))
    };
    assert_eq!(limits(constants()?)?, [15.0, 15.0, 3.0]);
    let mut consts = constants()?;
    consts.character.base_number_of_traps_allowed = 4.0;
    consts.character.base_number_of_remote_mines_allowed = 6.0;
    consts.character.base_total_number_of_sigils_allowed = 2.0;
    assert_eq!(limits(consts)?, [4.0, 6.0, 2.0]);
    Ok(())
}

#[test]
fn scorching_ray_has_the_client_maximum_fire_beam_stages() -> TestResult {
    let bundle = bundle_with("ScorchingRay", |skill| {
        skill["parts"] = json!([{"name": "1 Stage", "flags": {}}, {"name": "Max", "flags": {}}]);
        skill["base_mods"] = json!([{"name": "Damage", "mod_type": "MORE", "value": 10,
            "flags": 0, "keyword_flags": 0,
            "tags": [{"type": "Multiplier", "var": "ScorchingRayStageAfterFirst"}]}]);
    })?;
    let groups = part_group("ScorchingRay", 2);
    let config = [r#"<Input name="enemyFireResist" number="0"/>"#];
    let spec = Spec {
        groups: &groups,
        config: &config,
        ..Spec::default()
    };
    let hit = |consts| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(eval_main(&bundle, &consts, &spec, &[START_NODE])?.stat("FireHitAverage"))
    };
    // 10 fire damage, 10% more for each of the 7 stages after the first one.
    assert_eq!(hit(constants()?)?, 17.0);
    let mut consts = constants()?;
    consts.character.max_fire_beam_stacks = 5.0;
    assert_eq!(hit(consts)?, 14.0);
    Ok(())
}

/// A keystone with Perfect Agony and 20% critical strike multiplier.
const AGONY: Node = Node(
    2,
    "Agony",
    "keystone",
    &[
        "+20% to Global Critical Strike Multiplier",
        "Modifiers to Critical Strike Multiplier also apply to Damage over Time Multiplier for \
         Ailments from Critical Strikes at 30% of their value",
    ],
);

#[test]
fn crit_multiplier_applies_to_dot_above_the_client_base() -> TestResult {
    let bundle = bundle_with("CritSpell", |_| {})?;
    let groups = part_group("CritSpell", 1);
    let spec = Spec {
        groups: &groups,
        nodes: &[2],
        ..Spec::default()
    };
    let bonus = |consts| -> Result<f64, Box<dyn std::error::Error>> {
        let out = eval_main(&bundle, &consts, &spec, &[START_NODE, AGONY])?;
        Ok(out.stat("BonusCritDotMultiplier"))
    };
    // Only the 20% above the base applies, at 30% of its value.
    assert_close(bonus(constants()?)?, 0.06);
    let mut consts = constants()?;
    consts.character.base_critical_strike_multiplier = 170.0;
    assert_close(bonus(consts)?, 0.06);
    Ok(())
}

#[test]
fn a_hit_without_a_skill_stun_duration_uses_the_base_stun_duration() -> TestResult {
    let bundle = bundle_with("StunSpell", |_| {})?;
    let groups = part_group("StunSpell", 1);
    let spec = Spec {
        groups: &groups,
        ..Spec::default()
    };
    let duration = |consts| -> Result<f64, Box<dyn std::error::Error>> {
        let out = eval_main(&bundle, &consts, &spec, &[START_NODE])?;
        Ok(out.stat("EnemyStunDuration"))
    };
    assert_close(duration(constants()?)?, 0.35);
    let mut consts = constants()?;
    consts.misc.stun_base_duration = 0.5;
    assert_close(duration(consts)?, 0.5);
    Ok(())
}
