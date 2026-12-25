//! Energy shield absorption, support mana multipliers, main buff skills, and the effect of buffs.

use serde_json::json;

use crate::common::builders::{
    buff_tag, eval_fixture, mod_json, num, stat_buff_skill, stat_mod, tree_and_constants,
};
use crate::common::{eval_simple, fire_spell, gem_slot, skill_with_stat_map};

const ES_MOD: &str = r#"<CustomModifierBlock title="T" enabled="true">+2000 to maximum Energy Shield</CustomModifierBlock>"#;

#[test]
fn eternal_life_energy_shield_absorbs_bypassed_damage() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("EternalBuff");
    let (tree, constants) = tree_and_constants(&[])?;
    let buff = stat_buff_skill(
        "EternalBuff",
        &[
            (1.0, stat_mod("EternalLife", "FLAG", &tag)),
            (50.0, stat_mod("PhysicalEnergyShieldBypass", "BASE", &tag)),
        ],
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

fn support_skill(id: &str, name: &str, mana_multiplier: f64) -> serde_json::Value {
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": name, "is_support": true, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": [], "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "mana_multiplier": mana_multiplier, "cost": {}, "reservation": {} }],
        "stat_sets": [{
            "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [], "stat_map": {},
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    })
}

#[test]
fn support_mana_multiplier_raises_skill_cost() -> Result<(), String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let mut skill = fire_spell("CostSpell", 100.0, 100.0);
    skill["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    let support = support_skill("CostSupport", "CostSupport", 50.0);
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
fn main_buff_skill_still_emits_secondary_offense_outputs() -> Result<(), String> {
    let empty = json!([]);
    let damage = stat_mod("Damage", "INC", &buff_tag("MainBuff"));
    let (tree, constants) = tree_and_constants(&[])?;
    let buff = stat_buff_skill("MainBuff", &[(10.0, damage)]);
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

/// Armor of a build whose buff group uses weapon set `set`, with the given item set attributes.
fn armor_with_buff_in_set(set: u32, item_set_attrs: &str) -> Result<f64, String> {
    let empty = json!([]);
    let armor = stat_mod("Armour", "BASE", &buff_tag("SetBuff"));
    let (tree, constants) = tree_and_constants(&[])?;
    let buff = stat_buff_skill("SetBuff", &[(500.0, armor)]);
    let items = format!(r#"<Items activeItemSet="1"><ItemSet id="1" {item_set_attrs}/></Items>"#);
    let skills = format!(
        r#"{}<Skill enabled="true" set1="{}" set2="{}"><Gem nameSpec="SetBuff" skillId="SetBuff" level="1" enabled="true" enableGlobal1="true"/></Skill>"#,
        gem_slot("Idle", false),
        set == 1,
        set == 2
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
    let other = armor_with_buff_in_set(2, "")?;
    let in_use = armor_with_buff_in_set(1, "")?;
    assert_eq!(other, in_use);
    assert!(other >= 500.0, "{other}");
    let swapped = armor_with_buff_in_set(2, r#"useSecondWeaponSet="true""#)?;
    assert_eq!(swapped, other);
    Ok(())
}

fn eternal_life_warning_fixture(
    with_eternal_life: bool,
    skills_xml: &str,
) -> Result<Option<bool>, String> {
    let empty = json!([]);
    let tag = buff_tag("EternalFlag");
    let stats = if with_eternal_life {
        vec![(1.0, stat_mod("EternalLife", "FLAG", &tag))]
    } else {
        Vec::new()
    };
    let (tree, constants) = tree_and_constants(&[])?;
    let buff = stat_buff_skill("EternalFlag", &stats);
    let mut main_free = fire_spell("MainFree", 10.0, 20.0);
    main_free["levels"][0]["cost"] = json!({ "Mana": 10.0 });
    let mut life_spell = fire_spell("LifeSpell", 10.0, 20.0);
    life_spell["levels"][0]["cost"] = json!({ "Life": 25.0 });
    let blasphemy = support_skill("SupportBlasphemyPlayer", "Blasphemy", 0.0);
    let full_skills = format!(
        r#"{skills_xml}<Skill enabled="true"><Gem nameSpec="EternalFlag" skillId="EternalFlag" level="1" enabled="true" enableGlobal1="true"/></Skill>"#
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (
            &empty,
            &empty,
            &json!([main_free, life_spell, blasphemy, buff]),
        ),
        "",
        &full_skills,
        ES_MOD,
    )?;
    Ok(out.flag("EternalLifeWarning"))
}

fn skill_group_xml(is_main: bool, gems: &[(&str, &str)]) -> String {
    use std::fmt::Write as _;

    let attr = if is_main {
        r#" mainActiveSkill="1""#
    } else {
        ""
    };
    let mut body = String::new();
    for (name, id) in gems {
        let _ = write!(
            body,
            r#"<Gem nameSpec="{name}" skillId="{id}" level="1" enabled="true"/>"#
        );
    }
    format!(r#"<Skill{attr} enabled="true">{body}</Skill>"#)
}

#[test]
fn eternal_life_warning_checks_non_main_skills_and_skips_blasphemy() -> Result<(), String> {
    let main_free = skill_group_xml(true, &[("MainFree", "MainFree")]);
    let secondary_life = format!(
        "{main_free}{}",
        skill_group_xml(false, &[("LifeSpell", "LifeSpell")])
    );
    assert_eq!(eternal_life_warning_fixture(false, &secondary_life)?, None);
    assert_eq!(
        eternal_life_warning_fixture(true, &secondary_life)?,
        Some(true)
    );

    let blasphemy_secondary = format!(
        "{main_free}{}",
        skill_group_xml(
            false,
            &[
                ("LifeSpell", "LifeSpell"),
                ("Blasphemy", "SupportBlasphemyPlayer"),
            ],
        )
    );
    assert_eq!(
        eternal_life_warning_fixture(true, &blasphemy_secondary)?,
        Some(false)
    );

    let blasphemy_main = skill_group_xml(
        true,
        &[
            ("LifeSpell", "LifeSpell"),
            ("Blasphemy", "SupportBlasphemyPlayer"),
        ],
    );
    // The only other skill (`EternalFlag`) has no base cost, so no skill emits `LifeCost`.
    assert_eq!(eternal_life_warning_fixture(true, &blasphemy_main)?, None);
    Ok(())
}

/// `ModFlag.Spell`.
const SPELL: u64 = 2;

#[test]
fn extra_damage_buff_with_a_mana_cost_threshold_needs_a_mana_cost() -> Result<(), String> {
    let buff = json!({
        "name": "DamageGainAsLightning", "mod_type": "BASE", "value": null,
        "flags": SPELL, "keyword_flags": 0, "tags": [
            { "type": "GlobalEffect", "effectType": "Buff" },
            { "type": "StatThreshold", "stat": "ManaCost", "threshold": 1 }
        ]
    });
    let (tree, constants) = tree_and_constants(&[])?;
    let tempest = stat_buff_skill("Tempest", &[(50.0, buff)]);
    let empty = json!([]);
    let lightning = |cost: f64| -> Result<f64, String> {
        let mut spell = fire_spell("Spell", 100.0, 100.0);
        spell["levels"][0]["cost"] = json!({ "Mana": cost });
        let gems = format!("{}{}", gem_slot("Spell", false), gem_slot("Tempest", true));
        let out = eval_fixture(
            &tree,
            &constants,
            (&empty, &empty, &json!([spell, tempest])),
            "",
            &gems,
            r#"<Input name="enemyIsBoss" string="None"/>"#,
        )?;
        num(&out, "LightningStoredHitAvg")
    };
    assert_eq!(lightning(0.0)?, 0.0);
    assert_eq!(lightning(20.0)?, 50.0);
    Ok(())
}

/// Stat map entry that gives one modifier `name` with `tags`.
fn stat_entry(name: &str, tags: &serde_json::Value) -> serde_json::Value {
    json!({
        "mods": [mod_json(name, "INC", &serde_json::Value::Null, tags)],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    })
}

/// Accuracy of a build whose buff skill has 50% increased buff effect and its own 10% increased
/// Accuracy buff. `supported` adds a support whose buff gives 30% increased Accuracy.
fn accuracy_with_buffs(supported: bool) -> Result<f64, String> {
    let buff = skill_with_stat_map(
        "Buffy",
        Some(1.0),
        &["Buff", "Persistent"],
        &["spell"],
        &json!([{ "key": "buff_effect", "value": 50.0 }, { "key": "own_buff", "value": 10.0 }]),
        &json!({
            "buff_effect": stat_entry("BuffEffect", &json!([])),
            "own_buff": stat_entry("Accuracy", &buff_tag("Buffy")),
        }),
    );
    let mut support = support_skill("Prec", "Prec", 0.0);
    support["stat_sets"][0]["constant_stats"] = json!([{ "key": "precision", "value": 30.0 }]);
    support["stat_sets"][0]["stat_map"] =
        json!({ "precision": stat_entry("Accuracy", &buff_tag("Precision I")) });
    let support_gem = if supported {
        r#"<Gem nameSpec="Prec" skillId="Prec" level="1" enabled="true"/>"#
    } else {
        ""
    };
    let skills_xml = format!(
        r#"{}<Skill enabled="true"><Gem nameSpec="Buffy" skillId="Buffy" level="1" enabled="true"/>{support_gem}</Skill>"#,
        gem_slot("Bolt", false)
    );
    let skills = json!([fire_spell("Bolt", 1.0, 1.0), buff, support]);
    let config = r#"<Input name="customMods" string="+1000 to Accuracy Rating"/>"#;
    num(&eval_simple(&skills, &skills_xml, config)?, "Accuracy")
}

#[test]
fn only_the_buff_of_the_active_skill_reads_the_buff_effect_of_the_skill() -> Result<(), String> {
    // The 10% of the skill's own buff becomes 15%. The 30% of the support's buff stays 30%: it
    // reads the modifiers of the player (`CalcPerform.lua:2205-2212`).
    let ratio = accuracy_with_buffs(true)? / accuracy_with_buffs(false)?;
    assert!((ratio - 1.45 / 1.15).abs() < 0.002, "ratio {ratio}");
    Ok(())
}

#[test]
fn skill_without_base_cost_ignores_added_costs_but_zero_cost_keeps_them() -> Result<(), String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let cost_with = |cost: serde_json::Value| {
        let mut spell = fire_spell("AddedCostSpell", 100.0, 100.0);
        spell["levels"][0]["cost"] = cost;
        spell["stat_sets"][0]["base_mods"] =
            json!([mod_json("ManaCostBase", "BASE", &json!(15.0), &json!([]))]);
        eval_fixture(
            &tree,
            &constants,
            (&empty, &empty, &json!([spell])),
            "",
            &gem_slot("AddedCostSpell", false),
            "",
        )
    };
    let no_cost = cost_with(json!({}))?;
    assert_eq!(no_cost.number("ManaCost"), None);

    let zero_cost = cost_with(json!({ "Mana": 0.0 }))?;
    assert_eq!(num(&zero_cost, "ManaCost")?, 15.0);
    Ok(())
}
