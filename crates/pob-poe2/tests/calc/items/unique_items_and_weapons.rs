//! Unique item rules, quest rewards, runes, weapon stats, and requirements.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::calculate_build;
use pob_poe2::item::parse_item;
use pob_poe2::mod_parser::parse_mod;
use serde_json::json;

use crate::common::builders::{eval_fixture, mod_json, num, tree_and_constants};
use crate::common::{gem_slot, standard_constants};

fn simple_tree() -> Result<PassiveTreeData, String> {
    let (tree, _) = tree_and_constants(&[])?;
    Ok(tree)
}

fn empty_data() -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t",
        "gems": [],
        "bases": [
            {
                "implicit_mod_types": [],
                "name": "Iron Greaves", "item_type": "Boots", "tags": [],
                "req_level": 1, "req_str": 50, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
                "armour": { "armour_min": 100, "armour_max": 100, "evasion_min": 0, "evasion_max": 0, "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0, "movement_penalty": 0.0, "block_chance": 0.0 }
            },
            {
                "implicit_mod_types": [],
                "name": "Shortbow", "item_type": "Bow", "tags": [],
                "req_level": 1, "req_str": 0, "req_dex": 30, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
                "weapon": { "phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 120.0 }
            }
        ],
        "skills": [{
            "quality_stats": [], "alt_quality_stats": [],
            "id": "TestSpell", "name": "Test Spell", "is_support": false, "cast_time": 1.0,
            "skill_types": ["Spell", "Damage", "Hit", "Fire"],
            "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
            "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {"Mana": 20.0}, "reservation": {}}],
            "stat_sets": [{
                "base_flags": ["spell", "hit"],
                "stat_keys": [],
                "constant_stats": [],
                "levels": [],
                "stat_map": {}
            }]
        }]
    })))
    .map_err(|e| e.to_string())
}

