//! Builders shared by the calculation test files.

use serde_json::{Value, json};

use pob_core::build_xml::BuildDocument;
use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcOutput, Poe2GameData, calculate_request};

use crate::common::{skill_with_stat_map, standard_constants};

/// Reads a required numeric output stat.
pub(crate) fn num(out: &CalcOutput, name: &str) -> Result<f64, String> {
    out.number(name)
        .ok_or_else(|| format!("missing numeric output {name}"))
}

/// Builds a minimal tree and constants bundle with custom `skill_stat_map` entries.
pub(crate) fn tree_and_constants(
    stat_entries: &[(&str, Value)],
) -> Result<(PassiveTreeData, Poe2Constants), String> {
    let tree_json = r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;
    let tree: PassiveTreeData = serde_json::from_str(tree_json).map_err(|e| e.to_string())?;
    let mut constants = standard_constants()?;
    for (key, mods) in stat_entries {
        let entry = json!({
            "mods": mods, "groups": [], "div": null,
            "mult": null, "value": null, "base": null, "skill_flag": null
        });
        constants.skill_stat_map.insert(
            (*key).to_owned(),
            serde_json::from_value(entry).map_err(|e| e.to_string())?,
        );
    }
    Ok((tree, constants))
}

/// Evaluates a build with the skills `skills_xml` and the game data `bundle`: the gems, the
/// bases, and the skills.
pub(crate) fn eval_fixture(
    tree: &PassiveTreeData,
    constants: &Poe2Constants,
    bundle: (&Value, &Value, &Value),
    items_xml: &str,
    skills_xml: &str,
    config_xml: &str,
) -> Result<CalcOutput, String> {
    let xml = (items_xml, skills_xml, config_xml);
    fixture_output(tree, constants, bundle, xml, CalcPurpose::Main)
}

/// Like [`eval_fixture`], for the Calcs tab, which records the breakdowns.
pub(crate) fn calcs_fixture(
    tree: &PassiveTreeData,
    constants: &Poe2Constants,
    bundle: (&Value, &Value, &Value),
    (items_xml, skills_xml, config_xml): (&str, &str, &str),
) -> Result<CalcOutput, String> {
    let xml = (items_xml, skills_xml, config_xml);
    fixture_output(tree, constants, bundle, xml, CalcPurpose::Calcs)
}

fn fixture_output(
    tree: &PassiveTreeData,
    constants: &Poe2Constants,
    (gems, bases, skills): (&Value, &Value, &Value),
    (items_xml, skills_xml, config_xml): (&str, &str, &str),
    purpose: CalcPurpose,
) -> Result<CalcOutput, String> {
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t",
        "gems": gems, "bases": bases, "skills": skills
    })))
    .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>{items_xml}\
         <Skills>{skills_xml}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config_xml}</ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, tree);
    let game = Poe2GameData {
        tree,
        data: &data,
        constants,
        parser: &parser,
        conquest_source: None,
    };
    let request = CalcRequest {
        purpose,
        ..CalcRequest::default()
    };
    Ok(calculate_request(&doc, &game, &request).output)
}

/// Builds a `Mod` entry JSON object for `skill_stat_map`.
pub(crate) fn mod_json(name: &str, mod_type: &str, value: &Value, tags: &Value) -> Value {
    json!({
        "name": name, "mod_type": mod_type, "value": value,
        "flags": 0, "keyword_flags": 0, "tags": tags
    })
}

/// Builds a `GlobalEffect` buff tag JSON object.
pub(crate) fn buff_tag(effect_name: &str) -> Value {
    json!([{ "type": "GlobalEffect", "effectType": "Buff", "effectName": effect_name }])
}

/// Builds a weapon base item JSON definition.
pub(crate) fn weapon_base(
    name: &str,
    item_type: &str,
    phys: f64,
    crit: f64,
    rate: f64,
    reload: Option<f64>,
) -> Value {
    let mut weapon = json!({
        "phys_min": phys, "phys_max": phys * 2.0,
        "fire_min": 0, "fire_max": 0, "cold_min": 0, "cold_max": 0,
        "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0,
        "crit_chance_base": crit, "attack_rate_base": rate, "range": 10
    });
    if let Some(rt) = reload {
        weapon["reload_time_base"] = json!(rt);
    }
    json!({
        "implicit_mod_types": [],
        "name": name, "item_type": item_type, "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "weapon": weapon
    })
}

