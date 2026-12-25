//! Skill and calculation fixtures shared by the calculation test files.

#![allow(dead_code, reason = "Each test crate uses a subset of the helpers.")]

pub(crate) mod builders;
pub(crate) mod client_constants;
pub(crate) mod real_data;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcOutput, Poe2GameData};
use pob_poe2::mod_parser::ModParser;
use serde_json::{Map, Value, json};

pub(crate) fn map_entry(name: &str, mod_type: &str, key: Option<&str>, flags: u64) -> Value {
    let val = key.map_or(Value::Null, |k| json!({ "key": k }));
    let m = json!({
        "name": name, "mod_type": mod_type, "value": val,
        "flags": flags, "keyword_flags": 0, "tags": []
    });
    json!({
        "mods": [m], "groups": [], "div": null, "mult": null,
        "value": null, "base": null, "skill_flag": null
    })
}

pub(crate) fn standard_constants() -> Result<Poe2Constants, String> {
    let entries = [
        ("min_fire", "SkillData", "LIST", Some("FireMin"), 0),
        ("max_fire", "SkillData", "LIST", Some("FireMax"), 0),
        ("min_cold", "SkillData", "LIST", Some("ColdMin"), 0),
        ("max_cold", "SkillData", "LIST", Some("ColdMax"), 0),
        (
            "min_lightning",
            "SkillData",
            "LIST",
            Some("LightningMin"),
            0,
        ),
        (
            "max_lightning",
            "SkillData",
            "LIST",
            Some("LightningMax"),
            0,
        ),
        ("min_phys", "SkillData", "LIST", Some("PhysicalMin"), 0),
        ("max_phys", "SkillData", "LIST", Some("PhysicalMax"), 0),
        ("fire_dot", "SkillData", "LIST", Some("FireDot"), 0),
        ("hit_time", "SkillData", "LIST", Some("hitTimeOverride"), 0),
        ("dot_dur", "SkillData", "LIST", Some("duration"), 0),
        ("dot_debuff", "SkillData", "LIST", Some("debuff"), 0),
        ("dot_is_spell", "SkillData", "LIST", Some("dotIsSpell"), 0),
        ("dot_stack", "DotCanStack", "FLAG", None, 0),
        ("ailment_dur_inc", "DamagingAilmentDuration", "INC", None, 0),
        ("dur_base", "Duration", "BASE", None, 0),
        ("dur_inc", "Duration", "INC", None, 0),
        ("spell_inc", "Damage", "INC", None, 2),
        ("area_more", "Damage", "MORE", None, 512),
        ("proj_inc", "Damage", "INC", None, 1024),
        ("hit_inc", "Damage", "INC", None, 64),
    ];
    let mut map = Map::new();
    for (stat, name, kind, key, flags) in entries {
        map.insert(stat.to_owned(), map_entry(name, kind, key, flags));
    }
    // Upstream reads skill flags only from the shared map (`CalcActiveSkill.lua:603`).
    let flag_entries = [
        ("inf_poison", "necroticPoison", None),
        ("fake_gas_poison", "gasCloudPoison", Some("Poison")),
        ("no_hit_damage", "fakeHit", None),
    ];
    for (stat, flag, ailment) in flag_entries {
        let entry = json!({
            "mods": [], "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": flag, "fake_hit_ailment": ailment
        });
        map.insert(stat.to_owned(), entry);
    }
    let bundle = json!({
        "monster_constants": { "maximum_physical_damage_reduction_%": 90.0 },
        "game_constants": { "SkillDamageBaseEffectiveness": 1.0 },
        "monster_tables": { "minionLevelTable": [1.0, 2.0], "monsterAccuracyTable": [100.0, 100.0], "monsterAllyLifeTable": [100.0, 200.0], "monsterAllyDamageTable": [10.0, 20.0], "monsterAilmentThresholdTable": [100.0, 100.0], "monsterArmourTable": [1000.0, 1000.0], "monsterDamageTable": [100.0, 100.0] },
        "skill_stat_map": Value::Object(map)
    });
    pob_fixtures::poe2_constants_with(bundle).map_err(|e| e.to_string())
}

pub(crate) fn eval_build(
    skills: &Value,
    bases: &Value,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    eval_build_with_gems(skills, &json!([]), bases, items, skill_block, config_block)
}