#[test]
fn mageblood_and_kalandra_ring() -> Result<(), String> {
    let constants = standard_constants()?;
    let tree = simple_tree()?;
    let data = empty_data()?;
    let xml = "<PathOfBuilding2><Build level=\"90\" className=\"Warrior\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: UNIQUE\nMageblood\nHeavy Belt\nLegacy of Amethyst\nLegacy of Amethyst\nAll Mage's Legacies have 50% increased effect per duplicate Mage's Legacy you have</Item>\
            <Item id=\"4\">Rarity: RARE\nTest Ring\nRuby Ring\n+30 to maximum Life\n+25% to Fire Resistance</Item>\
            <Item id=\"5\">Rarity: UNIQUE\nKalandra's Touch\nRing\nReflects opposite Ring</Item>\
            <ItemSet id=\"1\">\
                <Slot name=\"Belt\" itemId=\"1\"/>\
                <Slot name=\"Ring 1\" itemId=\"4\"/><Slot name=\"Ring 2\" itemId=\"5\"/>\
            </ItemSet>\
        </Items>\
        <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><Input name=\"questInterlude 2Khari CrossingMolten Shrine\" boolean=\"false\"/></ConfigSet></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let out = calculate_build(&doc, &tree, &data, &constants).output;

    let xml_base = "<PathOfBuilding2><Build level=\"90\" className=\"Warrior\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
        <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><Input name=\"questInterlude 2Khari CrossingMolten Shrine\" boolean=\"false\"/></ConfigSet></Config></PathOfBuilding2>";
    let base_out = calculate_build(
        &BuildDocument::parse(xml_base).map_err(|e| e.to_string())?,
        &tree,
        &data,
        &constants,
    )
    .output;
    assert!(
        (num(&out, "ChaosResist")? - num(&base_out, "ChaosResist")? - 67.0).abs() < 1e-6,
        "Mageblood ChaosResist delta expected 67"
    );
    // Kalandra's Touch mirrors +30 Life and +25% Fire Resist -> total +60 Life, +50% FireResist.
    assert!((num(&out, "Life")? - num(&base_out, "Life")? - 60.0).abs() < 1e-6);
    assert!((num(&out, "FireResist")? - num(&base_out, "FireResist")? - 50.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn quest_multiline_rune_bonded_and_blood_magic() -> Result<(), String> {
    let raw = "Rarity: RARE\nBonded Boots\nIron Greaves\n{rune}Bonded: +40 to maximum Life";
    let parsed_item = parse_item(raw);
    assert_eq!(parsed_item.bonded_lines.len(), 1);
    assert_eq!(
        parsed_item.bonded_lines[0].line,
        "Bonded: +40 to maximum Life"
    );

    let tree_json = json!({
        "mastery_effects": {},
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
        "nodes": [
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "normal", "stats": [], "in_edges": [], "out_edges": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Blood Magic", "kind": "keystone", "stats": ["Removes all Mana", "Skill Mana Costs Converted to Life Costs"], "in_edges": [], "out_edges": [], "grant_passive_points": 0}
        ],
        "classes": [{"id": 1, "name": "Warrior", "start_node": 1, "ascendancies": [], "base_str": 15, "base_dex": 7, "base_int": 7}]
    });
    let tree: PassiveTreeData = serde_json::from_value(tree_json).map_err(|e| e.to_string())?;
    let constants = standard_constants()?;
    let data = empty_data()?;
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Warrior\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: UNIQUE\nFlesh Crucible\nDiamond\nAllocates Blood Magic</Item>\
            <ItemSet id=\"1\"/>\
        </Items>\
        <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\"><Gem skillId=\"TestSpell\" level=\"1\" enabled=\"true\"/></Skill></SkillSet></Skills>\
        <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
            <Input name=\"questAct 2Valley of the TitansMedallion\" string=\"30% increased Charm Charges Gained  +1 Charm Slot\"/>\
        </ConfigSet></Config></PathOfBuilding2>";
    let mut doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    doc.specs[0].sockets.insert(1, 1);
    doc.specs[0].nodes.push(1);
    let out = calculate_build(&doc, &tree, &data, &constants).output;
    assert_eq!(num(&out, "Mana")?, 0.0);
    assert_eq!(num(&out, "ManaCostRaw")?, 0.0);
    assert!(num(&out, "CharmLimit")? >= 1.0);
    Ok(())
}

#[test]
fn weapon_stats_and_requirements() -> Result<(), String> {
    let constants = standard_constants()?;
    let tree = simple_tree()?;
    let data = empty_data()?;
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Warrior\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: RARE\nReq Boots\nIron Greaves</Item>\
            <Item id=\"2\">Rarity: RARE\nAcc Bow\nShortbow\n+125 to Accuracy Rating</Item>\
            <ItemSet id=\"1\"><Slot name=\"Boots\" itemId=\"1\"/><Slot name=\"Weapon 1\" itemId=\"2\"/></ItemSet>\
        </Items>\
        <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let out = calculate_build(&doc, &tree, &data, &constants).output;
    assert_eq!(num(&out, "PhysicalMinOnWeapon 1")?, 10.0);
    assert_eq!(num(&out, "PhysicalMaxOnWeapon 1")?, 20.0);
    assert_eq!(num(&out, "AccuracyOnWeapon 1")?, 125.0);
    assert_eq!(num(&out, "StrRequirementsOnBoots")?, 50.0);
    assert_eq!(num(&out, "ReqStr")?, 50.0);
    assert_eq!(out.text("ReqStrString"), Some("^xDD002250"));
    assert_eq!(out.text("ReqStrItem.source"), Some("Item"));
    assert_eq!(
        out.text("ReqStrItem.sourceItem.name"),
        Some("Req Boots, Iron Greaves")
    );
    Ok(())
}

#[test]
fn rakiata_invert_res_and_parser_mods() -> Result<(), String> {
    let gs = parse_mod("+5% to all Elemental Resistances per socketed Grand Spectrum");
    assert!(gs.is_complete(), "Grand Spectrum line failed: {gs:?}");
    let mb = parse_mod("Legacy of Topaz");
    assert!(mb.is_complete());

    let empty = json!([]);
    let (tree, mut constants) = tree_and_constants(&[
        (
            "fire_min",
            json!([mod_json("FireMin", "BASE", &json!(100.0), &json!([]))]),
        ),
        (
            "fire_max",
            json!([mod_json("FireMax", "BASE", &json!(100.0), &json!([]))]),
        ),
        (
            "invert_res",
            json!([mod_json(
                "HitsInvertEleResChance",
                "CHANCE",
                &json!(1.0),
                &json!([])
            )]),
        ),
    ])?;
    if let Some(m) = constants.skill_stat_map.get_mut("invert_res") {
        m.div = Some(100.0);
    }
    let skill_normal = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "FireSpell", "name": "Fire Spell", "is_support": false, "cast_time": 1.0,
        "skill_types": ["Spell", "Damage", "Hit", "Fire"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {}}],
        "stat_sets": [{
            "base_flags": ["spell", "hit"],
            "stat_keys": [],
            "constant_stats": [],
            "levels": [],
            "stat_map": {}
        }]
    });
    let mut skill_inv = skill_normal.clone();
    skill_inv["stat_sets"][0]["constant_stats"] = json!([{"key": "fire_min", "value": 100.0}, {"key": "fire_max", "value": 100.0}, {"key": "invert_res", "value": 100.0}]);
    let mut skill_plain = skill_normal;
    skill_plain["stat_sets"][0]["constant_stats"] =
        json!([{"key": "fire_min", "value": 100.0}, {"key": "fire_max", "value": 100.0}]);
    let cfg = "<Input name=\"enemyFireResist\" number=\"50\"/>";
    let plain = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([skill_plain.clone()])),
        "",
        &gem_slot("FireSpell", true),
        cfg,
    )?;
    let inverted = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([skill_inv])),
        "",
        &gem_slot("FireSpell", true),
        cfg,
    )?;
    assert!((num(&plain, "AverageHit")? - 50.0).abs() < 1e-6);
    assert!((num(&inverted, "AverageHit")? - 150.0).abs() < 1e-6);
    let partial = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([skill_plain])),
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest\nRing\nHits have 15% chance to treat Enemy Monster Elemental Resistance values as inverted</Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>",
        &gem_slot("FireSpell", true),
        cfg,
    )?;
    assert!((num(&partial, "AverageHit")? - 65.0).abs() < 1e-6);
    Ok(())
}

