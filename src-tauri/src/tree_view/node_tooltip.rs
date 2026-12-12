//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua`): the lines
//! that the parser does not support, the threshold jewels that a socket supports, and the skills
//! that a node grants.

use pob_app::GameBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::{TreeGraphView, TreeNodeView};

/// Adds the unsupported lines and the granted skills of `nodes` and of their mastery effects.
pub(crate) fn add_text_tooltips(nodes: &mut [TreeNodeView], bundle: &GameBundle) {
    for view in nodes {
        view.unsupported_lines = bundle.unsupported_stat_lines(&view.stats);
        view.granted_skills = bundle.node_granted_skills(&view.stats);
        for effect in &mut view.mastery_effects {
            effect.unsupported_lines = bundle.unsupported_stat_lines(&effect.stats);
        }
    }
}

/// Adds the tooltip data of the nodes of `tree` to its `graph`.
pub(super) fn add_node_tooltips(
    graph: &mut TreeGraphView,
    tree: &PassiveTreeData,
    bundle: &GameBundle,
) {
    add_text_tooltips(&mut graph.nodes, bundle);
    let mut thresholds = bundle.threshold_attributes(tree);
    for view in &mut graph.nodes {
        view.threshold_attributes = thresholds.remove(&view.id).unwrap_or_default();
    }
}
