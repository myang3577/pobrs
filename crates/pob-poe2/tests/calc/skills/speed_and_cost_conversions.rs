//! Cast speed copied to projectile speed, and the cost per second of totem skills.

use serde_json::json;

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn flag_map(
    stat: &str,
    name: &str,
    mod_type: &str,
    value: &serde_json::Value,
) -> serde_json::Value {
    json!({
        "mods": [mod_json(name, mod_type, value, &json!([]))],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null,
        "stat": stat
    })
}

#[test]
fn cast_speed_modifiers_also_apply_to_projectile_speed() -> Result<(), String> {
    let map = json!({ "speed_link": flag_map("speed_link", "CastSpeedAppliesToProjectileSpeed", "FLAG", &json!(true)) });
    let skill = skill_with_stat_map(
        "Bolt",
        Some(1.0),
        &["Spell", "Projectile"],
        &["spell", "projectile"],
        &json!([{ "key": "speed_link", "value": 1.0 }]),
        &map,
    );
    let line = r#"<Input name="customMods" string="20% increased Cast Speed"/>"#;
    let out = eval_simple(&json!([skill]), &gem_slot("Bolt", false), line)?;
    assert!((num(&out, "ProjectileSpeedMod")? - 1.2).abs() < 1e-9);
    Ok(())
}

#[test]
fn totem_mana_cost_per_second_uses_placement_speed() -> Result<(), String> {
    let mut skill = crate::offence::totems::totem_skill(2.0);
    skill["levels"][0]["cost"] = json!({ "Mana": 30.0 });
    let out = eval_simple(&json!([skill]), &gem_slot("TotemSkill", false), "")?;
    let placement_speed = num(&out, "TotemPlacementSpeed")?;
    let mana_cost = num(&out, "ManaCost")?;
    let expected = mana_cost * placement_speed;
    let got = num(&out, "ManaPerSecondCost")?;
    assert!(
        placement_speed > 0.0 && (got - expected).abs() < 1e-6,
        "placement_speed={placement_speed}, mana_cost={mana_cost}, got={got}"
    );
    Ok(())
}
