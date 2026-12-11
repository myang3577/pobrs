//! Crossbow skills, which fire the ammunition that another skill of the same gem loads.

use super::gem;
use crate::common::builders::{num, weapon_base};
use crate::common::{eval_build_with_gems, skill_def};
use crate::skills::skill_base_mods::base_mod;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

const CROSSBOW: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Crossbow</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";

/// The gem grants the skill that loads the ammunition first, and shows the attack first.
fn eval_bolts(ammo_mods: &[Value]) -> Result<CalcOutput, String> {
    let mut ammo = skill_def(
        "BoltAmmo",
        Some(1.0),
        &["CrossbowAmmoSkill"],
        &[],
        &json!([]),
    );
    ammo["stat_sets"][0]["base_mods"] = json!(ammo_mods);
    ammo["levels"][0]["cost"] = json!({ "Mana": 7.0 });
    let types = ["Attack", "Projectile", "CrossbowSkill"];
    let attack = skill_def(
        "Bolt",
        Some(1.0),
        &types,
        &["attack", "projectile"],
        &json!([]),
    );
    let mut gem = gem(&["BoltAmmo", "Bolt"], false);
    gem["granted_effect_display_order"] = json!([1, 0]);
    eval_build_with_gems(
        &json!([ammo, attack]),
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
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="BoltAmmo" skillId="BoltAmmo" gemId="G/BoltAmmo" level="1" enabled="true"/></Skill>"#,
        "",
    )
}

#[test]
fn attack_is_the_first_skill_of_an_ammunition_gem() -> Result<(), String> {
    let mods = [
        base_mod("CrossbowBoltCount", "BASE", 5.0),
        base_mod("ReloadSpeed", "INC", 50.0),
    ];
    let out = eval_bolts(&mods)?;
    assert_eq!(num(&out, "BoltCount")?, 5.0);
    assert_eq!(num(&out, "ReloadTime")?, 1.0);
    // The attack costs what the ammunition costs.
    assert_eq!(num(&out, "ManaCost")?, 7.0);
    assert!(num(&out, "AverageDamage")? > 0.0);
    Ok(())
}

#[test]
fn ammunition_without_bolts_never_fires() -> Result<(), String> {
    let out = eval_bolts(&[])?;
    assert_eq!(num(&out, "BoltCount")?, 0.0);
    assert_eq!(num(&out, "Speed")?, 0.0);
    Ok(())
}
