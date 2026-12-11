//! Skill flags of skills, parts, and weapons.

use serde_json::json;

use super::{bundle_with, calculate_with, skill_data};
use crate::calc::fixtures::{START_NODE, eval_bundle, rusted_sword, set_skill_data};
use crate::{Gear, Spec, TestResult, data, item};

#[test]
fn area_damage_needs_the_area_flag_of_the_selected_part() -> TestResult {
    let bundle = bundle_with("PartSpell", |skill| {
        skill["skill_types"] = json!(["Spell", "Damage", "Area"]);
        skill["parts"] = json!([
            { "name": "Projectile", "flags": { "area": false } },
            { "name": "Explosion", "flags": { "area": true } },
        ]);
    })?;
    for (part, damage) in [(1, 10.0), (2, 20.0)] {
        let lines = &["100% increased Area Damage"];
        let out = calculate_with(&bundle, "PartSpell", part, lines)?;
        assert_eq!(out.stat("FireHitAverage"), damage, "part {part}");
    }
    Ok(())
}

#[test]
fn attacks_that_cannot_be_evaded_always_hit() -> TestResult {
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &[r#"<Input name="enemyEvasion" number="100000"/>"#],
        ..Spec::default()
    };
    let mut bundle = data()?;
    let plain = eval_bundle(&spec, &[START_NODE], &bundle)?;
    assert!(plain.stat("HitChance") < 100.0);
    set_skill_data(&mut bundle, "TestStrike", "cannotBeEvaded", &json!(true))?;
    let sure = eval_bundle(&spec, &[START_NODE], &bundle)?;
    assert_eq!(sure.stat("HitChance"), 100.0);
    Ok(())
}

#[test]
fn shield_attacks_use_the_attack_time_of_the_gem_and_need_a_shield() -> TestResult {
    let mut bundle = data()?;
    let strike = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    strike.stat_sets[0]
        .base_flags
        .push("shieldAttack".to_owned());
    strike.levels[0].attack_time = Some(500.0);
    strike.levels[0].crit_chance = Some(5.0);
    strike.base_mods = serde_json::from_value(json!(skill_data(&[
        ("setOffHandPhysicalMin", json!(100)),
        ("setOffHandPhysicalMax", json!(100)),
    ])))?;
    let run = |slot: &'static str, base: &str| {
        let gear = [Gear {
            slot,
            text: item(base, &["Quality: 0"]),
        }];
        let spec = Spec {
            gear: &gear,
            skill: true,
            ..Spec::default()
        };
        eval_bundle(&spec, &[START_NODE], &bundle)
    };
    let armed = run("Weapon 2", "Buckler")?;
    assert_eq!(armed.stat("Speed"), 2.0);
    assert_eq!(armed.stat("OffHand.PhysicalMinBase"), 100.0);
    assert_eq!(armed.stat("PreEffectiveCritChance"), 5.0);
    let unarmed = run("Weapon 1", "Rusted Sword")?;
    assert_eq!(unarmed.stat("CombinedDPS"), 0.0);
    Ok(())
}

#[test]
fn a_skill_with_a_fixed_time_has_no_cast_rate() -> TestResult {
    for (fixed, has_rate) in [(false, true), (true, false)] {
        let bundle = bundle_with("Blink", |skill| {
            if fixed {
                skill["base_mods"] = json!(skill_data(&[("fixedCastTime", json!(true))]));
            }
        })?;
        let out = calculate_with(&bundle, "Blink", 1, &[])?;
        assert_eq!(out.stat("Speed"), 1.0);
        assert_eq!(out.stats.contains_key("CastRate"), has_rate, "{fixed}");
    }
    Ok(())
}

#[test]
fn a_skill_that_shows_its_average_damage_gains_leech_per_hit() -> TestResult {
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let mut bundle = data()?;
    let plain = eval_bundle(&spec, &[START_NODE], &bundle)?;
    assert!(plain.stats.contains_key("LifeLeechGainRate"));
    set_skill_data(&mut bundle, "TestStrike", "showAverage", &json!(true))?;
    let average = eval_bundle(&spec, &[START_NODE], &bundle)?;
    assert!(average.stats.contains_key("LifeLeechGainPerHit"));
    assert!(!average.stats.contains_key("LifeLeechGainRate"));
    Ok(())
}