/// Calculates a build whose game data has gem definitions, such as supports that grant skills.
pub(crate) fn eval_build_with_gems(
    skills: &Value,
    gems: &Value,
    bases: &Value,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    let data = json!({ "gems": gems, "bases": bases, "skills": skills });
    eval_build_with_data(&data, items, skill_block, config_block)
}

/// The definition of an active gem with the ID and the name of its skill, and with `tags`.
pub(crate) fn active_gem(skill: &str, tags: &[&str]) -> Value {
    json!({
        "id": format!("G/{skill}"), "name": skill, "granted_effect_id": skill, "is_support": false,
        "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": [], "secondary_granted_effect_id": null, "tags": tags
    })
}

/// `MinionModifier` stat map entry: the stat value becomes the value of the inner modifier.
pub(crate) fn minion_entry(name: &str, mod_type: &str) -> Value {
    let mut entry = map_entry("MinionModifier", "LIST", None, 0);
    entry["mods"][0]["value"] = json!({ "mod": {
        "name": name, "mod_type": mod_type, "value": null,
        "flags": 0, "keyword_flags": 0, "tags": []
    } });
    entry
}

/// Calculates a build whose game data has the `gems`, `bases`, `skills`, and `minions` of `data`.
pub(crate) fn eval_build_with_data(
    data: &Value,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    eval_build_with_raised_minions(data, "", items, skill_block, config_block)
}

/// Calculates `doc` and returns its output, mapping calculation errors to `String`.
pub(crate) fn calc_output(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Result<CalcOutput, String> {
    let parser = ModParser::from_tree(data, tree, constants);
    Ok(
        pob_poe2::calc::calculate_build(doc, tree, data, constants, &parser)
            .map_err(|e| e.to_string())?
            .output,
    )
}

/// Calculates `doc` for `purpose` with the game data and parser of `game`, and returns its output.
pub(crate) fn calc_purpose_output(
    doc: &BuildDocument,
    game: &Poe2GameData<'_>,
    purpose: pob_core::CalcPurpose,
) -> Result<CalcOutput, String> {
    let request = pob_core::CalcRequest {
        purpose,
        ..pob_core::CalcRequest::default()
    };
    Ok(pob_poe2::calc::calculate_request(doc, game, &request)
        .map_err(|e| e.to_string())?
        .output)
}

/// Syncs granted skill groups of `doc`, mapping calculation errors to `String`.
pub(crate) fn grant_groups(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Result<Option<BuildDocument>, String> {
    let parser = ModParser::from_tree(data, tree, constants);
    let game = Poe2GameData::new(tree, data, constants, &parser);
    pob_poe2::calc::with_granted_groups(doc, &game).map_err(|e| e.to_string())
}

/// Evaluates a build with the child elements `raised` of `<Build>`, which name the specters and
/// the tamed beasts.
pub(crate) fn eval_build_with_raised_minions(
    data: &Value,
    raised: &str,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    let (doc, tree, data) = build_inputs(data, raised, items, skill_block, config_block)?;
    calc_output(&doc, &tree, &data, &standard_constants()?)
}

/// What `request` gives for a build with the game data `data`.
pub(crate) fn calculate_request(
    data: &Value,
    skill_block: &str,
    config_block: &str,
    request: &pob_core::CalcRequest<'_>,
) -> Result<pob_poe2::calc::CalcResult, String> {
    let (doc, tree, data) = build_inputs(data, "", "", skill_block, config_block)?;
    let constants = standard_constants()?;
    let parser = ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
    pob_poe2::calc::calculate_request(&doc, &game, request).map_err(|e| e.to_string())
}

/// The output of the Calcs tab with the lists of its buffs, combat effects, and curses, for a
/// build with the game data `data`.
pub(crate) fn effect_lists_output(
    data: &Value,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    let request = pob_core::CalcRequest {
        purpose: pob_core::CalcPurpose::Calcs,
        lists: pob_core::CalcLists {
            effects: true,
            ..pob_core::CalcLists::default()
        },
        ..pob_core::CalcRequest::default()
    };
    Ok(calculate_request(data, skill_block, config_block, &request)?.output)
}

/// The output of the Calcs tab, with its breakdowns, for a build with the game data `data`.
pub(crate) fn calcs_output(
    data: &Value,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    let (doc, tree, data) = build_inputs(data, "", items, skill_block, config_block)?;
    let constants = standard_constants()?;
    let parser = ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
    let request = pob_core::CalcRequest {
        purpose: pob_core::CalcPurpose::Calcs,
        ..pob_core::CalcRequest::default()
    };
    Ok(pob_poe2::calc::calculate_request(&doc, &game, &request)
        .map_err(|e| e.to_string())?
        .output)
}

/// How a build uses the config options.
pub(crate) fn config_usage(
    data: &Value,
    skill_block: &str,
    config_block: &str,
) -> Result<pob_data_gen::game_data::ConfigUsage, String> {
    let request = pob_core::CalcRequest {
        config_usage: true,
        ..pob_core::CalcRequest::default()
    };
    calculate_request(data, skill_block, config_block, &request)?
        .config_usage
        .ok_or_else(|| "no config usage".to_owned())
}

/// The build, the passive tree, and the game data of a test.
pub(crate) fn build_inputs(
    data: &Value,
    raised: &str,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<(BuildDocument, PassiveTreeData, GameDataBundle), String> {
    let tree_json = r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;
    let tree: PassiveTreeData = serde_json::from_str(tree_json).map_err(|e| e.to_string())?;
    let mut tables = data.clone();
    tables["game"] = json!("poe2");
    tables["upstream_commit"] = json!("t");
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(tables))
        .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\">{raised}</Build>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>{items}\
         <Skills>{skill_block}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config_block}</ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok((doc, tree, data))
}

pub(crate) fn eval_simple(
    skills: &Value,
    skill_block: &str,
    cfg: &str,
) -> Result<CalcOutput, String> {
    eval_build(skills, &json!([]), "", skill_block, cfg)
}

pub(crate) fn gem_slot(skill_id: &str, global: bool) -> String {
    let extra = if global {
        r#" enableGlobal1="true""#
    } else {
        ""
    };
    let head = if global {
        r#"<Skill enabled="true">"#
    } else {
        r#"<Skill mainActiveSkill="1" enabled="true">"#
    };
    format!(
        r#"{head}<Gem nameSpec="{skill_id}" skillId="{skill_id}" level="1" enabled="true"{extra}/></Skill>"#
    )
}

pub(crate) fn skill_with_stat_map(
    id: &str,
    cast_time: Option<f64>,
    types: &[&str],
    base_flags: &[&str],
    constants: &Value,
    stat_map: &Value,
) -> Value {
    let empty: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": id, "is_support": false, "cast_time": cast_time,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": types, "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": empty, "reservation": empty }],
        "stat_sets": [{
            "label": null, "base_flags": base_flags, "stat_keys": [],
            "constant_stats": constants, "stat_map": stat_map,
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    }))
}

