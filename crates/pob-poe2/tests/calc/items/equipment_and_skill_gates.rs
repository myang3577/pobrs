//! Main skill selection, flask and charm gates, cooldowns, and ring rules.

use crate::common::builders::{life_flask, num, tree_and_constants};
use crate::common::{eval_build, gem_slot, shield_bases, skill_def};
use crate::{calculate_build, parse_mod};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModType, ModValue};
use pob_data_gen::{game_data::GameDataBundle, tree::PassiveTreeData};
use serde_json::{Value, json};

pub(crate) fn sorceress_tree(extra_nodes: &[Value], base_attr: (u32, u32, u32)) -> Value {
    let mut nodes = vec![json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 1, "name": "R", "kind": "normal", "stats": [],
        "in_edges": [], "out_edges": [], "grant_passive_points": 0
    })];
    nodes.extend(extra_nodes.iter().cloned());
    json!({
        "mastery_effects": {},
        "game": "poe2",
        "tree_version": "0_5",
        "upstream_commit": "t",
        "groups": [],
        "nodes": nodes,
        "classes": [{
            "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
            "base_str": base_attr.0, "base_dex": base_attr.1, "base_int": base_attr.2
        }]
    })
}

pub(crate) fn plain_base(name: &str, item_type: &str) -> Value {
    json!({
        "implicit_mod_types": [],
        "name": name, "item_type": item_type, "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false
    })
}

fn fire_spell(id: &str, dmg: f64) -> Value {
    let stats = json!([{ "key": "min_fire", "value": dmg }, { "key": "max_fire", "value": dmg }]);
    skill_def(
        id,
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &stats,
    )
}

fn custom_tree_and_data(
    tree_json: &Value,
    bases_json: &Value,
    skills_json: &Value,
    stat_map: &[(&str, Value)],
) -> Result<
    (
        PassiveTreeData,
        GameDataBundle,
        pob_data_gen::constants::Poe2Constants,
    ),
    String,
> {
    let tree: PassiveTreeData =
        serde_json::from_value(tree_json.clone()).map_err(|e| e.to_string())?;
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "bases": bases_json, "skills": skills_json
    })))
    .map_err(|e| e.to_string())?;
    let (_, constants) = tree_and_constants(stat_map)?;
    Ok((tree, data, constants))
}

