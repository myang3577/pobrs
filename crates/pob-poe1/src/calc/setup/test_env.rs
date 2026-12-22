//! Minimal environment for unit tests of single calculation stages.

use std::cell::OnceCell;

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::{Env, build_env};
use crate::calc::{CalcError, Poe1GameData};
use crate::mod_parser::ModParser;

/// The input of a calculation: a level 1 Marauder without gear, skills, or game data.
pub(in crate::calc) struct EmptyInputs {
    own_doc: OnceCell<BuildDocument>,
    pub(in crate::calc) doc: BuildDocument,
    pub(in crate::calc) tree: PassiveTreeData,
    pub(in crate::calc) data: GameDataBundle,
    pub(in crate::calc) constants: Poe1Constants,
    pub(in crate::calc) parser: ModParser,
}

impl EmptyInputs {
    /// Builds the environment of the inputs.
    pub(in crate::calc) fn env(&self) -> Result<Env<'_>, CalcError> {
        let data = Poe1GameData {
            tree: &self.tree,
            data: &self.data,
            constants: &self.constants,
            parser: &self.parser,
        };
        build_env(
            &self.doc,
            &self.own_doc,
            &data,
            (CalcMode::Effective, None, None),
        )
    }
}

/// Returns the inputs of an empty build.
pub(in crate::calc) fn empty_inputs() -> Result<EmptyInputs, Box<dyn std::error::Error>> {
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
            "nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"Marauder","kind":"class_start","out_edges":[],"in_edges":[],"stats":[],"grant_passive_points":0}]
        }"#,
    )?;
    let data = serde_json::from_value(pob_fixtures::complete_game_data(
        serde_json::json!({"game": "poe1", "upstream_commit": ""}),
    ))?;
    let parser = ModParser::from_tree(&data, &tree);
    Ok(EmptyInputs {
        own_doc: OnceCell::new(),
        doc,
        tree,
        data,
        constants: pob_fixtures::poe1_constants()?,
        parser,
    })
}
