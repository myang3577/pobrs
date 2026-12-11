//! Minimal environment for unit tests of single calculation stages.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::{Env, build_env};

/// Builds an environment of a level 1 Marauder without gear, skills, or game data.
pub(in crate::calc) fn empty_env<'a>(
    doc: &'a BuildDocument,
    tree: &PassiveTreeData,
    data: &'a GameDataBundle,
) -> Result<Env<'a>, Box<dyn std::error::Error>> {
    Ok(build_env(doc, tree, data, None)?)
}

/// The build document, passive tree, and game data that [`empty_env`] expects.
pub(in crate::calc) fn empty_inputs()
-> Result<(BuildDocument, PassiveTreeData, GameDataBundle), Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build className=\"Marauder\"/><Tree><Spec nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    let tree = serde_json::from_str(
        r#"{
            "mastery_effects": {},
            "game":"poe1",
            "tree_version":"3_30",
            "upstream_commit":"",
            "classes":[{"id":0,"name":"Marauder","base_str":32,"base_dex":14,"base_int":14,"start_node":1,"ascendancies":[]}],
            "groups":[],
            "nodes":[{"mastery_effect_ids": [], "id":1,"name":"Marauder","kind":"class_start","out_edges":[],"in_edges":[],"stats":[],"grant_passive_points":0}]
        }"#,
    )?;
    let data = serde_json::from_str(
        r#"{"minions": {}, "uniques": [], "item_affixes": [], "legion": {"nodes": [], "additions": [], "abyss_notable_names": {}}, "game":"poe1","upstream_commit":"","bases":[],"gems":[],"skills":[]}"#,
    )?;
    Ok((doc, tree, data))
}