fn test_tree_node(
    id: u32,
    name: &str,
    kind: &str,
    stats: &[&str],
    class_start_index: Option<u32>,
) -> serde_json::Value {
    let mut node = json!({
        "id": id, "name": name, "kind": kind, "stats": stats,
        "in_edges": [], "out_edges": [], "mastery_effect_ids": [],
        "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0,
    });
    if let Some(index) = class_start_index {
        node["class_start_index"] = json!(index);
    }
    node
}

fn test_attack_skill(
    id: &str,
    name: &str,
    extra_types: &[&str],
    extra_flags: &[&str],
) -> serde_json::Value {
    let mut types = vec!["Attack", "Damage", "Hit"];
    types.extend(extra_types);
    let mut flags = vec!["attack", "hit"];
    flags.extend(extra_flags);
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": name, "is_support": false, "cast_time": 1.0,
        "skill_types": types, "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {}}],
        "stat_sets": [{ "base_flags": flags, "stat_keys": [], "constant_stats": [], "levels": [], "stat_map": {} }]
    })
}

fn custom_tree(
    classes: &serde_json::Value,
    nodes: &[serde_json::Value],
) -> Result<PassiveTreeData, String> {
    serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "1_0",
        "upstream_commit": "t", "groups": [], "classes": classes, "nodes": nodes,
    }))
    .map_err(|e| e.to_string())
}

fn custom_data(
    bases: &serde_json::Value,
    skills: &serde_json::Value,
) -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": [],
        "bases": bases, "skills": skills,
    })))
    .map_err(|e| e.to_string())
}

fn eval_xml(
    xml: &str,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let constants = standard_constants()?;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    Ok(calculate_build(&doc, tree, data, &constants).output)
}