/// Builds an armor base item JSON definition with its armor, evasion, energy shield, and ward.
pub(crate) fn armor_base(name: &str, item_type: &str, [ar, ev, es, ward]: [f64; 4]) -> Value {
    json!({
        "implicit_mod_types": [],
        "name": name, "item_type": item_type, "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false,
        "armour": {
            "armour_min": ar, "armour_max": ar, "evasion_min": ev, "evasion_max": ev,
            "energy_shield_min": es, "energy_shield_max": es, "ward_min": ward,
            "ward_max": ward, "block_chance": 0.0, "movement_penalty": 0.0
        }
    })
}

/// Builds a skill definition with explicit `constant_stats` and `stat_map`.
pub(crate) fn mapped_skill(
    id: &str,
    cast_time: Option<f64>,
    types: &[&str],
    base_flags: &[&str],
    constants: &Value,
    stat_map: &Value,
) -> Value {
    skill_with_stat_map(id, cast_time, types, base_flags, constants, stat_map)
}

/// A modifier template of `name` that takes the value of its stat (`mergeLevelMod`).
pub(crate) fn stat_mod(name: &str, mod_type: &str, tags: &Value) -> Value {
    mod_json(name, mod_type, &Value::Null, tags)
}

/// A `skill_stat_map` entry that maps a stat to `template`.
pub(crate) fn stat_mapping(template: &Value) -> Value {
    json!({ "mods": [template], "groups": [], "div": null, "mult": null,
        "value": null, "base": null, "skill_flag": null })
}

/// A buff skill with a stat for each `(value, template)`. Each stat maps to its template.
pub(crate) fn stat_buff_skill(id: &str, stats: &[(f64, Value)]) -> Value {
    let key = |index: usize| format!("{id}_{index}");
    let constants: Vec<Value> = (stats.iter().enumerate())
        .map(|(index, (value, _))| json!({ "key": key(index), "value": value }))
        .collect();
    let stat_map: serde_json::Map<String, Value> = (stats.iter().enumerate())
        .map(|(index, (_, template))| (key(index), stat_mapping(template)))
        .collect();
    mapped_skill(
        id,
        Some(0.5),
        &["Spell", "Buff"],
        &["spell"],
        &json!(constants),
        &Value::Object(stat_map),
    )
}

/// The Sorceress class entry of the minimal test passive trees.
pub(crate) fn sorceress_class() -> Value {
    json!({ "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
        "base_str": 7, "base_dex": 7, "base_int": 15 })
}

/// A Silver Charm item base.
pub(crate) fn silver_charm() -> Value {
    json!({
        "implicit_mod_types": [],
        "name": "Silver Charm", "item_type": "Charm", "tags": [], "req_level": 12,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "charm": { "life": 0.0, "mana": 0.0, "duration": 4.0, "charges_used": 20.0,
                   "charges_max": 20.0, "buff": [] }
    })
}

/// A life flask item base.
pub(crate) fn life_flask() -> Value {
    json!({
        "implicit_mod_types": [],
        "name": "Ultimate Life Flask", "item_type": "Flask", "sub_type": "Life", "tags": [],
        "req_level": 60, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "flask": { "life": 920.0, "mana": 0.0, "duration": 3.0, "charges_used": 10.0,
                   "charges_max": 75.0, "buff": [] }
    })
}

/// Items XML that equips a "Slow Mace" in Weapon 1 and a "Fast Mace" in Weapon 2.
pub(crate) const DUAL_MACE_ITEMS: &str = r#"<Items activeItemSet="1">
    <Item id="1">Rarity: NORMAL
Slow Mace
</Item>
    <Item id="2">Rarity: NORMAL
Fast Mace
</Item>
    <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Weapon 2" itemId="2"/></ItemSet>
</Items>"#;

/// Bases (1.0 APS main hand, 3.0 APS off hand) and `DualStrike` skill for [`DUAL_MACE_ITEMS`].
pub(crate) fn dual_mace_data() -> (Value, Value) {
    let skill = mapped_skill(
        "DualStrike",
        None,
        &["Attack", "Melee"],
        &["attack", "hit", "melee"],
        &json!([]),
        &json!({}),
    );
    let bases = json!([
        weapon_base("Slow Mace", "One Hand Mace", 50.0, 50.0, 1.0, None),
        weapon_base("Fast Mace", "One Hand Mace", 50.0, 50.0, 3.0, None)
    ]);
    (bases, json!([skill]))
}
