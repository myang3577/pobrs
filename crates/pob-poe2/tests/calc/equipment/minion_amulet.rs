//! The keystone that gives the bonuses of the amulet to the minions.

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::json;

use crate::common::builders::{num, sorceress_class};
use crate::common::standard_constants;

fn strength(nodes: &str) -> Result<f64, String> {
    let node = |id: u32, name: &str, kind: &str| {
        json!({ "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": name, "kind": kind, "stats": [],
            "in_edges": [], "out_edges": [], "grant_passive_points": 0 })
    };
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": [], "classes": [sorceress_class()],
        "nodes": [
            node(1, "Start", "normal"),
            node(39935, "Renamed Keystone", "keystone"),
            node(999, "Necromantic Talisman", "keystone")
        ]
    }))
    .map_err(|e| e.to_string())?;
    let data = serde_json::from_value(pob_fixtures::complete_game_data(
        json!({ "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": [] }),
    ))
    .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"{nodes}\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest\nAmulet\nImplicits: 0\n+10 to Strength</Item>\
         <ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"1\"/></ItemSet></Items><Skills/>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let out = calculate_build(&doc, &tree, &data, &standard_constants()?)
        .map_err(|e| e.to_string())?
        .output;
    num(&out, "Str")
}

#[test]
fn necromantic_talisman_takes_the_amulet_from_the_player() -> Result<(), String> {
    assert_eq!(strength("1")?, 17.0);
    // Matching keys by passive node ID (39935), not display name.
    assert_eq!(strength("1,999")?, 17.0);
    assert_eq!(strength("1,39935")?, 7.0);
    Ok(())
}
