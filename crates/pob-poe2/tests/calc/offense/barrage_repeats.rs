//! The `DPS` multiplier of the repeats of sequential projectile skills.

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;
use serde_json::{Value, json};

fn barrage_skill(types: &[&str], sequential: bool) -> Value {
    let mut skill = skill_with_stat_map(
        "BarrageTest",
        Some(1.0),
        types,
        &["spell", "hit", "projectile"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
        &json!({}),
    );
    let flag = json!({ "name": "SequentialProjectiles", "mod_type": "FLAG", "value": true,
                       "flags": 0, "keyword_flags": 0, "tags": [] });
    let mut mods = vec![
        base_mod("BarrageRepeats", "BASE", 5.0),
        base_mod("BarrageRepeatDamage", "MORE", -48.0),
    ];
    if sequential {
        mods.push(flag);
    }
    skill["stat_sets"][0]["base_mods"] = json!(mods);
    skill
}

fn dps_multiplier(types: &[&str], sequential: bool) -> Result<f64, String> {
    let out = eval_build(
        &json!([barrage_skill(types, sequential)]),
        &json!([]),
        "",
        &gem_slot("BarrageTest", false),
        "",
    )?;
    num(&out, "DpsMultiplier")
}

#[test]
fn barrageable_sequential_skill_gets_the_repeats_multiplier() -> Result<(), String> {
    // Five repeats at 52% damage add 260% more DPS on top of the original attack (3.60x).
    let multiplier = dps_multiplier(&["Spell", "Damage", "Fire", "Barrageable"], true)?;
    assert!((multiplier - 3.6).abs() < 1e-9, "{multiplier}");
    Ok(())
}

#[test]
fn skill_without_barrageable_type_or_sequential_projectiles_gets_none() -> Result<(), String> {
    let plain = dps_multiplier(&["Spell", "Damage", "Fire"], true)?;
    assert!((plain - 1.0).abs() < 1e-9, "{plain}");
    let simultaneous = dps_multiplier(&["Spell", "Damage", "Fire", "Barrageable"], false)?;
    assert!((simultaneous - 1.0).abs() < 1e-9, "{simultaneous}");
    Ok(())
}

#[test]
fn grenade_double_activation_rounds_like_a_more_modifier() -> Result<(), String> {
    let mut skill = skill_with_stat_map(
        "GrenadeTest",
        Some(1.0),
        &["Spell", "Damage", "Fire", "Grenade"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
        &json!({}),
    );
    skill["stat_sets"][0]["base_mods"] = json!([base_mod("GrenadeActivateTwice", "BASE", 3.333)]);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("GrenadeTest", false),
        "",
    )?;
    let multiplier = num(&out, "DpsMultiplier")?;
    assert!((multiplier - 1.03).abs() < 1e-9, "{multiplier}");
    Ok(())
}
