//! Runic Ward from modifiers, and the stats that depend on it.

use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, skill_def};
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

/// A modifier that a buff skill gives to the player.
fn buff_mod(name: &str, mod_type: &str, value: &Value) -> Value {
    json!({
        "name": name, "mod_type": mod_type, "value": value, "flags": 0, "keyword_flags": 0,
        "tags": [{ "type": "GlobalEffect", "effectType": "Buff", "effectName": "Ward" }]
    })
}

/// Calculates a spell with `spell_mods` for a character with the buff `buff_mods`.
fn eval(
    spell_mods: &[Value],
    buff_mods: &[Value],
    bases: &Value,
    items: &str,
) -> Result<CalcOutput, String> {
    let mut spell = fire_spell("SpellTest", 10.0, 10.0);
    spell["stat_sets"][0]["base_mods"] = json!(spell_mods);
    let mut buff = skill_def("WardBuff", Some(1.0), &["Buff"], &[], &json!([]));
    buff["stat_sets"][0]["base_mods"] = json!(buff_mods);
    let groups = ["SpellTest", "WardBuff"].map(|id| {
        format!(
            r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true" enableGlobal1="true"/></Skill>"#
        )
    });
    eval_build(&json!([spell, buff]), bases, items, &groups.concat(), "")
}

#[test]
fn ward_adds_to_the_total_pool_and_scales_damage() -> Result<(), String> {
    let ward = [
        buff_mod("Ward", "BASE", &json!(100.0)),
        buff_mod("Ward", "INC", &json!(50.0)),
    ];
    let mut chaos = buff_mod("ChaosMin", "BASE", &json!(1.0));
    chaos["tags"] = json!([{ "type": "PercentStat", "stat": "Ward", "percent": 20.0 }]);
    let none = eval(&[], &[], &json!([]), "")?;
    let out = eval(&[chaos], &ward, &json!([]), "")?;
    assert_eq!(num(&out, "Ward")?, 150.0);
    let pool = |out: &CalcOutput| num(out, "PhysicalTotalPool");
    assert_eq!(pool(&out)? - pool(&none)?, 150.0);
    // The spell adds 20% of the runic ward as chaos damage.
    assert_eq!(num(&out, "ChaosMinBase")?, 30.0);
    Ok(())
}

#[test]
fn mana_regeneration_can_also_recover_ward() -> Result<(), String> {
    let mods = [
        buff_mod("Ward", "BASE", &json!(100.0)),
        buff_mod("ManaRegen", "BASE", &json!(12.0)),
    ];
    let without = eval(&[], &mods, &json!([]), "")?;
    let flag = buff_mod("ManaRegenerationRecoversWard", "FLAG", &json!(true));
    let out = eval(&[], &[&mods[..], &[flag]].concat(), &json!([]), "")?;
    assert_eq!(num(&without, "WardRecovery")?, 0.0);
    let regeneration = num(&out, "ManaRegen")?;
    assert!(regeneration >= 12.0);
    assert!((num(&out, "WardRecovery")? - regeneration).abs() < 0.1);
    Ok(())
}

#[test]
fn body_armour_defences_can_also_be_ward() -> Result<(), String> {
    let mods = [
        buff_mod("ConvertBodyArmourArmourEvasionToWard", "FLAG", &json!(true)),
        buff_mod("BodyArmourArmourEvasionToWardPercent", "BASE", &json!(40.0)),
    ];
    let bases = json!([{
        "implicit_mod_types": [], "name": "Test Coat", "item_type": "Body Armour", "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "armour": {
            "armour_min": 100.0, "armour_max": 100.0, "evasion_min": 50.0, "evasion_max": 50.0,
            "energy_shield_min": 0.0, "energy_shield_max": 0.0, "ward_min": 0.0, "ward_max": 0.0,
            "block_chance": 0.0, "movement_penalty": 0.0
        }
    }]);
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Coat</Item>\
        <ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>";
    let out = eval(&[], &mods, &bases, items)?;
    assert_eq!(num(&out, "Ward")?, 60.0);
    // The character keeps the armour, but the gear total does not show the part that is ward.
    assert_eq!(num(&out, "Armour")?, 100.0);
    assert_eq!(num(&out, "Gear:Armour")?, 60.0);
    Ok(())
}