#[test]
fn find_main_skill_clamps_after_removing_active_gem() -> Result<(), String> {
    let skills = json!([
        fire_spell("SkillAlpha", 100.0),
        fire_spell("SkillBeta", 250.0)
    ]);
    let tree_json = sorceress_tree(&[], (7, 7, 15));
    let (tree, data, constants) = custom_tree_and_data(&tree_json, &json!([]), &skills, &[])?;

    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Skills><SkillSet id=\"1\"><Skill enabled=\"true\" mainActiveSkill=\"2\">\
        <Gem nameSpec=\"SkillAlpha\" skillId=\"SkillAlpha\" level=\"1\" quality=\"0\" enabled=\"true\"/>\
        <Gem nameSpec=\"SkillBeta\" skillId=\"SkillBeta\" level=\"1\" quality=\"0\" enabled=\"true\"/>\
        </Skill></SkillSet></Skills>\
        <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
    let mut doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let before = calculate_build(&doc, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(num(&before, "AverageHit")?, 125.0);

    // Simulate removing the first active gem while main_active_skill remains 2.
    doc.skill_sets[0].groups[0].gems.remove(0);
    let after = calculate_build(&doc, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(num(&after, "AverageHit")?, 125.0);
    Ok(())
}

#[test]
fn honors_active_flag_for_flask_and_charm() -> Result<(), String> {
    let bases = json!([
        {
            "implicit_mod_types": [],
            "name": "Thawing Charm", "item_type": "Charm", "tags": [], "req_level": 12, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
            "charm": { "life": 0.0, "mana": 0.0, "duration": 3.0, "charges_used": 40.0, "charges_max": 40.0, "buff": ["Immune to Freeze"] }
        },
        life_flask(),
        plain_base("Plate Belt", "Belt")
    ]);
    let items = |active: bool| {
        let act = if active { "true" } else { "false" };
        format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: NORMAL\nPlate Belt\nHas 2 Charm Slots</Item>\
             <Item id=\"2\">Rarity: NORMAL\nThawing Charm</Item>\
             <Item id=\"3\">Rarity: UNIQUE\nTest Flask\nUltimate Life Flask\nQuality: 0\nLife Flask Effects are not removed when Unreserved Life is Filled\n+10% to Fire Resistance during effect</Item>\
             <ItemSet id=\"1\">\
             <Slot name=\"Belt\" itemId=\"1\"/>\
             <Slot name=\"Charm 1\" itemId=\"2\" active=\"{act}\"/>\
             <Slot name=\"Flask 1\" itemId=\"3\" active=\"{act}\"/>\
             </ItemSet></Items>"
        )
    };
    let on = eval_build(&json!([]), &bases, &items(true), "", "")?;
    let off = eval_build(&json!([]), &bases, &items(false), "", "")?;
    assert_eq!(num(&on, "FreezeAvoidChance")?, 100.0);
    assert_eq!(num(&off, "FreezeAvoidChance")?, 0.0);
    assert!(num(&on, "LifeRecovery")? > 0.0);
    assert_eq!(num(&off, "LifeRecovery")?, 0.0);
    assert!(num(&on, "FireResistTotal")? > num(&off, "FireResistTotal")?);
    Ok(())
}

#[test]
fn cooldown_chance_not_consume_and_effective_cooldown() -> Result<(), String> {
    let parsed = parse_mod("Skills have 25% chance to not consume a Cooldown when used");
    assert!(
        parsed.is_complete(),
        "unparsed: {:?}",
        parsed.unparsed_remainder
    );
    assert_eq!(parsed.mods.len(), 1);
    assert_eq!(parsed.mods[0].name, "CooldownChanceNotConsume");
    assert_eq!(parsed.mods[0].mod_type, ModType::Base);
    assert_eq!(parsed.mods[0].value, ModValue::Number(0.25));

    let empty: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    let cd_skill = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "CdSpell", "name": "CdSpell", "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage", "Fire", "Cooldown"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "cooldown": 4.0, "cost": empty, "reservation": empty }],
        "stat_sets": [{
            "label": null, "base_flags": ["spell", "hit"], "stat_keys": [],
            "constant_stats": [{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }],
            "stat_map": {},
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    let tree_json = sorceress_tree(&[], (7, 7, 15));
    let (tree, data, constants) =
        custom_tree_and_data(&tree_json, &json!([]), &json!([cd_skill]), &[])?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
         <Skills>{}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
         <Input name=\"cooldownMode\" string=\"AVERAGE\"/>\
         <Input name=\"customMods\" string=\"Skills have 25% chance to not consume a Cooldown when used\"/>\
         </ConfigSet></Config></PathOfBuilding2>",
        gem_slot("CdSpell", false)
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let out = calculate_build(&doc, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    let cd = num(&out, "Cooldown")?;
    assert!((4.0..4.05).contains(&cd), "unexpected Cooldown: {cd}");
    assert!((num(&out, "EffectiveCooldown")? - cd * 0.75).abs() < 1e-6);
    Ok(())
}

#[test]
fn apply_allocates_deduplicates_tree_and_kalandra_ring() -> Result<(), String> {
    let notable = json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 10, "name": "Strong Notable", "kind": "notable",
        "stats": ["+20 to Strength"], "in_edges": [], "out_edges": [], "grant_passive_points": 0
    });
    let tree_json = sorceress_tree(&[notable], (10, 10, 10));
    let bases = json!([
        plain_base("Gold Amulet", "Amulet"),
        plain_base("Iron Ring", "Ring")
    ]);
    let (tree, data, constants) = custom_tree_and_data(&tree_json, &bases, &json!([]), &[])?;

    // Already allocated node 10 + anointed amulet + ring + Kalandra's Touch reflecting ring.
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"10\"/></Tree>\
        <Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nGold Amulet\nAllocates Strong Notable</Item>\
        <Item id=\"2\">Rarity: NORMAL\nIron Ring\nAllocates Strong Notable</Item>\
        <Item id=\"3\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nReflects opposite Ring</Item>\
        <ItemSet id=\"1\">\
        <Slot name=\"Amulet\" itemId=\"1\"/>\
        <Slot name=\"Ring 1\" itemId=\"2\"/>\
        <Slot name=\"Ring 2\" itemId=\"3\"/>\
        </ItemSet></Items>\
        <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let out = crate::common::calc_output(&doc, &tree, &data, &constants)?;
    // Base 10 Str + 20 from Strong Notable applied exactly once = 30.
    assert_eq!(num(&out, "Str")?, 30.0);

    // Without node 10 allocated on the tree, ring + Kalandra's Touch still apply it only once.
    let xml_ring_only = xml.replace("nodes=\"10\"", "nodes=\"\"");
    let doc_ring = BuildDocument::parse(&xml_ring_only).map_err(|e| e.to_string())?;
    let out_ring = crate::common::calc_output(&doc_ring, &tree, &data, &constants)?;
    assert_eq!(num(&out_ring, "Str")?, 30.0);

    let custom = "<Input name=\"customMods\" string=\"Allocates Strong Notable&#10;Allocates Strong Notable\"/>";
    for nodes in ["", "10"] {
        let xml_custom = xml
            .replace("nodes=\"10\"", &format!("nodes=\"{nodes}\""))
            .replace(
                "<ConfigSet id=\"1\"></ConfigSet>",
                &format!("<ConfigSet id=\"1\">{custom}</ConfigSet>"),
            );
        let xml_custom = xml_custom.replace("Allocates Strong Notable</Item>", "</Item>");
        let doc_custom = BuildDocument::parse(&xml_custom).map_err(|e| e.to_string())?;
        let out_custom = crate::common::calc_output(&doc_custom, &tree, &data, &constants)?;
        assert_eq!(num(&out_custom, "Str")?, 30.0);
    }
    Ok(())
}

