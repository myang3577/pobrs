//! Builds from files of the `PoE` 2 in-game build planner.

mod items;
mod new_build;
#[cfg(test)]
mod new_build_tests;
mod skills;
mod tree;
mod wire;

use pob_core::build_xml::BuildDocument;

use crate::GameData;
use crate::build_state::passive::{choose_attribute, drop_disconnected_spec_nodes};

pub(crate) use new_build::{is_planner_build, planner_build};
pub(crate) use wire::is_json;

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
