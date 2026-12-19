//! Hit rates, durations, and uses of skills.

use serde_json::json;

use super::{base_mod, bundle_with, calculate, skill_data};
use crate::TestResult;
use crate::calc::fixtures::{START_NODE, assert_close, ticks};

#[test]
fn a_skill_with_its_own_hit_rate_ignores_the_cast_rate() -> TestResult {
    let bundle = bundle_with("VoidSphere", |skill| {
        skill["base_mods"] = json!(skill_data(&[("repeatFrequency", json!(0.4))]));
    })?;
    let out = calculate(&bundle, "VoidSphere", 1)?;
    assert_close(out.stat("HitTime"), 0.4);
    assert_close(out.stat("TotalDPS"), 25.0);
    Ok(())
}

#[test]
fn attached_brands_multiply_the_damage() -> TestResult {
    let bundle = bundle_with("StormBrand", |skill| {
        skill["skill_types"] = json!(["Spell", "Damage", "Brand"]);
        let mut mods = skill_data(&[("repeatFrequency", json!(0.5)), ("duration", json!(5))]);
        mods.push(base_mod("BrandsAttachedLimit", "BASE", &json!(2)));
        skill["base_mods"] = json!(mods);
    })?;
    let out = calculate(&bundle, "StormBrand", 1)?;
    assert_eq!(out.stat("AttachedBrandCount"), 2.0);
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("DPS for 2 attached Brands")
    );
    assert_eq!(out.stat("SkillDPSMultiplier"), 2.0);
    assert_eq!(out.stat("BrandTicks"), 10.0);
    // Two brands that deal 10 damage twice each second.
    assert_close(out.stat("TotalDPS"), 40.0);
    Ok(())
}

#[test]
fn channeled_stages_lengthen_the_hit_time() -> TestResult {
    let bundle = bundle_with("Flameblast", |skill| {
        skill["base_mods"] = json!([base_mod(
            "Multiplier:FlameblastMaxStages",
            "BASE",
            &json!(10)
        )]);
    })?;
    let out = calculate(&bundle, "Flameblast", 1)?;
    assert_close(out.stat("HitTime"), 10.0);
    assert_close(out.stat("TotalDPS"), 1.0);
    Ok(())
}

#[test]
fn incinerate_takes_less_time_for_the_first_stage() -> TestResult {
    let bundle = bundle_with("Incinerate", |skill| {
        skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 2]);
        skill["base_mods"] = json!([base_mod(
            "Multiplier:IncinerateMaxStages",
            "BASE",
            &json!(8)
        )]);
    })?;
    let out = calculate(&bundle, "Incinerate", 2)?;
    assert_close(out.stat("HitTime"), 8.0 - 0.4175);
    Ok(())
}

#[test]
fn average_damage_replaces_the_dps_unless_a_cooldown_gives_the_rate() -> TestResult {
    let show_average = |cooldown: f64| {
        bundle_with("AverageSpell", |skill| {
            skill["base_mods"] = json!(skill_data(&[("showAverage", json!(true))]));
            if cooldown > 0.0 {
                skill["levels"][0]["cooldown"] = json!(cooldown);
            }
        })
    };
    let average = calculate(&show_average(0.0)?, "AverageSpell", 1)?;
    assert_eq!(average.stat("CombinedDPS"), 10.0);
    assert!(average.stats.contains_key("LifeLeechGainPerHit"));
    let limited = calculate(&show_average(3.3)?, "AverageSpell", 1)?;
    assert_close(limited.stat("CombinedDPS"), 10.0 / ticks(3.3));
    Ok(())
}

#[test]
fn secondary_durations_have_an_uptime() -> TestResult {
    let bundle = bundle_with("DurationSpell", |skill| {
        skill["levels"][0]["cooldown"] = json!(3.3);
        skill["base_mods"] = json!(skill_data(&[("durationSecondary", json!(1.65))]));
    })?;
    let out = calculate(&bundle, "DurationSpell", 1)?;
    assert_close(out.stat("DurationSecondary"), ticks(1.65));
    assert_close(
        out.stat("DurationSecondaryUptime"),
        out.stat("DurationSecondary") / out.stat("Cooldown") * 100.0,
    );
    Ok(())
}

#[test]
fn vaal_skills_have_uses_and_prevent_soul_gain() -> TestResult {
    let bundle = bundle_with("VaalSpell", |skill| {
        skill["skill_types"] = json!(["Spell", "Damage", "Vaal"]);
        skill["levels"][0]["vaal_stored_uses"] = json!(1);
        skill["levels"][0]["soul_prevention_duration"] = json!(5);
    })?;
    let out = calculate(&bundle, "VaalSpell", 1)?;
    assert_eq!(out.stat("StoredUses"), 1.0);
    assert_close(out.stat("SoulGainPreventionDuration"), ticks(5.0));
    Ok(())
}

#[test]
fn a_rolled_item_line_that_does_not_parse_keeps_its_highest_roll() -> TestResult {
    use crate::calc::fixtures::eval_bundle;
    use crate::{Gear, Spec, item};

    let mut bundle = bundle_with("AvianSpell", |skill| {
        skill["name"] = json!("Aspect of the Avian");
        skill["base_mods"] = json!(skill_data(&[("durationSecondary", json!(4))]));
    })?;
    bundle.mod_scalability = serde_json::from_value(json!({
        "# seconds to Avian's Flight Duration":
            [{"scalable": true, "formats": ["milliseconds_to_seconds_2dp"]}],
    }))?;
    let duration = |line: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let gear = [Gear {
            slot: "Body Armour",
            text: item("Plate Vest", &[line]),
        }];
        let spec = Spec {
            gear: &gear,
            groups: &super::part_group("AvianSpell", 1),
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("DurationSecondary"))
    };
    // The middle roll reads "0.00 seconds to Avian's Flight Duration", which does not parse, so
    // upstream keeps the line at its highest roll, +2 seconds (`Item.lua:1198, 2561-2571`).
    let line = "{range:0.5}+(-2-2) seconds to Avian's Flight Duration";
    assert_close(duration(line)?, ticks(6.0));
    assert_close(duration("+1 to Strength")?, ticks(4.0));
    Ok(())
}