/// A spell that deals `dot` fire damage over time each second.
pub(crate) fn fire_dot_spell(id: &str, dot: f64) -> Value {
    skill_def(
        id,
        Some(1.0),
        &["Spell", "Fire", "DamageOverTime"],
        &["spell"],
        &json!([{ "key": "fire_dot", "value": dot }]),
    )
}

pub(crate) fn skill_def(
    id: &str,
    cast_time: Option<f64>,
    types: &[&str],
    base_flags: &[&str],
    constants: &Value,
) -> Value {
    skill_with_stat_map(id, cast_time, types, base_flags, constants, &json!({}))
}

/// A spell that deals `min` to `max` physical damage.
pub(crate) fn physical_spell(id: &str, min: f64, max: f64) -> Value {
    skill_def(
        id,
        Some(1.0),
        &["Spell", "Damage", "Physical"],
        &["spell", "hit"],
        &json!([{ "key": "min_phys", "value": min }, { "key": "max_phys", "value": max }]),
    )
}

pub(crate) fn fire_spell(id: &str, min: f64, max: f64) -> Value {
    skill_def(
        id,
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": min }, { "key": "max_fire", "value": max }]),
    )
}

/// A spell that deals 100 fire damage and has the stat `extra` with its `stat_map`.
pub(crate) fn fire_spell_with_extra(id: &str, extra: (&str, f64), stat_map: &Value) -> Value {
    skill_with_stat_map(
        id,
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": extra.0, "value": extra.1 }
        ]),
        stat_map,
    )
}

/// A spell whose stat `stat` gives the modifier `target` (name and type) with the value of the
/// stat, as a global effect.
pub(crate) fn global_mod_skill(
    id: &str,
    types: &[&str],
    stat: (&str, f64),
    target: (&str, &str),
    effect: (&str, &str),
) -> Value {
    let tag = json!({ "type": "GlobalEffect", "effectType": effect.0, "effectName": effect.1 });
    let mods = json!([{ "name": target.0, "mod_type": target.1, "value": null,
        "flags": 0, "keyword_flags": 0, "tags": [tag] }]);
    stat_mods_skill(id, types, stat, &mods)
}

