//! Cast speed copied to projectile speed, and the cost per second of totem skills.

use serde_json::json;

use crate::common::builders::{eval_fixture, mod_json, num, tree_and_constants, weapon_base};
use crate::common::{eval_simple, gem_slot, map_entry, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;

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
    let mut skill = crate::offense::totems::totem_skill(2.0);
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

#[test]
fn crossbow_totem_cost_per_second_prefers_placement_speed_over_reload() -> Result<(), String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let mut skill = skill_with_stat_map(
        "BoltTotem",
        Some(0.5),
        &["Attack", "CrossbowSkill", "Projectile"],
        &["attack", "hit", "projectile", "totem"],
        &json!([{ "key": "bolts", "value": 4.0 }]),
        &json!({ "bolts": map_entry("CrossbowBoltCount", "BASE", None, 0) }),
    );
    skill["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    skill["stat_sets"][0]["base_mods"] = json!([
        base_mod("ActiveTotemLimit", "BASE", 1.0),
        base_mod("TotemPlacementTime", "BASE", 0.6),
    ]);
    let bases = json!([weapon_base(
        "Test Crossbow",
        "Crossbow",
        10.0,
        5.0,
        2.0,
        Some(1.0)
    )]);
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &bases, &json!([skill])),
        r#"<Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Test Crossbow
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#,
        &gem_slot("BoltTotem", false),
        "",
    )?;
    let reload_cycle = num(&out, "TotalFiringTime")? + num(&out, "EffectiveReloadTime")?;
    let placement_speed = num(&out, "TotemPlacementSpeed")?;
    assert!(reload_cycle > 0.0 && (1.0 / reload_cycle - placement_speed).abs() > 1e-3);
    let expected = num(&out, "ManaCost")? * placement_speed;
    assert!((num(&out, "ManaPerSecondCost")? - expected).abs() < 1e-6);
    Ok(())
}

#[test]
fn crossbow_skill_keeps_own_cost_when_paired_ammo_skill_has_no_cost() -> Result<(), String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let weapon = weapon_base("Test Xbow", "Crossbow", 10.0, 20.0, 1.5, Some(1.0));
    let mut bolt = skill_with_stat_map(
        "BoltSkill",
        Some(1.0),
        &["Attack", "Damage", "CrossbowSkill"],
        &["attack", "hit", "projectile"],
        &json!([]),
        &json!({}),
    );
    bolt["levels"][0]["cost"] = json!({ "Mana": 12.0 });
    let mut ammo = skill_with_stat_map(
        "AmmoSkill",
        Some(1.0),
        &["CrossbowSkill", "CrossbowAmmoSkill"],
        &[],
        &json!([]),
        &json!({}),
    );
    ammo["levels"][0]["cost"] = json!({});
    let gems = json!([{
        "id": "BoltGem",
        "game_id": "BoltGem",
        "name": "BoltSkill",
        "granted_effect_id": "BoltSkill",
        "secondary_granted_effect_id": null,
        "additional_granted_effect_ids": ["AmmoSkill"],
        "granted_effect_display_order": [],
        "is_support": false,
        "natural_max_level": 20,
        "tags": [],
        "req_str": 0, "req_dex": 0, "req_int": 0
    }]);
    let items = r#"<Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Test Xbow</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#;
    let skills_xml = r#"<Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="BoltSkill" gemId="BoltGem" skillId="BoltSkill" level="1" enabled="true"/></Skill>"#;
    let preserved = eval_fixture(
        &tree,
        &constants,
        (&gems, &json!([weapon]), &json!([bolt, ammo.clone()])),
        items,
        skills_xml,
        "",
    )?;
    assert_eq!(num(&preserved, "ManaCost")?, 12.0);

    ammo["levels"][0]["cost"] = json!({ "Mana": 25.0 });
    let overridden = eval_fixture(
        &tree,
        &constants,
        (&gems, &json!([weapon]), &json!([bolt, ammo])),
        items,
        skills_xml,
        "",
    )?;
    assert_eq!(num(&overridden, "ManaCost")?, 25.0);
    Ok(())
}
