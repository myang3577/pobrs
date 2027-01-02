//! Aura skills output the aura effect modifier: aura effect and magnitude.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;

fn aura_skill(types: &[&str]) -> Value {
    let entry = |name: &str| {
        json!({
            "mods": [mod_json(name, "INC", &Value::Null, &json!([]))],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        })
    };
    skill_with_stat_map(
        "TestAura",
        Some(1.0),
        types,
        &["spell"],
        &json!([
            { "key": "aura_effect", "value": 20.0 },
            { "key": "magnitude", "value": 50.0 }
        ]),
        &json!({ "aura_effect": entry("AuraEffect"), "magnitude": entry("Magnitude") }),
    )
}

#[test]
fn aura_skill_outputs_the_aura_effect_and_magnitude_modifier() -> Result<(), String> {
    let skills = json!([aura_skill(&["Spell", "Aura"])]);
    let out = eval_simple(&skills, &gem_slot("TestAura", false), "")?;
    assert!((num(&out, "AuraEffectMod")? - 1.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn other_skills_output_no_aura_effect_modifier() -> Result<(), String> {
    let skills = json!([aura_skill(&["Spell"])]);
    let out = eval_simple(&skills, &gem_slot("TestAura", false), "")?;
    assert!(num(&out, "AuraEffectMod").is_err());
    Ok(())
}

#[test]
fn modifiers_of_planted_banners_apply_to_the_character() -> Result<(), String> {
    let resistance = |planted: bool| -> Result<f64, String> {
        let mut banner = aura_skill(&["Spell", "Aura", "Banner"]);
        let mut aura = base_mod("Evasion", "INC", 1.0);
        aura["tags"] = json!([{ "type": "GlobalEffect", "effectType": "Aura" }]);
        let mut mods = vec![aura];
        if planted {
            mods.push(base_mod("Condition:BannerPlanted", "BASE", 1.0));
            mods[1]["mod_type"] = json!("FLAG");
            mods[1]["value"] = json!(true);
        }
        banner["stat_sets"][0]["base_mods"] = json!(mods);
        let config = r#"<Input name="customMods" string="Banners also grant +10% to all Elemental Resistances for affected targets"/>"#;
        let out = eval_simple(&json!([banner]), &gem_slot("TestAura", true), config)?;
        num(&out, "FireResist")
    };
    // The aura effect is 20% and its magnitude 50%.
    assert_eq!(resistance(true)? - resistance(false)?, 18.0);
    Ok(())
}