#[test]
fn kalandras_touch_without_a_ring_to_reflect_keeps_its_own_mods() -> Result<(), String> {
    let bases = json!([plain_base("Iron Ring", "Ring")]);
    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 1\n+40 to Strength\nReflects opposite Ring</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>";
    let base_out = eval_build(&json!([]), &bases, "", "", "")?;
    let kt_out = eval_build(&json!([]), &bases, items, "", "")?;
    assert_eq!(num(&kt_out, "Str")?, num(&base_out, "Str")? + 40.0);

    // Two Kalandra's Touch rings do not reflect each other.
    let items_two = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 1\n+40 to Strength\nReflects opposite Ring</Item>\
        <Item id=\"2\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 1\n+25 to Strength\nReflects opposite Ring</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Ring 2\" itemId=\"2\"/></ItemSet></Items>";
    let two_out = eval_build(&json!([]), &bases, items_two, "", "")?;
    assert_eq!(num(&two_out, "Str")?, num(&base_out, "Str")? + 65.0);
    Ok(())
}

#[test]
fn kalandras_touch_has_the_corruption_and_resistances_of_the_reflected_ring() -> Result<(), String>
{
    let bases = json!([
        plain_base("Iron Ring", "Ring"),
        plain_base("Test Belt", "Belt")
    ]);
    let gained = |line: &str, item_lines: &str| -> Result<f64, String> {
        let items = format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: RARE\nBand\nIron Ring\nImplicits: 0\n+20% to Fire Resistance{item_lines}</Item>\
             <Item id=\"2\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 0\nReflects opposite Ring</Item>\
             <Item id=\"3\">Rarity: RARE\nWaist\nTest Belt\nImplicits: 0\n{line}</Item>\
             <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Ring 2\" itemId=\"2\"/>\
             <Slot name=\"Belt\" itemId=\"3\"/></ItemSet></Items>"
        );
        num(&eval_build(&json!([]), &bases, &items, "", "")?, "Str")
    };
    let none = gained("", "")?;
    let resistance = "+5 to Strength per Equipped Item with a Fire Resistance Modifier";
    assert_eq!(gained(resistance, "")?, none + 10.0);
    let corrupted = "+5 to Strength for each Corrupted Item Equipped";
    assert_eq!(gained(corrupted, "")?, none);
    assert_eq!(gained(corrupted, "\nCorrupted")?, none + 10.0);
    Ok(())
}

