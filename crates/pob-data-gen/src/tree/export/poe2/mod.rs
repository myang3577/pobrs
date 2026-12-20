//! Normalizes the tagged GGG tree with the rules of upstream `passivetree_ggg.lua`.

mod choices;
mod classes;
mod connections;
mod nodes;
mod positions;
mod source;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use pob_core::item::escape_ggg_string;

use super::super::{PassiveTreeData, RawPassiveTreeData};
use super::read_json;
use crate::assets::game_files::GameInstall;
use crate::extract::sanitise_text;
use crate::extract::tables::{col_int, col_str, read_table};

pub(super) fn build(
    version: &str,
    commit: &str,
    input: &Path,
    install: &GameInstall,
) -> Result<PassiveTreeData, String> {
    let source = read_json(input)?;
    let install = install.open(Game::Poe2)?;
    let table = read_table(&install.files, &install.schema, Game::Poe2, "ascendancy")?;
    let mut distances = BTreeMap::new();
    for row in table.rows() {
        let id = col_str(row, "Id")?;
        distances.entry(id).or_insert(col_int(row, "distanceTree")?);
    }
    convert(version, commit, &source, &distances)
}

fn convert(
    version: &str,
    commit: &str,
    source: &source::SourceTree,
    distances: &BTreeMap<String, i32>,
) -> Result<PassiveTreeData, String> {
    let ascendancies = classes::ascendancy_names(source);
    let mut classes = classes::build_classes(source, &ascendancies)?;
    let groups = positions::groups(source, &mut classes, distances)?;
    let (nodes, image_nodes) = nodes::build_nodes(source, &ascendancies)?;
    RawPassiveTreeData {
        game: Game::Poe2,
        tree_version: version.to_owned(),
        upstream_commit: commit.to_owned(),
        classes,
        alternate_ascendancies: Vec::new(),
        groups,
        nodes,
        image_nodes,
        attribute_options: choices::attributes(source)?,
        mastery_effects: BTreeMap::new(),
    }
    .try_into()
}

fn stats(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|line| sanitise_text(&escape_ggg_string(line)))
        .collect()
}

fn node_id(key: &str) -> Result<u32, String> {
    if key == "root" {
        return Ok(0);
    }
    key.parse()
        .map_err(|err| format!("invalid passive id {key:?}: {err}"))
}
