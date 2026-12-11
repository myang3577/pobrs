//! Config options of single skills, with the names that upstream saves in a build.

use serde_json::{Value, json};

use super::{CalcResult, base_mod, bundle_with, calculate, calculate_configured, skill_data};
use crate::TestResult;
use crate::calc::fixtures::assert_close;

/// Calculates the second part of a skill with these `baseMods` and the config input `name`.
fn configured(id: &str, mods: &[Value], name: &str, value: f64) -> CalcResult {
    let bundle = bundle_with(id, |skill| {
        skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 2]);
        skill["base_mods"] = json!(mods);
    })?;
    let input = format!(r#"<Input name="{name}" number="{value}"/>"#);
    calculate_configured(&bundle, id, 2, &input)
}

/// A `baseMods` entry with a multiplier.
fn multiplied(name: &str, mod_type: &str, value: f64, multiplier: &str) -> Value {
    let mut entry = base_mod(name, mod_type, &json!(value));
    entry["tags"] = json!([{ "type": "Multiplier", "var": multiplier }]);
    entry
}

#[test]
fn trauma_stacks() -> TestResult {
    let mods = [
        base_mod("HasTrauma", "FLAG", &json!(true)),
        base_mod("TraumaSelfDamageTakenLife", "BASE", &json!(194)),
    ];
    let out = configured("TraumaStrike", &mods, "traumaStacks", 20.0)?;
    // Upstream gives 3,880 for Boneshatter at level 20 without mitigation.
    assert_close(out.stat("SelfHitDamage"), 3880.0);
    Ok(())
}

#[test]
fn rage_that_rage_vortex_sacrifices() -> TestResult {
    let mut mods = skill_data(&[("MaxRageVortexSacrificePercentage", json!(50))]);
    mods.push(multiplied("Damage", "INC", 10.0, "RageSacrificed"));
    let hit = |count: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let out = configured("RageVortex", &mods, "sacrificedRageCount", count)?;
        Ok(out.stat("AverageHit"))
    };
    // Half of the maximum of 30 rage, unless the config has a lower number.
    assert_close(hit(0.0)?, 10.0 * 2.5);
    assert_close(hit(5.0)?, 10.0 * 1.5);
    assert_close(hit(50.0)?, 10.0 * 2.5);
    Ok(())
}

#[test]
fn expired_duration_of_wave_of_conviction() -> TestResult {
    let mut mods = skill_data(&[("duration", json!(1)), ("ChaosDot", json!(100))]);
    mods.push(base_mod(
        "WaveOfConvictionDurationDotMulti",
        "INC",
        &json!(2),
    ));
    for (expired, multiplier) in [(0.0, 1.0), (50.0, 1.1), (150.0, 1.2)] {
        let name = "multiplierWoCExpiredDuration";
        let out = configured("WaveOfConviction", &mods, name, expired)?;
        assert_close(out.stat("ChaosDot"), 100.0 * multiplier);
    }
    Ok(())
}

#[test]
fn missing_unreserved_mana_for_manabond() -> TestResult {
    let mods = skill_data(&[("ManabondMissingManaGainPercent", json!(100))]);
    for (percent, share) in [(30.0, 0.3), (150.0, 1.0)] {
        let name = "manabondMissingUnreservedManaPercentage";
        let out = configured("Manabond", &mods, name, percent)?;
        let added = (out.stat("ManaUnreserved") * share).floor();
        assert!(added > 0.0);
        assert_close(out.stat("AverageHit"), 10.0 + added);
    }
    Ok(())
}

#[test]
fn summoned_totems() -> TestResult {
    let bundle = bundle_with("TotemSpell", |skill| {
        skill["stat_sets"][0]["base_flags"] = json!(["spell", "totem"]);
        let mut per_totem = base_mod("Damage", "INC", &json!(10));
        per_totem["tags"] = json!([{ "type": "PerStat", "stat": "TotemsSummoned" }]);
        skill["base_mods"] = json!([base_mod("ActiveTotemLimit", "BASE", &json!(4)), per_totem]);
    })?;
    let all = calculate(&bundle, "TotemSpell", 1)?;
    assert_eq!(all.stat("TotemsSummoned"), 5.0);
    assert_close(all.stat("AverageHit"), 15.0);
    let input = r#"<Input name="TotemsSummoned" number="2"/>"#;
    let two = calculate_configured(&bundle, "TotemSpell", 1, input)?;
    assert_eq!(two.stat("TotemsSummoned"), 2.0);
    assert_eq!(two.stat("ActiveTotemLimit"), 5.0);
    assert_close(two.stat("AverageHit"), 12.0);
    Ok(())
}

#[test]
fn wait_for_all_seals_of_unleash() -> TestResult {
    let bundle = bundle_with("SealSpell", |skill| {
        skill["skill_types"] = json!(["Spell", "Damage", "CanRapidFire"]);
        skill["levels"][0]["cost"] = json!({ "Mana": 10 });
        skill["base_mods"] = json!([
            base_mod("HasSeals", "FLAG", &json!(true)),
            base_mod("SealGainFrequency", "BASE", &json!(0.71)),
            base_mod("SealCount", "BASE", &json!(3)),
            base_mod("SealRepeatPenalty", "MORE", &json!(-50)),
        ]);
    })?;
    let wait = |value: bool| {
        let input = format!(r#"<Input name="waitForMaxSeals" boolean="{value}"/>"#);
        calculate_configured(&bundle, "SealSpell", 1, &input)
    };
    let cast = wait(false)?;
    assert_close(cast.stat("TotalDPS"), 10.0 * (1.0 + 1.0 / 0.71 / 1.1 * 0.5));
    assert_close(cast.stat("ManaPerSecondCost"), 10.0);
    let burst = wait(true)?;
    assert_close(burst.stat("HitTime"), 2.13);
    assert_close(burst.stat("TotalDPS"), 10.0 * (1.0 + 3.0 * 0.5) / 2.13);
    // Upstream multiplies the cost by the time between two bursts.
    assert_close(burst.stat("ManaPerSecondCost"), 10.0 * 2.13);
    Ok(())
}
