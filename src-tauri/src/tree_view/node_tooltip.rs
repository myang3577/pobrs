//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua`): the lines
//! that the parser does not support and the skills that a node grants. The threshold jewels that
//! a socket supports depend on the build, so they come with its tree annotations.

use pob_app::GameBundle;

use super::TreeNodeView;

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