/// A spell whose stat `stat` gives the modifier templates `mods`.
pub(crate) fn stat_mods_skill(id: &str, types: &[&str], stat: (&str, f64), mods: &Value) -> Value {
    let mapped = json!({
        "mods": mods,
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    skill_with_stat_map(
        id,
        Some(0.5),
        types,
        &["spell"],
        &json!([{ "key": stat.0, "value": stat.1 }]),
        &json!({ stat.0: mapped }),
    )
}

/// A build where a Time-Lost style rare jewel with the given `Radius:` label and lines sits in
/// socket node 2 of the tree. `allocated` lists the nodes, and `skills` are the `<Skill>` elements.
pub(crate) fn jewel_build(
    allocated: &str,
    jewel_lines: &str,
    radius: &str,
    skills: &str,
) -> Result<BuildDocument, String> {
    let xml = format!(
        r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec classId="7" nodes="{allocated}"><Sockets><Socket itemId="1" nodeId="2"/></Sockets></Spec></Tree>
        <Items><Item id="1">Rarity: RARE
Test Jewel
Time-Lost Ruby
Radius: {radius}
{jewel_lines}</Item></Items>
        <Skills>{skills}</Skills><Config activeConfigSet="1"><ConfigSet id="1"/></Config></PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml).map_err(|e| format!("invalid build: {e}"))
}

/// Calculates a build with an empty game data bundle and the jewel of [`jewel_build`].
pub(crate) fn calc_jewel_build(
    tree: &PassiveTreeData,
    allocated: &str,
    jewel_lines: &str,
    radius: &str,
) -> Result<pob_poe2::calc::CalcResult, String> {
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(
        json!({"game":"poe2","upstream_commit":"t","gems":[],"bases":[],"skills":[]}),
    ))
    .map_err(|e| e.to_string())?;
    let doc = jewel_build(allocated, jewel_lines, radius, "")?;
    let constants = standard_constants()?;
    let parser = ModParser::from_tree(&data, tree, &constants);
    pob_poe2::calc::calculate_build(&doc, tree, &data, &constants, &parser)
        .map_err(|e| e.to_string())
}

/// Build XML items equipping a `Short Bow` in the main hand.
pub(crate) const BOW_ITEMS: &str = r#"<Items activeItemSet="1"><Item id="1">
Rarity: NORMAL
Short Bow
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#;

/// Build XML items equipping a `Tower Shield` in the off-hand.
pub(crate) const SHIELD_ITEMS: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTower Shield</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>";

/// Base data containing the `Tower Shield` with 26% block chance.
pub(crate) fn shield_bases() -> Value {
    json!([{
        "implicit_mod_types": [],
        "name": "Tower Shield", "item_type": "Tower Shield", "tags": [], "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "armour": {
            "armour_min": 50.0, "armour_max": 50.0, "evasion_min": 0.0, "evasion_max": 0.0,
            "energy_shield_min": 0.0, "energy_shield_max": 0.0, "ward_min": 0.0, "ward_max": 0.0,
            "block_chance": 26.0, "movement_penalty": 0.0
        }
    }])
}

/// The card of `text` with what a build of `data`, `items`, and `config_block` gives it.
pub(crate) fn card_in_build(
    data: &Value,
    items: &str,
    config_block: &str,
    text: &str,
) -> Result<pob_core::item::card::ItemCard, String> {
    let (doc, tree, data) = build_inputs(data, "", items, "", config_block)?;
    let constants = standard_constants()?;
    let parser = ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        parser: &parser,
        conquest_source: None,
    };
    let request = pob_core::CalcRequest {
        lists: pob_core::CalcLists {
            item_card: true,
            ..pob_core::CalcLists::default()
        },
        ..pob_core::CalcRequest::default()
    };
    let context = pob_poe2::calc::calculate_request(&doc, &game, &request)
        .map_err(|e| e.to_string())?
        .item_card
        .ok_or("no item card context")?;
    let raw = pob_core::build_xml::RawItem {
        text: text.to_owned(),
        ..pob_core::build_xml::RawItem::default()
    };
    let mut card = pob_poe2::calc::item_card(&raw, &data, &constants, &parser, 1);
    context.apply(&mut card);
    Ok(card)
}
