//! Gem levels, defense gain wordings, and radius jewel scaling.

use crate::parse_mod;
use pob_core::mod_db::{ModType, ModValue};
use serde_json::json;

use super::equipment_and_skill_gates::plain_base;
use crate::common::{active_gem, calc_jewel_build, eval_build_with_gems, eval_simple, skill_def};

fn gem_level_of(corrupt_level: i32, level: u32) -> Result<f64, String> {
    let mut skill = skill_def("Lvl", Some(1.0), &["Spell"], &["spell"], &json!([]));
    skill["levels"] = json!(
        (1..=20)
            .map(|n| json!({
                "stat_interpolation": [],
                "level": n, "level_requirement": 1, "cost": {}, "reservation": {}
            }))
            .collect::<Vec<_>>()
    );
    let block = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Lvl" skillId="Lvl" level="{level}" corruptLevel="{corrupt_level}" enabled="true"/></Skill>"#
    );
    let out = eval_simple(&json!([skill]), &block, "")?;
    out.number("GemLevel")
        .ok_or_else(|| "GemLevel is missing".to_owned())
}

#[test]
fn corrupt_level_adds_to_the_gem_level_with_a_floor_of_one() -> Result<(), String> {
    assert_eq!(gem_level_of(0, 15)?, 15.0);
    assert_eq!(gem_level_of(1, 15)?, 16.0);
    assert_eq!(gem_level_of(-1, 15)?, 14.0);
    assert_eq!(gem_level_of(-1, 1)?, 1.0);
    Ok(())
}

#[test]
fn gem_level_adds_level_modifiers_past_the_levels_of_the_skill() -> Result<(), String> {
    // Raise Shield of an item has only level 1. With +7 levels upstream shows level 8, and
    // calculates with level 1 (`CalcActiveSkill.lua:791-816`, `CalcPerform.lua:3716-3727`).
    let mut skill = skill_def("Lvl", Some(1.0), &["Spell"], &["spell"], &json!([]));
    skill["levels"] = json!([{
        "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {}
    }]);
    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: RARE\nLevel Ring\nIron Ring\n+7 to Level of all Skills</Item>\
        <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>";
    let block = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Lvl" skillId="Lvl" level="1" enabled="true"/></Skill>"#;
    let bases = json!([plain_base("Iron Ring", "Ring")]);
    let gems = json!([active_gem("Lvl", &["spell"])]);
    let out = eval_build_with_gems(&json!([skill]), &gems, &bases, items, block, "")?;
    assert_eq!(out.number("GemLevel"), Some(8.0));
    Ok(())
}

#[test]
fn defense_gain_accepts_only_the_upstream_targets() {
    for (line, name) in [
        (
            "Gain 10% of Evasion Rating as extra Armour",
            "EvasionGainAsArmour",
        ),
        (
            "Gain 10% of Armour as extra maximum Energy Shield",
            "ArmourGainAsEnergyShield",
        ),
        ("Gain 10% of Maximum Life as Armour", "LifeGainAsArmour"),
        (
            "Gain 10% of Maximum Mana added as Energy Shield",
            "ManaGainAsEnergyShield",
        ),
        (
            "Gain 10% of Armour as extra maximum Runic Ward",
            "ArmourGainAsWard",
        ),
    ] {
        let result = parse_mod(line);
        assert_eq!(result.unparsed_remainder, None, "{line}");
        assert_eq!(result.mods.len(), 1, "{line}");
        assert_eq!(result.mods[0].name, name, "{line}");
        assert_eq!(result.mods[0].mod_type, ModType::Base, "{line}");
        assert_eq!(result.mods[0].value, ModValue::Number(10.0), "{line}");
    }
    for line in [
        "Gain 10% of Armour as extra Evasion Rating",
        "Gain 10% of Armour as extra maximum Life",
        "Gain 10% of Armour as extra maximum Mana",
        "Gain 10% of Armour as extra Energy Shield",
    ] {
        assert!(!parse_mod(line).is_complete(), "{line}");
    }
}

/// Builds a one-socket tree: a jewel socket (node 2) next to two small nodes, one of them far
/// outside every radius, and a Time-Lost style jewel in the socket.
fn radius_build(jewel_lines: &str, radius: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    let tree_json = r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t",
        "groups":[
          {"id":1,"x":0.0,"y":0.0,"orbits":[0],"nodes":[1,2]},
          {"id":2,"x":100.0,"y":0.0,"orbits":[0],"nodes":[3]},
          {"id":3,"x":5000.0,"y":0.0,"orbits":[0],"nodes":[4]}],
        "nodes":[
          {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"class_start","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0},
          {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":2,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0},
          {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":3,"name":"Near","kind":"normal","stats":["+10 to Strength"],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":2,"orbit":0,"orbit_index":0},
          {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":4,"name":"Far","kind":"normal","stats":["+10 to Strength"],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":3,"orbit":0,"orbit_index":0}],
        "classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;
    let tree: pob_data_gen::tree::PassiveTreeData =
        serde_json::from_str(tree_json).map_err(|e| e.to_string())?;
    Ok(calc_jewel_build(&tree, "2,3,4", jewel_lines, radius)?.output)
}

#[test]
fn radius_jewel_lines_apply_only_to_allocated_small_nodes_in_the_radius() -> Result<(), String> {
    let out = radius_build(
        "Small Passive Skills in Radius also grant +5 to Dexterity",
        "Small",
    )?;
    assert_eq!(out.number("Dex"), Some(12.0));
    assert_eq!(out.number("Str"), Some(27.0));
    Ok(())
}

#[test]
fn radius_jewel_effect_scales_node_and_granted_stats() -> Result<(), String> {
    let out = radius_build(
        "Small Passive Skills in Radius also grant +4 to Dexterity\n50% increased Effect of Small Passive Skills in Radius",
        "Small",
    )?;
    assert_eq!(out.number("Dex"), Some(7.0 + 6.0));
    assert_eq!(out.number("Str"), Some(7.0 + 15.0 + 10.0));
    Ok(())
}

#[test]
fn radius_label_selects_the_ring() -> Result<(), String> {
    let line = "Small Passive Skills in Radius also grant +5 to Dexterity";
    assert_eq!(radius_build(line, "Large")?.number("Dex"), Some(12.0));
    assert_eq!(radius_build(line, "Nowhere")?.number("Dex"), Some(7.0));
    Ok(())
}
