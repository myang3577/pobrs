//! Import of tree and skill sets from the `PoE` 2 in-game build planner.

mod items;
mod new_build;
#[cfg(test)]
mod new_build_tests;
mod skills;
mod tree;
mod wire;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use super::{next_set_id, push_tree_spec};
use crate::build_state::passive::{choose_attribute, drop_disconnected_spec_nodes};
use crate::{BuildError, BuildState, GameData};

pub(crate) use new_build::{is_planner_build, planner_build};
pub(crate) use wire::is_json;

/// Part of a planner file to add as a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerImport {
    /// Passive tree.
    Tree,
    /// Socket groups and their support gems.
    Skills,
}

/// Drops the passives of the imported spec `index` that have no path to the class start and
/// chooses the attributes of the others. Returns the warnings of the import.
fn settle_spec(
    doc: &mut BuildDocument,
    index: usize,
    data: &GameData,
    mut report: tree::TreeReport,
) -> Vec<String> {
    let before = doc.specs[index].nodes.len();
    drop_disconnected_spec_nodes(doc, index, data);
    let spec = &mut doc.specs[index];
    let disconnected = before - spec.nodes.len();
    for (id, attribute) in report.attributes {
        if spec.nodes.contains(&id) {
            choose_attribute(spec, Some(&data.tree), &[id], attribute.unwrap_or_default());
        }
    }
    if disconnected != 0 {
        report.warnings.push(format!(
            "{disconnected} passive(s) aren't connected to the class start and were skipped."
        ));
    }
    report.warnings
}

impl BuildState {
    /// Adds and activates a set from a `PoE` 2 planner file. Returns any import warnings.
    ///
    /// # Errors
    ///
    /// Returns an error if the file is invalid, the active build is not `PoE` 2, or its data
    /// is unavailable.
    pub fn import_planner_set(
        &mut self,
        text: &str,
        kind: PlannerImport,
    ) -> Result<Vec<String>, BuildError> {
        let file = wire::parse(text)?;
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            if doc.game != Game::Poe2 {
                return Err(BuildError::InvalidInput(
                    "only Path of Exile 2 builds can import planner sets".to_owned(),
                ));
            }
            let data = state
                .game_data_shared(Game::Poe2)
                .ok_or(BuildError::GameDataNotLoaded(Game::Poe2))?;
            match kind {
                PlannerImport::Tree => {
                    let (spec, report) = tree::read(doc, &data.tree, &file);
                    let index = doc.specs.len();
                    push_tree_spec(state, spec, true)?;
                    let doc = state.active_build_mut()?;
                    Ok(settle_spec(doc, index, &data, report))
                }
                PlannerImport::Skills => {
                    let id = next_set_id(&doc.skill_sets)?;
                    let (set, warnings) = skills::read(doc, &data.data, &file, id);
                    let doc = state.active_build_mut()?;
                    doc.skill_sets.push(set);
                    doc.active_skill_set = id;
                    Ok(warnings)
                }
            }
        })
    }
}
