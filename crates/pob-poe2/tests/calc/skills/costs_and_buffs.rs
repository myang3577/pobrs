//! Energy shield absorption, support mana multipliers, and main buff skills.

use serde_json::json;

use crate::common::builders::{
    buff_tag, eval_fixture, mod_json, num, stat_buff_skill, tree_and_constants,
};
use crate::common::{fire_spell, gem_slot};

const ES_MOD: &str = r#"<CustomModifierBlock title="T" enabled="true">+2000 to maximum Energy Shield</CustomModifierBlock>"#;

#[test]
fn eternal_life_energy_shield_absorbs_bypassed_damage() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("EternalBuff");
    let mods = json!([
        mod_json("EternalLife", "FLAG", &json!(true), &tag),
        mod_json("PhysicalEnergyShieldBypass", "BASE", &json!(50.0), &tag)
    ]);
    let (tree, constants) = tree_and_constants(&[("eternal_life", mods)])?;
    let buff = stat_buff_skill(
        "EternalBuff",
        "eternal_life",
        &constants.skill_stat_map["eternal_life"],
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        "",
        &gem_slot("EternalBuff", true),
        &format!(
            "{ES_MOD}{}",
            ["Physical", "Fire", "Cold", "Lightning", "Chaos"]
                .map(|t| format!(
                    "<Input name=\"enemy{t}Damage\" number=\"{}\"/>",
                    if t == "Physical" { 100 } else { 0 }
                ))
                .join("")
        ),
    )?;
    // The shield takes the bypassed half of each hit, so it adds `ES / (1 - bypass)` to the pool.
    let expected = num(&out, "PhysicalTotalHitPool")? / num(&out, "PhysicalTakenHit")?;
    let hits = num(&out, "NumberOfDamagingHits")?;
    assert!(
        (hits - expected).abs() / expected < 0.02,
        "{hits} vs {expected}"
    );
    Ok(())
}

#[test]
fn support_mana_multiplier_raises_skill_cost() -> Result<(), String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let mut skill = fire_spell("CostSpell", 100.0, 100.0);
    skill["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    let support = json!({
        "id": "CostSupport", "name": "CostSupport", "is_support": true, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": [], "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "level": 1, "level_requirement": 1, "mana_multiplier": 50.0, "cost": {}, "reservation": {} }],
        "stat_sets": [{
            "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [], "stat_map": {},
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    let skills_xml = r#"<Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="CostSpell" skillId="CostSpell" level="1" enabled="true"/>
        <Gem nameSpec="CostSupport" skillId="CostSupport" level="1" enabled="true"/></Skill>"#;
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([skill, support])),
        "",
        skills_xml,
        "",
    )?;
    assert_eq!(num(&out, "ManaCost")?, 30.0);
    Ok(())
}

#[test]
fn main_buff_skill_still_emits_secondary_offence_outputs() -> Result<(), String> {
    let empty = json!([]);
    let mods = json!([mod_json(
        "Damage",
        "INC",
        &json!(10.0),
        &buff_tag("MainBuff")
    )]);
    let (tree, constants) = tree_and_constants(&[("main_buff", mods)])?;
    let buff = stat_buff_skill(
        "MainBuff",
        "main_buff",
        &constants.skill_stat_map["main_buff"],
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        "",
        &gem_slot("MainBuff", false),
        "",
    )?;
    assert_eq!(num(&out, "KnockbackChance")?, 0.0);
    assert!(num(&out, "EnemyStunDuration")? > 0.0);
    Ok(())
}

/// Armour of a build whose buff group sits in `slot`, with the given item set attributes.
fn armour_with_buff_in_slot(slot: &str, item_set_attrs: &str) -> Result<f64, String> {
    let empty = json!([]);
    let mods = json!([mod_json(
        "Armour",
        "BASE",
        &json!(500.0),
        &buff_tag("SetBuff")
    )]);
    let (tree, constants) = tree_and_constants(&[("set_buff", mods)])?;
    let buff = stat_buff_skill("SetBuff", "set_buff", &constants.skill_stat_map["set_buff"]);
    let items = format!(r#"<Items activeItemSet="1"><ItemSet id="1" {item_set_attrs}/></Items>"#);
    let skills = format!(
        r#"{}<Skill enabled="true" slot="{slot}"><Gem nameSpec="SetBuff" skillId="SetBuff" level="1" enabled="true" enableGlobal1="true"/></Skill>"#,
        gem_slot("Idle", false)
    );
    let idle = fire_spell("Idle", 1.0, 2.0);
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([idle, buff])),
        &items,
        &skills,
        "",
    )?;
    num(&out, "Armour")
}

#[test]
fn buff_of_the_other_weapon_set_applies_while_that_set_is_not_in_use() -> Result<(), String> {
    let other = armour_with_buff_in_slot("Weapon 1 Swap", "")?;
    let in_use = armour_with_buff_in_slot("Weapon 1", "")?;
    assert_eq!(other, in_use);
    assert!(other >= 500.0, "{other}");
    let swapped = armour_with_buff_in_slot("Weapon 1 Swap", r#"useSecondWeaponSet="true""#)?;
    assert_eq!(swapped, other);
    Ok(())
}