#[test]
fn prosperos_coins_require_passive_and_apply_stats_and_annotations() -> Result<(), String> {
    let tree = custom_tree(
        &json!([{ "id": 4, "name": "Shadow", "start_node": 1, "base_str": 10, "base_dex": 15, "base_int": 15, "ascendancies": [] }]),
        &[
            test_tree_node(1, "Shadow", "class_start", &[], Some(4)),
            test_tree_node(
                2,
                "Prospero's Blade",
                "notable",
                &["You can equip up to 2 Prospero's Coins"],
                None,
            ),
            test_tree_node(3, "Coin Notable", "notable", &["+25 to maximum Life"], None),
        ],
    )?;
    let data = custom_data(
        &json!([{
            "name": "Prospero's Coin", "base_id": "Metadata/Items/AssassinCoins/AssassinCoin1",
            "item_type": "Prospero's Coin", "tags": ["default"], "implicit_mod_types": [],
            "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false
        }]),
        &json!([]),
    )?;
    let coin_xml = |nodes: &str| {
        let no_quests = crate::NO_QUESTS;
        format!(
            "<PathOfBuilding2><Build level=\"1\" className=\"Shadow\"/>\
            <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"4\" nodes=\"{nodes}\"/></Tree>\
            <Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: MAGIC\nProspero's Coin\n+40 to maximum Mana\nAllocates Coin Notable</Item>\
            <Item id=\"2\">Rarity: MAGIC\nProspero's Coin\n+30 to maximum Mana</Item>\
            <ItemSet id=\"1\"><Slot name=\"Prospero's Coin 1\" itemId=\"1\"/><Slot name=\"Prospero's Coin 2\" itemId=\"2\"/></ItemSet>\
            </Items><Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{no_quests}</ConfigSet></Config></PathOfBuilding2>"
        )
    };
    let xml_without = coin_xml("1");
    let xml_with = coin_xml("1,2");
    let out_without = eval_xml(&xml_without, &tree, &data)?;
    let out_with = eval_xml(&xml_with, &tree, &data)?;
    assert_eq!(out_without.flag("EnableProsperosCoins"), None);
    assert_eq!(out_with.flag("EnableProsperosCoins"), Some(true));
    // Coin 1 (+40 Mana) + Coin 2 (+30 Mana) = +70 Mana, and Coin Notable grants +25 Life.
    assert_eq!(num(&out_with, "Mana")? - num(&out_without, "Mana")?, 70.0);
    assert_eq!(num(&out_with, "Life")? - num(&out_without, "Life")?, 25.0);
    let doc_without = BuildDocument::parse(&xml_without).map_err(|e| e.to_string())?;
    let doc_with = BuildDocument::parse(&xml_with).map_err(|e| e.to_string())?;
    assert_eq!(
        pob_poe2::calc::passive_tree_annotations(&doc_without, &tree, &data)
            .anointed_nodes
            .len(),
        0
    );
    assert_eq!(
        pob_poe2::calc::passive_tree_annotations(&doc_with, &tree, &data)
            .anointed_nodes
            .len(),
        1
    );
    Ok(())
}

