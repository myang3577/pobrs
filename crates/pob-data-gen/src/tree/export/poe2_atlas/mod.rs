//! Builds the `PoE 2` Atlas passive tree from the files of the local game client. GGG publishes
//! no export of it. The passive skill graph (`AtlasSkillGraph.psg`) places the nodes and their
//! links, `PassiveSkills` holds the text of each node, and `AtlasPassiveSkillSubTrees`,
//! `AtlasClassPassiveClasses`, and `AtlasClassPassives` hold the sub-trees and the Masters.

mod graph;
mod masters;
mod nodes;
mod subtrees;
mod tables;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::PassiveGraph;

use self::graph::{membership, place_nodes};
use self::nodes::build_nodes;
use self::tables::Tables;
use super::super::atlas::{AtlasTreeData, AtlasVariant};
use super::super::{PassiveTreeData, RawPassiveTreeData};
use crate::assets::game_files::{OpenInstall, read_table, text};

/// The `PassiveSkillTrees` row of the Atlas tree.
const ATLAS_TREE_ID: &str = "Atlas";

/// Builds the Atlas tree `version` from the open client install. `source` names the client
/// build, which the bundle records as its upstream commit.
pub(crate) fn build(
    version: &str,
    source: &str,
    install: &OpenInstall,
) -> Result<AtlasTreeData, String> {
    let graph = read_graph(install)?;
    let tables = Tables::read(install)?;
    let roots = membership(&graph)?;
    let (groups, placements) = place_nodes(&graph)?;
    let built = build_nodes(&tables, &graph, &roots, placements)?;
    let tree: PassiveTreeData = RawPassiveTreeData {
        game: Game::Poe2,
        tree_version: version.to_owned(),
        upstream_commit: source.to_owned(),
        classes: Vec::new(),
        alternate_ascendancies: Vec::new(),
        groups,
        nodes: built.nodes,
        image_nodes: Vec::new(),
        attribute_options: Vec::new(),
        mastery_effects: BTreeMap::new(),
    }
    .try_into()?;
    let (main, subtrees) = subtrees::build(install, &tables, &tree, &built.node_info)?;
    let raw = serde_json::json!({
        "variant": AtlasVariant::Standard,
        "tree": tree,
        "start_node": main.start_node,
        "points": main.points,
        "gateways": [],
        "subtrees": subtrees,
        "node_info": built.node_info,
        "masters": masters::build(install, &tables)?,
    });
    serde_json::from_value(raw).map_err(|err| err.to_string())
}

/// Reads the passive skill graph that the `Atlas` row of `PassiveSkillTrees` names.
fn read_graph(install: &OpenInstall) -> Result<PassiveGraph, String> {
    let trees = read_table(install, "PassiveSkillTrees")?;
    let mut graph_path = None;
    for row in trees.rows() {
        if text(row, "Id")? == ATLAS_TREE_ID {
            graph_path = Some(text(row, "PassiveSkillGraph")?);
        }
    }
    let path = graph_path
        .map(|path| format!("{path}.psg"))
        .ok_or("PassiveSkillTrees has no Atlas row")?;
    let data = install
        .files
        .read(&path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    PassiveGraph::parse(&data).map_err(|err| format!("failed to parse {path}: {err}"))
}
