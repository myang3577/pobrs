//! Regression tests for wave 10 `PoE` 2 review findings (`rev-phase4-wave10`).

use super::wave7_helpers::{num, tree_and_constants};
use crate::common::{eval_build, gem_slot, skill_def};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModType, ModValue};
use pob_data_gen::{game_data::GameDataBundle, tree::PassiveTreeData};
use pob_poe2::calc::calculate_build_with_constants;
use pob_poe2::mod_parser::parse_mod;
use serde_json::{Value, json};

fn sorceress_tree(extra_nodes: &[Value], base_attr: (u32, u32, u32)) -> Value {
    let mut nodes = vec![json!({
        "id": 1, "name": "R", "kind": "normal", "stats": [],
        "in_edges": [], "out_edges": [], "grant_passive_points": 0
    })];
    nodes.extend(extra_nodes.iter().cloned());
    json!({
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

fn plain_base(name: &str, item_type: &str) -> Value {
    json!({
        "name": name, "item_type": item_type, "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false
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
        pob_data_gen::constants::GameConstantsBundle,
    ),
    String,
> {
    let tree: PassiveTreeData =
        serde_json::from_value(tree_json.clone()).map_err(|e| e.to_string())?;
    let mut data_map = serde_json::Map::new();
    data_map.insert("game".into(), json!("poe2"));
    data_map.insert("upstream_commit".into(), json!("t"));
    data_map.insert("gems".into(), json!([]));
    data_map.insert("bases".into(), bases_json.clone());
    data_map.insert("skills".into(), skills_json.clone());
    let data: GameDataBundle =
        serde_json::from_value(Value::Object(data_map)).map_err(|e| e.to_string())?;
    let (_, constants) = tree_and_constants(stat_map)?;
    Ok((tree, data, constants))
}

#[test]
fn w10_p1_2_find_main_skill_clamps_after_removing_active_gem() -> Result<(), String> {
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
    let before = calculate_build_with_constants(&doc, &tree, &data, &constants).output;
    assert_eq!(num(&before, "AverageHit")?, 125.0);

    // Simulate removing the first active gem while main_active_skill remains 2.
    doc.skill_sets[0].groups[0].gems.remove(0);
    let after = calculate_build_with_constants(&doc, &tree, &data, &constants).output;
    assert_eq!(num(&after, "AverageHit")?, 125.0);
    Ok(())
}

#[test]
fn w10_p2_1_honours_active_flag_for_flask_and_charm() -> Result<(), String> {
    let bases = json!([
        {
            "name": "Thawing Charm", "item_type": "Charm", "tags": [], "req_level": 12, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "charm": { "life": 0.0, "mana": 0.0, "duration": 3.0, "charges_used": 40.0, "charges_max": 40.0, "buff": ["Immune to Freeze"] }
        },
        {
            "name": "Ultimate Life Flask", "item_type": "Flask", "sub_type": "Life", "tags": [], "req_level": 60, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "flask": { "life": 920.0, "mana": 0.0, "duration": 3.0, "charges_used": 10.0, "charges_max": 75.0, "buff": [] }
        },
        plain_base("Plate Belt", "Belt")
    ]);
    let items = |active: bool| {
        let act = if active { "true" } else { "false" };
        format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: NORMAL\nPlate Belt\nHas 2 Charm Slots</Item>\
             <Item id=\"2\">Rarity: NORMAL\nThawing Charm</Item>\
             <Item id=\"3\">Rarity: UNIQUE\nTest Flask\nUltimate Life Flask\nQuality: 0\nEffect is not removed when Unreserved Life is Filled\n+10% to Fire Resistance during effect</Item>\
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
fn w10_p2_11_cooldown_chance_not_consume_and_effective_cooldown() -> Result<(), String> {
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
        "id": "CdSpell", "name": "CdSpell", "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage", "Fire", "Cooldown"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "level": 1, "level_requirement": 1, "cooldown": 4.0, "cost": empty, "reservation": empty }],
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
    let out = calculate_build_with_constants(&doc, &tree, &data, &constants).output;
    let cd = num(&out, "Cooldown")?;
    assert!((4.0..4.05).contains(&cd), "unexpected Cooldown: {cd}");
    assert!((num(&out, "EffectiveCooldown")? - cd * 0.75).abs() < 1e-6);
    Ok(())
}

#[test]
fn w10_p2_12_apply_allocates_deduplicates_tree_and_kalandra_ring() -> Result<(), String> {
    let notable = json!({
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
    let out = calculate_build_with_constants(&doc, &tree, &data, &constants).output;
    // Base 10 Str + 20 from Strong Notable applied exactly once = 30.
    assert_eq!(num(&out, "Str")?, 30.0);

    // Without node 10 allocated on the tree, ring + Kalandra's Touch still apply it only once.
    let xml_ring_only = xml.replace("nodes=\"10\"", "nodes=\"\"");
    let doc_ring = BuildDocument::parse(&xml_ring_only).map_err(|e| e.to_string())?;
    let out_ring = calculate_build_with_constants(&doc_ring, &tree, &data, &constants).output;
    assert_eq!(num(&out_ring, "Str")?, 30.0);
    Ok(())
}

#[test]
fn w10_p2_13_kalandras_touch_without_valid_opposite_ring_ignores_own_mods() -> Result<(), String> {
    let bases = json!([plain_base("Iron Ring", "Ring")]);
    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 1\n+40 to Strength\nReflects opposite Ring</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>";
    let base_out = eval_build(&json!([]), &bases, "", "", "")?;
    let kt_out = eval_build(&json!([]), &bases, items, "", "")?;
    assert_eq!(num(&kt_out, "Str")?, num(&base_out, "Str")?);

    // Two Kalandra's Touch rings also apply no reflected mods.
    let items_two = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 1\n+40 to Strength\nReflects opposite Ring</Item>\
        <Item id=\"2\">Rarity: UNIQUE\nKalandra's Touch\nIron Ring\nImplicits: 1\n+25 to Strength\nReflects opposite Ring</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Ring 2\" itemId=\"2\"/></ItemSet></Items>";
    let two_out = eval_build(&json!([]), &bases, items_two, "", "")?;
    assert_eq!(num(&two_out, "Str")?, num(&base_out, "Str")?);
    Ok(())
}

#[test]
fn w10_p2_14_keystones_merged_after_buff_effects() -> Result<(), String> {
    let keystone = json!({
        "id": 99, "name": "Eldritch Battery", "kind": "keystone",
        "stats": ["+55 to Strength"], "in_edges": [], "out_edges": [], "grant_passive_points": 0
    });
    let tree_json = sorceress_tree(&[keystone], (10, 10, 10));
    let bases = json!([{
        "name": "Ultimate Life Flask", "item_type": "Flask", "sub_type": "Life", "tags": [], "req_level": 60, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "flask": { "life": 920.0, "mana": 0.0, "duration": 3.0, "charges_used": 10.0, "charges_max": 75.0, "buff": [] }
    }]);
    let (tree, data, constants) = custom_tree_and_data(&tree_json, &bases, &json!([]), &[])?;
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nKeystone Flask\nUltimate Life Flask\nEldritch Battery during flask effect</Item>\
        <ItemSet id=\"1\"><Slot name=\"Flask 1\" itemId=\"1\" active=\"true\"/></ItemSet></Items>\
        <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let out = calculate_build_with_constants(&doc, &tree, &data, &constants).output;
    // Base 10 Str + 55 Str from Eldritch Battery keystone merged after apply_buff_effects = 65.
    assert_eq!(num(&out, "Str")?, 65.0);
    Ok(())
}

#[test]
fn w10_p2_15_shield_skill_disabled_without_shield() -> Result<(), String> {
    let shield_skill = skill_def(
        "ShieldBash",
        Some(1.0),
        &["Attack", "Melee", "RequiresShield"],
        &["attack", "melee"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    );
    let bases = json!([
        {
            "name": "Tower Shield", "item_type": "Shield", "tags": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "armour": { "armour_min": 50.0, "armour_max": 50.0, "evasion_min": 0.0, "evasion_max": 0.0, "energy_shield_min": 0.0, "energy_shield_max": 0.0, "ward_min": 0.0, "ward_max": 0.0, "block_chance": 26.0, "movement_penalty": 0.0 }
        },
        {
            "name": "Crude Bow", "item_type": "Bow", "tags": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "weapon": { "phys_min": 10.0, "phys_max": 20.0, "fire_min": 0.0, "fire_max": 0.0, "cold_min": 0.0, "cold_max": 0.0, "lightning_min": 0.0, "lightning_max": 0.0, "chaos_min": 0.0, "chaos_max": 0.0, "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 120.0 }
        }
    ]);
    let skills = json!([shield_skill]);
    let no_shield = eval_build(&skills, &bases, "", &gem_slot("ShieldBash", false), "")?;
    assert_eq!(num(&no_shield, "CombinedDPS")?, 0.0);
    assert!(no_shield.number("TotalDPS").is_none());

    let with_shield = eval_build(
        &skills,
        &bases,
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTower Shield</Item><ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>",
        &gem_slot("ShieldBash", false),
        "",
    )?;
    assert!(num(&with_shield, "TotalDPS")? > 0.0);
    assert!(num(&with_shield, "CombinedDPS")? > 0.0);
    Ok(())
}

#[test]
fn w10_p2_16_can_use_bonded_checks_tree_nodes_only() -> Result<(), String> {
    let bonded_node = json!({
        "id": 50, "name": "Bonded Node", "kind": "notable",
        "stats": ["Gain the benefits of Bonded modifiers on Runes and Idols"],
        "in_edges": [], "out_edges": [], "grant_passive_points": 0
    });
    let tree_json = sorceress_tree(&[bonded_node], (10, 10, 10));
    let bases = json!([plain_base("Iron Ring", "Ring")]);
    let (tree, data, constants) = custom_tree_and_data(&tree_json, &bases, &json!([]), &[])?;

    // CanUseBonded on an item must NOT activate Bonded: lines.
    let xml_item_only = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nIron Ring\nGain the benefits of Bonded modifiers on Runes and Idols</Item>\
        <Item id=\"2\">Rarity: NORMAL\nIron Ring\nBonded: +30 to Strength</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Ring 2\" itemId=\"2\"/></ItemSet></Items>\
        <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
    let doc_item = BuildDocument::parse(xml_item_only).map_err(|e| e.to_string())?;
    let out_item = calculate_build_with_constants(&doc_item, &tree, &data, &constants).output;
    assert_eq!(num(&out_item, "Str")?, 10.0);

    // CanUseBonded on an allocated tree node DOES activate Bonded: lines.
    let xml_tree = xml_item_only.replace("nodes=\"\"", "nodes=\"50\"");
    let doc_tree = BuildDocument::parse(&xml_tree).map_err(|e| e.to_string())?;
    let out_tree = calculate_build_with_constants(&doc_tree, &tree, &data, &constants).output;
    assert_eq!(num(&out_tree, "Str")?, 40.0);
    Ok(())
}