#[test]
fn trap_weapon_is_two_handed_ranged_and_blocks_offhand() -> Result<(), String> {
    let tree = simple_tree()?;
    let data = custom_data(
        &json!([
            {
                "name": "Basket Trap", "item_type": "Trap",
                "tags": ["default", "ranged", "trap", "two_hand_weapon", "twohand", "weapon"],
                "implicit_mod_types": [], "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
                "hidden": false, "granted_skills_have_no_reservation": false,
                "weapon": { "phys_min": 6, "phys_max": 9, "fire_min": 0, "fire_max": 0,
                    "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
                    "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 10.0,
                    "attack_rate_base": 1.8, "range": 120.0 }
            },
            {
                "name": "Splintered Tower Shield", "item_type": "Shield", "sub_type": "Armour",
                "tags": ["armour", "default", "shield"], "implicit_mod_types": [],
                "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
                "hidden": false, "granted_skills_have_no_reservation": false,
                "armour": { "armour_min": 18, "armour_max": 18, "evasion_min": 0, "evasion_max": 0,
                    "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
                    "block_chance": 26.0, "movement_penalty": 0.03 }
            }
        ]),
        &json!([test_attack_skill("TrapAtk", "Trap Attack", &[], &[])]),
    )?;
    let eval_with = |custom_mods: &str,
                     with_shield: bool|
     -> Result<pob_poe2::calc::CalcOutput, String> {
        let shield = if with_shield {
            "<Slot name=\"Weapon 2\" itemId=\"2\"/>"
        } else {
            ""
        };
        let xml = format!(
            "<PathOfBuilding2><Build level=\"1\" className=\"Warrior\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"6\" nodes=\"1\"/></Tree>\
            <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\"><Gem skillId=\"TrapAtk\" level=\"1\" enabled=\"true\"/></Skill></SkillSet></Skills>\
            <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nBasket Trap</Item>\
            <Item id=\"2\">Rarity: NORMAL\nSplintered Tower Shield\n+100 to maximum Life</Item>\
            <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/>{shield}</ItemSet></Items>\
            <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><Input name=\"enemyArmour\" number=\"0\"/><Input name=\"customMods\" string=\"{custom_mods}\"/></ConfigSet></Config></PathOfBuilding2>"
        );
        eval_xml(&xml, &tree, &data)
    };
    let plain = eval_with("", false)?;
    let with_2h = eval_with("100% increased Damage with Two Handed Weapons", false)?;
    let with_melee = eval_with("50% increased Damage while wielding a Melee Weapon", false)?;
    let with_shield = eval_with("", true)?;
    // Two-handed Trap scales with Two Handed Weapons (2x) and NOT Melee Weapon (1x).
    assert!(
        (num(&with_2h, "MainHand.AverageDamage")? - 2.0 * num(&plain, "MainHand.AverageDamage")?)
            .abs()
            < 1e-6
    );
    assert!(
        (num(&with_melee, "MainHand.AverageDamage")? - num(&plain, "MainHand.AverageDamage")?)
            .abs()
            < 1e-6
    );
    // Shield in Weapon 2 is rejected with a two-handed Trap, so its +100 Life does not apply.
    assert_eq!(num(&with_shield, "Life")?, num(&plain, "Life")?);
    Ok(())
}

#[test]
fn duelist_and_shadow_unarmed_weapon_damage() -> Result<(), String> {
    let tree = custom_tree(
        &json!([
            { "id": 3, "name": "Duelist", "start_node": 1, "base_str": 10, "base_dex": 10, "base_int": 10, "ascendancies": [] },
            { "id": 4, "name": "Shadow", "start_node": 2, "base_str": 10, "base_dex": 10, "base_int": 10, "ascendancies": [] }
        ]),
        &[
            test_tree_node(1, "Duelist", "class_start", &[], Some(3)),
            test_tree_node(2, "Shadow", "class_start", &[], Some(4)),
        ],
    )?;
    let data = custom_data(
        &json!([]),
        &json!([test_attack_skill(
            "UnarmedAtk",
            "Unarmed Attack",
            &["Melee"],
            &["melee"]
        )]),
    )?;
    let eval_class = |id: u32, name: &str, node: u32| -> Result<(f64, f64), String> {
        let xml = format!(
            "<PathOfBuilding2><Build level=\"1\" className=\"{name}\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"{id}\" nodes=\"{node}\"/></Tree>\
            <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\"><Gem skillId=\"UnarmedAtk\" level=\"1\" enabled=\"true\"/></Skill></SkillSet></Skills>\
            <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><Input name=\"enemyArmour\" number=\"0\"/></ConfigSet></Config></PathOfBuilding2>"
        );
        let out = eval_xml(&xml, &tree, &data)?;
        Ok((
            num(&out, "MainHand.PhysicalMin")?,
            num(&out, "MainHand.PhysicalMax")?,
        ))
    };
    assert_eq!(eval_class(3, "Duelist", 1)?, (2.0, 6.0));
    assert_eq!(eval_class(4, "Shadow", 2)?, (2.0, 5.0));
    Ok(())
}
