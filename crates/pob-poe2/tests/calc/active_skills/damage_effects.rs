//! Chances to deal double and triple damage, slam aftershocks, and Earthquake patch limits.

use super::{eval_skill, skill_data, spell};
use crate::common::builders::{DUAL_MACE_ITEMS, dual_mace_data, num};
use crate::common::{calcs_output, gem_slot};
use crate::skills::skill_base_mods::base_mod;
use serde_json::json;

#[test]
fn double_and_triple_damage_multiply_the_hit() -> Result<(), String> {
    let average = |mods: &[serde_json::Value]| -> Result<f64, String> {
        num(
            &eval_skill(&spell("SpellTest", &[], mods))?,
            "AverageDamage",
        )
    };
    let plain = average(&[])?;
    let double = base_mod("DoubleDamageChance", "BASE", 50.0);
    let triple = base_mod("TripleDamageChance", "BASE", 20.0);
    let with_double = average(std::slice::from_ref(&double))?;
    assert!((with_double / plain - 1.5).abs() < 1e-9);
    // Triple damage replaces double damage in a fifth of the hits.
    let with_both = average(&[double, triple])?;
    assert!((with_both / plain - 1.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_slam_repeats_the_hit_for_each_surpassing_aftershock() -> Result<(), String> {
    let chance = base_mod("AftershockChance", "BASE", 150.0);
    let normal = eval_skill(&spell("SlamTest", &["Slam"], &[]))?;
    let repeat = eval_skill(&spell("SlamTest", &["Slam"], std::slice::from_ref(&chance)))?;
    let blocked = skill_data("cannotCauseAftershock", &json!(true));
    let initial = eval_skill(&spell("SlamTest", &["Slam"], &[chance.clone(), blocked]))?;
    assert_eq!(num(&repeat, "AftershockChance")?, 150.0);
    assert_eq!(num(&repeat, "AftershockEffect")?, 2.5);
    assert_eq!(
        num(&repeat, "AverageDamage")?,
        num(&normal, "AverageDamage")?
    );
    assert_eq!(num(&repeat, "TotalDPS")?, num(&normal, "TotalDPS")? * 2.5);
    assert_eq!(initial.number("AftershockChance"), None);
    assert_eq!(num(&initial, "TotalDPS")?, num(&normal, "TotalDPS")?);

    let out = calcs_output(
        &json!({ "skills": [spell("SlamTest", &["Slam"], &[chance])] }),
        "",
        &gem_slot("SlamTest", false),
        "",
    )?;
    let dps_lines = out
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("TotalDPS"))
        .map(|b| b.lines.clone())
        .ok_or("no TotalDPS breakdown")?;
    assert!(
        dps_lines
            .iter()
            .any(|line| line == "x 2.50 ^8(150% Surpassing chance to cause an Aftershock)"),
        "{dps_lines:?}"
    );
    Ok(())
}

#[test]
fn an_earthquake_patch_caps_hit_rate_until_its_limit_increases() -> Result<(), String> {
    for (extra, interval) in [(0.0, 2.0), (2.0, 1.0)] {
        let mods = [
            skill_data("hitRateLimitedByDetonation", &json!(true)),
            skill_data("showAverage", &json!(true)),
            base_mod("DetonationTime", "BASE", 4.0),
            base_mod("ActiveEarthquakeLimit", "BASE", 2.0),
            base_mod("SkillLimit", "BASE", extra),
        ];
        let out = calcs_output(
            &json!({ "skills": [spell("EarthquakeTest", &["DetonatesAfterTime"], &mods)] }),
            "",
            &gem_slot("EarthquakeTest", false),
            "",
        )?;
        assert_eq!(num(&out, "ActiveEarthquakeLimit")?, 2.0 + extra);
        assert_eq!(num(&out, "HitTime")?, interval);
        assert_eq!(num(&out, "HitSpeed")?, 1.0 / interval);
        assert!(!out.skill.data.contains("showAverage"));
        let bd = out.breakdowns.as_ref().ok_or("missing breakdowns")?;
        assert!(bd.get("ActiveEarthquakeLimit").is_some());
        assert!(bd.get("HitTime").is_some());
        assert!(bd.get("HitSpeed").is_some());
    }
    Ok(())
}

#[test]
fn dual_wield_earthquake_caps_hit_rate_from_combined_attack_time() -> Result<(), String> {
    let (bases, mut skills) = dual_mace_data();
    skills[0]["skill_types"] = json!(["Attack", "Melee", "Slam", "DetonatesAfterTime"]);
    skills[0]["stat_sets"][0]["base_mods"] = json!([
        skill_data("hitRateLimitedByDetonation", &json!(true)),
        base_mod("DetonationTime", "BASE", 4.0),
        base_mod("ActiveEarthquakeLimit", "BASE", 4.0),
    ]);
    let fast = calcs_output(
        &json!({ "bases": bases, "skills": skills }),
        DUAL_MACE_ITEMS,
        &gem_slot("DualStrike", false),
        r#"<Input name="customMods" string="200% increased Attack Speed"/>"#,
    )?;
    assert!(num(&fast, "Speed")? > 1.0);
    assert!((num(&fast, "HitSpeed")? - 1.0).abs() < 1e-6);

    let slow = calcs_output(
        &json!({ "bases": bases, "skills": skills }),
        DUAL_MACE_ITEMS,
        &gem_slot("DualStrike", false),
        r#"<Input name="customMods" string="50% reduced Attack Speed"/>"#,
    )?;
    assert!(num(&slow, "Speed")? < 1.0);
    assert!((num(&slow, "HitSpeed")? - num(&slow, "Speed")?).abs() < 1e-6);
    Ok(())
}
