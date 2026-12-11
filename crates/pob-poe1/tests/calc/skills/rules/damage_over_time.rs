//! Damage over time that skills deal themselves.

use serde_json::json;

use super::{base_mod, bundle_with, calculate, skill_data};
use crate::TestResult;
use crate::calc::fixtures::assert_close;

#[test]
fn righteous_fire_deals_a_part_of_the_life() -> TestResult {
    let bundle = bundle_with("RighteousFire", |skill| {
        skill["skill_types"] = json!(["Spell", "Fire", "DamageOverTime"]);
        skill["base_mods"] = json!(skill_data(&[("RFLifeMultiplier", json!(0.5))]));
    })?;
    let out = calculate(&bundle, "RighteousFire", 1)?;
    assert_close(out.stat("FireDot"), out.stat("Life") * 0.5);
    assert_close(out.stat("CombinedDPS"), out.stat("FireDot"));
    Ok(())
}

#[test]
fn decay_adds_to_the_damage_over_time() -> TestResult {
    let bundle = bundle_with("DecaySpell", |skill| {
        skill["base_mods"] = json!(skill_data(&[("decay", json!(700))]));
    })?;
    let out = calculate(&bundle, "DecaySpell", 1)?;
    assert_close(out.stat("DecayDPS"), 700.0);
    assert_close(out.stat("CombinedDPS"), 10.0 + 700.0);
    assert_close(out.stat("FullDPS"), 10.0 + 700.0);
    Ok(())
}

#[test]
fn ground_effects_count_once_and_not_as_skill_damage_over_time() -> TestResult {
    for (flag, stat) in [
        ("dotIsBurningGround", "BurningGroundDPS"),
        ("dotIsCausticGround", "CausticGroundDPS"),
        ("dotIsCorruptingBlood", "CorruptingBloodDPS"),
    ] {
        let bundle = bundle_with("GroundSpell", |skill| {
            let mut mods = skill_data(&[("ChaosDot", json!(50))]);
            mods.push(base_mod(flag, "FLAG", &json!(true)));
            skill["base_mods"] = json!(mods);
        })?;
        let out = calculate(&bundle, "GroundSpell", 1)?;
        assert_eq!(out.stat("TotalDot"), 0.0, "{flag}");
        assert_close(out.stat(stat), 50.0);
        assert_close(out.stat("FullDotDPS"), 50.0);
    }
    Ok(())
}

#[test]
fn aura_effect_scales_the_damage_over_time_of_an_aura() -> TestResult {
    let bundle = bundle_with("DeathAura", |skill| {
        skill["skill_types"] = json!(["Spell", "Aura", "DamageOverTime"]);
        let mut mods = skill_data(&[("ChaosDot", json!(50))]);
        mods.push(base_mod("AuraEffect", "INC", &json!(20)));
        skill["base_mods"] = json!(mods);
    })?;
    let out = calculate(&bundle, "DeathAura", 1)?;
    assert_close(out.stat("ChaosDot"), 60.0);
    Ok(())
}
