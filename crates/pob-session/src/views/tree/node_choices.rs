//! The choices that passive nodes offer besides a mastery effect or a jewel.

use pob_build::{GameData, PassiveAttribute, is_attribute_node, node_tattoos};
use pob_core::Game;
use pob_data_gen::game_data::TattooDef;
use pob_data_gen::tree::{PassiveTreeData, TreeClass, TreeNode};

use super::TreeNodeViews;
use super::nodes::{AttributeOptionView, NodeChoice, NodeVariantView};

/// The options of the attribute nodes of `tree` that the app knows.
fn attribute_options(tree: &PassiveTreeData) -> Vec<AttributeOptionView> {
    tree.attribute_options
        .iter()
        .filter_map(|option| {
            Some(AttributeOptionView {
                attribute: PassiveAttribute::from_name(&option.name)?,
                stats: option.stats.clone(),
                unlocked_by: option.unlocked_by.clone(),
            })
        })
        .collect()
}

/// A tattoo or runegraft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TattooView {
    /// Display name, which is unique.
    pub name: String,
    /// Key of the tree sprite that a node with the tattoo shows.
    pub icon: String,
    /// Stat lines.
    pub stats: Vec<String>,
    /// Whether players cannot get it any more.
    pub legacy: bool,
}

impl From<&TattooDef> for TattooView {
    fn from(tattoo: &TattooDef) -> Self {
        Self {
            name: tattoo.name.clone(),
            icon: tattoo.icon.clone(),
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

/// The variants of `node`. `None` for a node without variants.
pub(crate) fn variant_choice(node: &TreeNode, game_data: &GameData) -> Option<NodeChoice> {
    let variants = node.variants.iter().map(|variant| NodeVariantView {
        effect_id: variant.effect_id,
        name: variant.name.clone(),
        stats: variant.stats.clone(),
        reminder_text: variant.reminder_text.clone(),
        unsupported_lines: game_data.unsupported_stat_lines(&variant.stats),
    });
    (!node.variants.is_empty()).then(|| NodeChoice::Variant {
        variants: variants.collect(),
    })
}

/// Adds the choices of the nodes of `tree` to `views`.
pub(super) fn add_node_choices(
    views: &mut TreeNodeViews,
    tree: &PassiveTreeData,
    game_data: &GameData,
) {
    views.attribute_options = attribute_options(tree);
    for view in &mut views.nodes {
        let Some(node) = tree.node(view.id) else {
            continue;
        };
        if is_attribute_node(node) {
            view.choice = Some(NodeChoice::Attribute);
            continue;
        }
        if let Some(choice) = variant_choice(node, game_data) {
            view.choice = Some(choice);
            continue;
        }
        if let Some(class) = starting_class(tree, node.id) {
            view.choice = Some(NodeChoice::Class {
                class_id: class.id,
                class_name: class.name.clone(),
            });
            continue;
        }
        let tattoos: Vec<TattooView> = node_tattoos(&game_data.data.tattoos, tree, node)
            .into_iter()
            .map(TattooView::from)
            .collect();
        if tattoos.is_empty() {
            continue;
        }
        let groups = &mut views.tattoo_groups;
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
