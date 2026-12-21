//! Crossbow skills, which fire the ammunition that another skill of the same gem loads.

use super::{gem, skill_data};
use crate::common::builders::{mod_json, num, weapon_base};
use crate::common::{eval_build_with_gems, skill_def, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

const CROSSBOW: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Crossbow</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";

/// The skill that loads the ammunition, with its `mods`.
fn ammo_skill(mods: &[Value]) -> Value {
    let mut ammo = skill_def(
        "BoltAmmo",
        Some(1.0),
        &["CrossbowAmmoSkill"],
        &[],
        &json!([]),
    );
    ammo["stat_sets"][0]["base_mods"] = json!(mods);
    ammo
}

fn eval_bolts(ammo_mods: &[Value], support_mods: &[Value]) -> Result<CalcOutput, String> {
    let mut ammo = ammo_skill(ammo_mods);
    ammo["levels"][0]["cost"] = json!({ "Mana": 7.0 });
    let mut support = support(&json!([]), &json!({}));
    support["stat_sets"][0]["base_mods"] = json!(support_mods);
    eval_gem(&ammo, &support, &[], "")
}

fn support(stats: &Value, stat_map: &Value) -> Value {
    let mut support = skill_with_stat_map("BoltSupport", None, &[], &[], stats, stat_map);
    support["is_support"] = json!(true);
    support
}

/// The gem grants the skill that loads the ammunition first, and shows the attack first.
fn eval_gem(
    ammo: &Value,
    support: &Value,
    attack_mods: &[Value],
    config: &str,
) -> Result<CalcOutput, String> {
    let types = ["Attack", "Projectile", "CrossbowSkill"];
    let mut attack = skill_def(
        "Bolt",
        Some(1.0),
        &types,
        &["attack", "projectile"],
        &json!([]),
    );
    attack["stat_sets"][0]["base_mods"] = json!(attack_mods);
    let mut gem = gem(&["BoltAmmo", "Bolt"], false);
    gem["granted_effect_display_order"] = json!([1, 0]);
    eval_build_with_gems(
        &json!([ammo, attack, support]),
        &json!([gem]),
        &json!([weapon_base(
            "Test Crossbow",
            "Crossbow",
            10.0,
            5.0,
            2.0,
            Some(1.5)
        )]),
        CROSSBOW,
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="BoltAmmo" skillId="BoltAmmo" gemId="G/BoltAmmo" level="1" enabled="true"/>
        <Gem nameSpec="BoltSupport" skillId="BoltSupport" level="1" enabled="true"/></Skill>"#,
        config,
    )
}

#[test]
fn attack_is_the_first_skill_of_an_ammunition_gem() -> Result<(), String> {
    let mods = [
        base_mod("CrossbowBoltCount", "BASE", 5.0),
        base_mod("ReloadSpeed", "INC", 50.0),
    ];
    let out = eval_bolts(&mods, &[])?;
    assert_eq!(num(&out, "BoltCount")?, 5.0);
    assert_eq!(num(&out, "ReloadTime")?, 1.0);
    // The attack costs what the ammunition costs.
    assert_eq!(num(&out, "ManaCost")?, 7.0);
    assert!(num(&out, "AverageDamage")? > 0.0);
    Ok(())
}

#[test]
fn ammunition_without_bolts_never_fires() -> Result<(), String> {
    let out = eval_bolts(&[], &[])?;
    assert_eq!(num(&out, "BoltCount")?, 0.0);
    assert_eq!(num(&out, "Speed")?, 0.0);
    Ok(())
}

#[test]
fn support_of_the_ammunition_and_of_the_attack_counts_one_time() -> Result<(), String> {
    let ammo = [base_mod("CrossbowBoltCount", "BASE", 5.0)];
    let support = [
        base_mod("CrossbowBoltCount", "BASE", 1.0),
        base_mod("ReloadSpeed", "MORE", -25.0),
    ];
    let out = eval_bolts(&ammo, &support)?;
    assert_eq!(num(&out, "BoltCount")?, 6.0);
    assert_eq!(num(&out, "ReloadTime")?, 2.0);
    Ok(())
}

#[test]
fn damage_for_each_reloaded_bolt_uses_the_reload_cycle() -> Result<(), String> {
    let ammo = [base_mod("CrossbowBoltCount", "BASE", 5.0)];
    let mut per_bolt = base_mod("Damage", "MORE", 10.0);
    per_bolt["tags"] = json!([{ "type": "Multiplier", "var": "BoltsReloadedPastFourSeconds" }]);
    let plain = eval_bolts(&ammo, &[])?;
    let cycle = num(&plain, "TotalFiringTime")? + num(&plain, "ReloadTime")?;
    let bolts = (5.0 * 4.0 / cycle).floor();
    let more = num(
        &eval_bolts(&ammo, &[per_bolt])?,
        "PhysicalStoredCombinedAvg",
    )? / num(&plain, "PhysicalStoredCombinedAvg")?;
    assert!((more - (1.0 + bolts / 10.0)).abs() < 1e-9, "{more}");
    Ok(())
}

fn stat_map(mods: &Value) -> Value {
    json!({ "mods": [mods], "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null })
}

#[test]
fn support_that_raises_the_level_of_the_attack_also_raises_the_one_of_the_ammunition()
-> Result<(), String> {
    let bolts = mod_json("CrossbowBoltCount", "BASE", &Value::Null, &json!([]));
    let mut ammo = skill_with_stat_map(
        "BoltAmmo",
        Some(1.0),
        &["CrossbowAmmoSkill"],
        &[],
        &json!([]),
        &json!({ "bolts": stat_map(&bolts) }),
    );
    ammo["stat_sets"][0]["stat_keys"] = json!(["bolts"]);
    ammo["stat_sets"][0]["levels"] = json!([
        { "level": 1, "actor_level": 1.0, "stat_interpolation": [1], "values": [5.0] },
        { "level": 2, "actor_level": 2.0, "stat_interpolation": [1], "values": [6.0] }
    ]);
    let mut second = ammo["levels"][0].clone();
    second["level"] = json!(2);
    ammo["levels"] = json!([ammo["levels"][0], second]);
    let property = json!({ "keyword": "grants_active_skill", "key": "level" });
    let level = mod_json("SupportedGemProperty", "LIST", &property, &json!([]));
    let mut support = support(
        &json!([{ "key": "level", "value": 1.0 }]),
        &json!({ "level": stat_map(&level) }),
    );
    // The support does not support the skill that loads the ammunition.
    support["require_skill_types"] = json!(["Projectile"]);
    assert_eq!(num(&eval_gem(&ammo, &support, &[], "")?, "BoltCount")?, 6.0);
    Ok(())
}

/// The game data of many crossbow attacks shows the average hit. The hands calculate their leech
/// with one instance of it, and the skill then shows its damage per second
/// (`CalcOffence.lua:4840`, `:5130-5133`).
#[test]
fn shown_average_of_a_crossbow_attack_gives_its_hand_one_leech_instance() -> Result<(), String> {
    let ammo = ammo_skill(&[base_mod("CrossbowBoltCount", "BASE", 5.0)]);
    let support = support(&json!([]), &json!({}));
    let leech = r#"<Input name="customMods" string="Leech 5% of Physical Damage as Life"/>"#;
    let rate = eval_gem(&ammo, &support, &[], leech)?;
    let instances = num(&rate, "MainHand.LifeLeechInstances")?;
    assert!(
        instances > 0.0 && (instances - 1.0).abs() > 1e-3,
        "{instances}"
    );
    let shown = [skill_data("showAverage", &json!(true))];
    let average = eval_gem(&ammo, &support, &shown, leech)?;
    assert_eq!(num(&average, "MainHand.LifeLeechInstances")?, 1.0);
    assert_eq!(num(&average, "LifeLeechInstances")?, 1.0);
    // The skill shows its damage per second, so it gains leech per second.
    assert!(num(&average, "LifeLeechGainRate")? > 0.0);
    assert_eq!(num(&average, "TotalDPS")?, num(&rate, "TotalDPS")?);
    Ok(())
}
