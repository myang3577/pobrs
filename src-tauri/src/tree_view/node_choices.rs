//! The choices that passive nodes offer besides a mastery effect or a jewel.

use pob_app::{GameBundle, is_attribute_node, node_tattoos};
use pob_core::Game;
use pob_data_gen::game_data::TattooDef;
use pob_data_gen::tree::{PassiveTreeData, TreeClass};
use serde::Serialize;

use super::TreeGraphView;

/// A choice that a passive node offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeChoice {
    /// The attribute that the node gives (`PoE` 2).
    Attribute,
    /// The class that starts at the node (`PoE` 1).
    Class {
        /// Display name.
        class_name: String,
    },
    /// A tattoo or a runegraft (`PoE` 1).
    Tattoo {
        /// Position of the tattoos that the node accepts in [`TreeGraphView::tattoo_groups`].
        group: usize,
    },
}

/// A tattoo or runegraft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TattooView {
    /// Display name, which is unique.
    pub name: String,
    /// Stat lines.
    pub stats: Vec<String>,
    /// Whether players cannot get it any more.
    pub legacy: bool,
}

impl From<&TattooDef> for TattooView {
    fn from(tattoo: &TattooDef) -> Self {
        Self {
            name: tattoo.name.clone(),
            stats: tattoo.stats.clone(),
            legacy: tattoo.legacy,
        }
    }
}

/// The `PoE` 1 class that starts at `node_id`. `PoE` 2 classes share start nodes.
fn starting_class(tree: &PassiveTreeData, node_id: u32) -> Option<&TreeClass> {
    if tree.game != Game::Poe1 {
        return None;
    }
    tree.classes
        .iter()
        .find(|class| class.start_node == Some(node_id))
}

/// Adds the choices of the nodes of `tree` to its `graph`.
pub(super) fn add_node_choices(
    graph: &mut TreeGraphView,
    tree: &PassiveTreeData,
    bundle: &GameBundle,
) {
    for view in &mut graph.nodes {
        let Some(node) = tree.node(view.id) else {
            continue;
        };
        if is_attribute_node(node) {
            view.choice = Some(NodeChoice::Attribute);
            continue;
        }
        if let Some(class) = starting_class(tree, node.id) {
            view.choice = Some(NodeChoice::Class {
                class_name: class.name.clone(),
            });
            continue;
        }
        let tattoos: Vec<TattooView> = node_tattoos(&bundle.data.tattoos, tree, node)
            .into_iter()
            .map(TattooView::from)
            .collect();
        if tattoos.is_empty() {
            continue;
        }
        let groups = &mut graph.tattoo_groups;
        let group = groups
            .iter()
            .position(|known| *known == tattoos)
            .unwrap_or_else(|| {
                groups.push(tattoos);
                groups.len() - 1
            });
        view.choice = Some(NodeChoice::Tattoo { group });
    }
}
