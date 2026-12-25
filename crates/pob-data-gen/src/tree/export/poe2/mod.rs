//! Builds the `PoE` 2 passive skill tree bundle directly from the pinned local game install
//! (`Metadata/PassiveSkillGraph.psg`, `.datc64` tables, `Art/UIImages1.txt`, and
//! `passive_skill_stat_descriptions.csd`), matching upstream `Export/Scripts/passivetree.lua`.

mod classes;
pub(crate) mod core_tables;
mod node_details;
mod nodes;
mod positions;
mod tables;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{GameFiles, PassiveGraph, SpecSchema};

use super::super::{Orbits, PassiveTreeData, RawPassiveTreeData};
use crate::assets::game_files::GameInstall;

/// Builds the `PoE` 2 passive tree bundle for `version` from `install`.
///
/// # Errors
///
/// Returns an error if the game install does not match the pinned build or any required `.psg`,
/// `.datc64`, `.csd`, or UI image file fails to parse.
pub(crate) fn build(
    version: &str,
    commit: &str,
    install: &GameInstall,
) -> Result<PassiveTreeData, String> {
    let open = install.open(Game::Poe2)?;
    build_from_files(version, commit, &open.files, &open.schema)
}

/// Builds the `PoE` 2 passive tree bundle from an already-opened [`GameFiles`] and [`SpecSchema`].
pub(crate) fn build_from_files(
    version: &str,
    commit: &str,
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<PassiveTreeData, String> {
    let tables = tables::TreeTables::load(files, schema)?;
    let psg_path = tables.default_psg_path()?;
    let psg_bytes = files
        .read(&psg_path)
        .map_err(|err| format!("failed to read {psg_path}: {err}"))?;
    let psg = PassiveGraph::parse(&psg_bytes)
        .map_err(|err| format!("failed to parse {psg_path}: {err}"))?;

    let mut class_data = classes::build_classes(&psg, &tables)?;
    let attribute_options = classes::build_attribute_options(&tables)?;
    let mut built = nodes::build_graph(&psg, &tables, &class_data.replacements)?;

    positions::place_ascendancies(
        &psg,
        &mut built,
        &mut class_data,
        Orbits::of(Game::Poe2, version),
    )?;

    RawPassiveTreeData {
        game: Game::Poe2,
        tree_version: version.to_owned(),
        upstream_commit: commit.to_owned(),
        classes: class_data.classes,
        alternate_ascendancies: Vec::new(),
        groups: built.groups.into_values().collect(),
        nodes: built.nodes,
        image_nodes: built.image_nodes,
        attribute_options,
        mastery_effects: BTreeMap::new(),
    }
    .try_into()
}