#[test]
fn keystones_merged_after_buff_effects() -> Result<(), String> {
    let keystone = json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 99, "name": "Eldritch Battery", "kind": "keystone",
        "stats": ["+55 to Strength"], "in_edges": [], "out_edges": [], "grant_passive_points": 0
    });
    let tree_json = sorceress_tree(&[keystone], (10, 10, 10));
    let bases = json!([life_flask()]);
    let (tree, data, constants) = custom_tree_and_data(&tree_json, &bases, &json!([]), &[])?;
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nKeystone Flask\nUltimate Life Flask\nEldritch Battery during flask effect</Item>\
        <ItemSet id=\"1\"><Slot name=\"Flask 1\" itemId=\"1\" active=\"true\"/></ItemSet></Items>\
        <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let out = crate::common::calc_output(&doc, &tree, &data, &constants)?;
    // Base 10 Str + 55 Str from Eldritch Battery keystone merged after apply_buff_effects = 65.
    assert_eq!(num(&out, "Str")?, 65.0);
    Ok(())
}

/// An attack that needs a shield.
fn shield_bash() -> Value {
    skill_def(
        "ShieldBash",
        Some(1.0),
        &["Attack", "Melee", "RequiresShield"],
        &["attack", "melee"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    )
}

/// The weapon types of a shield skill are shields, so the main hand can hold any weapon.
#[test]
fn shield_skill_with_shield_weapon_types_works_with_a_shield() -> Result<(), String> {
    let mut skill = shield_bash();
    skill["weapon_types"] = json!(["Buckler", "Tower Shield"]);
    let shield = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTower Shield</Item><ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>";
    let slot = gem_slot("ShieldBash", false);
    let out = eval_build(
        &json!([skill]),
        &json!([shield_bases()[0]]),
        shield,
        &slot,
        "",
    )?;
    assert_eq!(out.skill.disable_reason, None);
    assert!(num(&out, "TotalDPS")? > 0.0);
    Ok(())
}

#[test]
fn shield_skill_disabled_without_shield() -> Result<(), String> {
    let shield_skill = shield_bash();
    let bases = json!([
        shield_bases()[0],
        {
            "implicit_mod_types": [],
            "name": "Crude Bow", "item_type": "Bow", "tags": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
            "weapon": { "phys_min": 10.0, "phys_max": 20.0, "fire_min": 0.0, "fire_max": 0.0, "cold_min": 0.0, "cold_max": 0.0, "lightning_min": 0.0, "lightning_max": 0.0, "chaos_min": 0.0, "chaos_max": 0.0, "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 120.0 }
        }
    ]);
    let skills = json!([shield_skill]);
    let no_shield = eval_build(&skills, &bases, "", &gem_slot("ShieldBash", false), "")?;
    assert_eq!(num(&no_shield, "CombinedDPS")?, 0.0);
    assert!(no_shield.number("TotalDPS").is_none());
    assert_eq!(
        no_shield.skill.disable_reason.as_deref(),
        Some("This skill requires a Shield")
    );

    let shield = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTower Shield</Item><ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>";
    let with_shield = eval_build(&skills, &bases, shield, &gem_slot("ShieldBash", false), "")?;
    assert!(num(&with_shield, "TotalDPS")? > 0.0);
    assert!(num(&with_shield, "CombinedDPS")? > 0.0);
    assert_eq!(with_shield.skill.disable_reason, None);

    // `DisableSkill` replaces the reason of the equipment (`CalcActiveSkill.lua:750`).
    let cannot_use = r#"<Input name="customMods" string="Cannot use Shield Skills"/>"#;
    for items in ["", shield] {
        let out = eval_build(
            &skills,
            &bases,
            items,
            &gem_slot("ShieldBash", false),
            cannot_use,
        )?;
        assert_eq!(
            out.skill.disable_reason.as_deref(),
            Some("Skills of this type are disabled")
        );
    }
    Ok(())
}

/// Upstream writes the trap and mine limits and the flask values after the early return for a
/// disabled skill (`CalcOffence.lua:693-915`).
#[test]
fn disabled_main_skill_has_no_limits_or_flask_values() -> Result<(), String> {
    let shield_skill = shield_bash();
    let bases = json!([shield_bases()[0], life_flask()]);
    let items = |shield: &str| {
        format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: NORMAL\nUltimate Life Flask</Item>\
             <Item id=\"2\">Rarity: NORMAL\nTower Shield</Item>\
             <ItemSet id=\"1\"><Slot name=\"Flask 1\" itemId=\"1\"/>{shield}</ItemSet></Items>"
        )
    };
    let skills = json!([shield_skill]);
    let skill = gem_slot("ShieldBash", false);
    let keys = [
        "ActiveTrapLimit",
        "ActiveMineLimit",
        "LifeFlaskRecovery",
        "LifeFlask1MaxCharges",
    ];

    let disabled = eval_build(&skills, &bases, &items(""), &skill, "")?;
    for key in keys {
        assert!(disabled.number(key).is_none(), "{key}");
    }

    let shield = "<Slot name=\"Weapon 2\" itemId=\"2\"/>";
    let enabled = eval_build(&skills, &bases, &items(shield), &skill, "")?;
    // Base ActiveTrapLimit comes from client GameConstants.TrapBaseLimit (5).
    assert_eq!(num(&enabled, "ActiveTrapLimit")?, 5.0);
    assert_eq!(num(&enabled, "ActiveMineLimit")?, 0.0);
    assert_eq!(num(&enabled, "LifeFlaskRecovery")?, 920.0);
    assert_eq!(num(&enabled, "LifeFlask1MaxCharges")?, 75.0);
    Ok(())
}

#[test]
fn can_use_bonded_checks_tree_nodes_only() -> Result<(), String> {
    let bonded_node = json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 50, "name": "Bonded Node", "kind": "notable",
        "stats": ["Gain the benefits of Bonded modifiers on Runes and Idols"],
        "in_edges": [], "out_edges": [], "grant_passive_points": 0
    });
    let tree_json = sorceress_tree(&[bonded_node], (10, 10, 10));
    let bases = json!([plain_base("Iron Ring", "Ring")]);
    let (tree, mut data, constants) = custom_tree_and_data(&tree_json, &bases, &json!([]), &[])?;
    data.runes = serde_json::from_value(json!([{
        "name": "Strength Rune",
        "base_id": "",
        "slots": [{
            "slot": "ring", "kind": "Rune", "lines": [], "bonded": ["+30 to Strength"],
            "can_socket_in_unique_items": true, "can_socket_in_jewellery": true,
            "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null
        }]
    }]))
    .map_err(|e| e.to_string())?;

    // CanUseBonded on an item must NOT activate Bonded: lines.
    let xml_item_only = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nIron Ring\nGain the benefits of Bonded modifiers on Runes and Idols</Item>\
        <Item id=\"2\">Rarity: NORMAL\nIron Ring\nSockets: S\nRune: Strength Rune</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Ring 2\" itemId=\"2\"/></ItemSet></Items>\
        <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
    let doc_item = BuildDocument::parse(xml_item_only).map_err(|e| e.to_string())?;
    let out_item = calculate_build(&doc_item, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(num(&out_item, "Str")?, 10.0);

    // CanUseBonded on an allocated tree node DOES activate Bonded: lines.
    let xml_tree = xml_item_only.replace("nodes=\"\"", "nodes=\"50\"");
    let doc_tree = BuildDocument::parse(&xml_tree).map_err(|e| e.to_string())?;
    let out_tree = calculate_build(&doc_tree, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(num(&out_tree, "Str")?, 40.0);
    Ok(())
}
