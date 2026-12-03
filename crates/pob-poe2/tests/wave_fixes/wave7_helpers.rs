//! Helpers shared by the wave 7 `PoE` 2 regression tests.

use serde_json::{Value, json};

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::{GameConstantsBundle, SkillStatMapping};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcOutput, calculate_build_with_constants};

use crate::common::{skill_with_stat_map, wave4_constants};

/// Reads a required numeric output stat.
pub(super) fn num(out: &CalcOutput, name: &str) -> Result<f64, String> {
    out.number(name)
        .ok_or_else(|| format!("missing numeric output {name}"))
}

/// Builds a minimal tree and constants bundle with custom `skill_stat_map` entries.
pub(super) fn tree_and_constants(
    stat_entries: &[(&str, Value)],
) -> Result<(PassiveTreeData, GameConstantsBundle), String> {
    let tree_json = r#"{"game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;
    let tree: PassiveTreeData = serde_json::from_str(tree_json).map_err(|e| e.to_string())?;
    let mut constants = wave4_constants()?;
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

/// Evaluates a build XML document with `(gems, bases, skills)` JSON data.
pub(super) fn eval_fixture(
    tree: &PassiveTreeData,
    constants: &GameConstantsBundle,
    bundle: (&Value, &Value, &Value),
    items_xml: &str,
    skills_xml: &str,
    config_xml: &str,
) -> Result<CalcOutput, String> {
    let (gems, bases, skills) = bundle;
    let data: GameDataBundle = serde_json::from_value(json!({
        "game": "poe2", "upstream_commit": "t",
        "gems": gems, "bases": bases, "skills": skills
    }))
    .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>{items_xml}\
         <Skills>{skills_xml}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config_xml}</ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(calculate_build_with_constants(&doc, tree, &data, constants).output)
}

/// Builds a `Mod` entry JSON object for `skill_stat_map`.
pub(super) fn mod_json(name: &str, mod_type: &str, value: &Value, tags: &Value) -> Value {
    json!({
        "name": name, "mod_type": mod_type, "value": value,
        "flags": 0, "keyword_flags": 0, "tags": tags
    })
}

/// Builds a `GlobalEffect` buff tag JSON object.
pub(super) fn buff_tag(effect_name: &str) -> Value {
    json!([{ "type": "GlobalEffect", "effectType": "Buff", "effectName": effect_name }])
}

/// Builds a weapon base item JSON definition.
pub(super) fn weapon_base(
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
        "name": name, "item_type": item_type, "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "weapon": weapon
    })
}

/// Builds a skill definition with explicit `constant_stats` and `stat_map`.
pub(super) fn mapped_skill(
    id: &str,
    cast_time: Option<f64>,
    types: &[&str],
    base_flags: &[&str],
    constants: &Value,
    stat_map: &Value,
) -> Value {
    skill_with_stat_map(id, cast_time, types, base_flags, constants, stat_map)
}

/// Builds a buff skill that activates a single `skill_stat_map` entry.
pub(super) fn stat_buff_skill(id: &str, stat_key: &str, entry: &SkillStatMapping) -> Value {
    mapped_skill(
        id,
        Some(0.5),
        &["Spell", "Buff"],
        &["spell"],
        &json!([{ "key": stat_key, "value": 1.0 }]),
        &json!({ stat_key: entry }),
    )
}
