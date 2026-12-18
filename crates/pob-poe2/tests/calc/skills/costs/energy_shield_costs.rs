//! Additional Energy Shield costs and Mysticism's spell cost conversion.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, fire_spell, gem_slot};
use crate::skills::skill_base_mods::base_mod;

#[test]
fn mana_cost_as_extra_energy_shield_cost_keeps_the_mana_cost() -> Result<(), String> {
    let mut spell = fire_spell("Spell", 100.0, 100.0);
    spell["levels"][0]["cost"] = json!({ "Mana": 40.0 });
    spell["stat_sets"][0]["base_mods"] =
        json!([base_mod("ManaCostAsEnergyShieldCost", "BASE", 25.0)]);
    let out = eval_simple(&json!([spell]), &gem_slot("Spell", false), "")?;
    assert_eq!(num(&out, "ManaCost")?, 40.0);
    assert_eq!(num(&out, "ESCost")?, 10.0);
    Ok(())
}

#[test]
fn mysticism_transfers_all_spell_mana_costs_and_scales_spell_damage() -> Result<(), String> {
    let mut spell = fire_spell("Spell", 100.0, 100.0);
    spell["levels"][0]["cost"] = json!({
        "Mana": 40.0, "ManaPercent": 12.0, "ManaPerMinute": 180.0, "ManaPercentPerMinute": 240.0
    });
    let group = gem_slot("Spell", false);
    let plain = eval_simple(&json!([spell.clone()]), &group, "")?;
    let mut mysticism = base_mod("Mysticism", "FLAG", 1.0);
    mysticism["value"] = json!(true);
    mysticism["tags"] =
        json!([{ "type": "GlobalEffect", "effectType": "Buff", "effectName": "Mysticism" }]);
    let mut effect = base_mod("MysticismEffect", "INC", 50.0);
    effect["tags"] = mysticism["tags"].clone();
    spell["stat_sets"][0]["base_mods"] = json!([mysticism, effect]);
    let out = eval_simple(&json!([spell]), &group, "")?;
    for (mana, shield, expected) in [
        ("ManaCost", "ESCost", 40.0),
        ("ManaPercentCost", "ESPercentCost", 12.0),
        ("ManaPerSecondCost", "ESPerSecondCost", 3.0),
        ("ManaPercentPerSecondCost", "ESPercentPerSecondCost", 4.0),
    ] {
        assert_eq!(num(&out, mana)?, 0.0);
        assert_eq!(num(&out, shield)?, expected);
    }
    assert_eq!(out.flag("ESPercentHasCost"), Some(true));
    assert!((num(&out, "AverageHit")? / num(&plain, "AverageHit")? - 1.22).abs() < 1e-9);
    Ok(())
}
