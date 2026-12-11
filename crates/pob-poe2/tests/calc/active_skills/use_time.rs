//! Skills without a use time, and skill flags that only the stat set gives.

use super::eval_skill;
use crate::common::builders::num;
use crate::common::skill_def;
use serde_json::json;

#[test]
fn skill_with_a_zero_cast_time_has_no_speed() -> Result<(), String> {
    let mut spell = super::spell("SpellTest", &[], &[]);
    spell["cast_time"] = json!(0.0);
    let out = eval_skill(&spell)?;
    assert_eq!(num(&out, "Speed")?, 0.0);
    assert_eq!(num(&out, "Time")?, 0.0);
    assert_eq!(num(&out, "TotalDPS")?, 0.0);
    assert!(num(&out, "AverageDamage")? > 0.0);
    Ok(())
}

#[test]
fn attack_explosion_of_a_herald_hits() -> Result<(), String> {
    // The explosion stat set of a Herald is an attack, although the Herald itself has no use time.
    let types = ["Attack", "Herald", "NoAttackOrCastTime", "OngoingSkill"];
    let mut herald = skill_def(
        "HeraldTest",
        Some(0.0),
        &types,
        &["attack", "area"],
        &json!([]),
    );
    herald["stat_sets"][0]["base_mods"] = json!([super::skill_data("showAverage", &json!(true))]);
    let out = eval_skill(&herald)?;
    let damage = num(&out, "AverageDamage")?;
    assert!(damage > 0.0);
    assert_eq!(num(&out, "Speed")?, 0.0);
    assert!((num(&out, "CombinedDPS")? - damage).abs() < 1e-9);
    Ok(())
}

#[test]
fn skill_types_do_not_make_a_stat_set_an_attack() -> Result<(), String> {
    // Elemental Sundering has the `Attack` type, and no stat set flags.
    let skill = skill_def("UtilityTest", Some(1.0), &["Attack"], &[], &json!([]));
    let out = eval_skill(&skill)?;
    assert_eq!(num(&out, "AverageHit")?, 0.0);
    assert_eq!(num(&out, "AccuracyHitChance")?, 100.0);
    assert_eq!(num(&out, "LifeLeechFromPhysical")?, 0.0);
    Ok(())
}
