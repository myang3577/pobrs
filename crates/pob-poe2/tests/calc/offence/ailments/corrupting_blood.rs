//! Damage and Full DPS from different sources of Corrupting Blood.

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, map_entry, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;
use serde_json::json;

#[test]
fn bloodbarrier_scales_with_life_and_full_dps_counts_only_the_stronger_source() -> Result<(), String>
{
    let mut bloodbarrier = skill_with_stat_map(
        "BloodbarrierPlayer",
        Some(0.0),
        &["Duration", "DamageOverTime"],
        &[],
        &json!([]),
        &json!({}),
    );
    let mut blood_flag = base_mod("dotIsCorruptingBlood", "FLAG", 1.0);
    blood_flag["value"] = json!(true);
    bloodbarrier["stat_sets"][0]["base_mods"] = json!([blood_flag]);

    let mut stronger = skill_with_stat_map(
        "CorruptedCryTest",
        Some(0.0),
        &["DamageOverTime"],
        &[],
        &json!([{ "key": "base_dot", "value": 1000.0 }]),
        &json!({ "base_dot": map_entry("SkillData", "LIST", Some("PhysicalDot"), 0) }),
    );
    stronger["stat_sets"][0]["base_mods"] = json!([blood_flag]);

    let slots: String = ["BloodbarrierPlayer", "CorruptedCryTest"]
        .map(|id| gem_slot(id, false).replace("<Skill ", "<Skill includeInFullDPS=\"true\" "))
        .concat();
    let config = r#"<Input name="customMods" string="Inflict Corrupted Blood for 5.55 seconds on Block, dealing 55.5% of your maximum Life as Physical damage per second"/>"#;
    let out = eval_simple(&json!([bloodbarrier, stronger]), &slots, config)?;
    let life_damage = (num(&out, "Life")? * 0.555).ceil();
    assert_eq!(num(&out, "CorruptingBloodDPS")?, life_damage);
    assert_eq!(num(&out, "CombinedDPS")?, life_damage);
    assert_eq!(num(&out, "TotalDot")?, 0.0);
    assert_eq!(num(&out, "FullDotDPS")?, 1000.0);
    assert_eq!(num(&out, "FullDPS")?, 1000.0);
    Ok(())
}
