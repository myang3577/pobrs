//! Damage in player versus player combat, when the build has the `PvpScaling` input, which no
//! config option sets (`CalcOffence.lua:4857-4950`, `CalcDefence.lua:3552-3596`).

use serde_json::json;

use super::offence_breakdowns::lines;
use crate::common::builders::{mod_json, num};
use crate::common::{calcs_output, fire_spell, gem_slot};

#[test]
fn a_spell_scales_its_hit_for_player_versus_player_combat() -> Result<(), String> {
    let mut bolt = fire_spell("Bolt", 100.0, 100.0);
    // The `multiplierPvpDamage` option of upstream, 70%.
    bolt["stat_sets"][0]["base_mods"] = json!([mod_json(
        "PvpDamageMultiplier",
        "MORE",
        &json!(-30.0),
        &json!([])
    )]);
    let data = json!({ "skills": [bolt] });
    let group = gem_slot("Bolt", false);
    let pvp = r#"<Input name="PvpScaling" boolean="true"/>
        <Input name="multiplierPvpTvalueOverride" number="500"/>"#;
    let out = calcs_output(&data, "", &group, pvp)?;
    // Upstream's Fireball with these inputs: a hit of 163.955 fire damage each 0.5 seconds is
    // (163.955 / (0.5 * 150)) ^ 0.55 * 0.5 * 150 * 0.7 = 80.7187.
    let hit = num(&out, "AverageHit")?;
    let scaled = (hit / 0.5 / 150.0).powf(0.55) * 0.5 * 150.0 * 0.7;
    assert!((num(&out, "PvpAverageHit")? - scaled).abs() < 1e-9);
    let damage = scaled * num(&out, "HitChance")? / 100.0;
    assert!((num(&out, "PvpAverageDamage")? - damage).abs() < 1e-9);
    let dps = damage * num(&out, "Speed")?;
    assert!((num(&out, "PvpTotalDPS")? - dps).abs() < 1e-9);
    assert!(num(&out, "PvPTotalTakenHit")? > 0.0);
    for flag in ["isPvP", "notAttackPvP", "notAveragePvP"] {
        assert!(out.skill.has_flag(flag), "{flag}");
    }
    let average = lines(&out, "PvpAverageHit")?;
    assert_eq!(average[2], "(M= 150.0 for ele)(E= 0.55 for ele)");
    assert_eq!(average.len(), 6);
    let total = lines(&out, "PvpTotalDPS")?;
    assert!(total[0].ends_with(" ^8(average pvp hit)"), "{total:?}");
    assert!(lines(&out, "PvPTotalTakenHit")?[0].starts_with("Pvp Formula is"));

    let plain = calcs_output(&data, "", &group, "")?;
    for stat in ["PvpAverageHit", "PvpTotalDPS", "PvPTotalTakenHit"] {
        assert_eq!(plain.number(stat), None, "{stat}");
    }
    assert!(!plain.skill.has_flag("isPvP"));
    Ok(())
}
