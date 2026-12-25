//! Passive node views.

use pob_build::{GameData, PassiveAttribute};
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_data_gen::tree::{NodeKind, NodeOverlay, PassiveTreeData, TreeNode, VariantRequirement};

/// Node class for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeNodeKind {
    /// Ordinary small passive.
    Normal,
    /// Notable passive.
    Notable,
    /// Keystone passive.
    Keystone,
    /// Mastery passive.
    Mastery,
    /// Jewel socket.
    Socket,
    /// Class or ascendancy start.
    Start,
}

impl From<NodeKind> for TreeNodeKind {
    fn from(kind: NodeKind) -> Self {
        match kind {
            NodeKind::Normal => Self::Normal,
            NodeKind::Notable => Self::Notable,
            NodeKind::Keystone => Self::Keystone,
            NodeKind::Mastery => Self::Mastery,
            NodeKind::JewelSocket => Self::Socket,
            NodeKind::ClassStart | NodeKind::AscendancyStart => Self::Start,
        }
    }
}

/// An effect offered by a mastery passive node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasteryEffectView {
    /// Mastery effect id.
    pub id: u32,
    /// Stat lines granted when this effect is active.
    pub stats: Vec<String>,
    /// Indexes of the lines of `stats` that the parser does not support.
    pub unsupported_lines: Vec<usize>,
}

/// A positioned passive node.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeNodeView {
    /// Node id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// X coordinate in tree units.
    pub x: f64,
    /// Y coordinate in tree units. It grows downward.
    pub y: f64,
    /// Node class.
    pub kind: TreeNodeKind,
    /// Whether the node belongs to an ascendancy.
    pub ascendancy: bool,
    /// Name of the ascendancy that the node belongs to.
    pub ascendancy_name: Option<String>,
    /// Stat lines.
    pub stats: Vec<String>,
    /// Indexes of the lines of `stats` that the parser does not support. Upstream shows them in
    /// red.
    pub unsupported_lines: Vec<usize>,
    /// Skills that the node grants, for the skill tooltip next to the node tooltip.
    pub granted_skills: Vec<NodeGrantedSkill>,
    /// Mastery effects offered by this node. Empty for non-mastery nodes and `PoE` 2.
    pub mastery_effects: Vec<MasteryEffectView>,
    /// Blight oil (`PoE` 1) or Distilled Emotion (`PoE` 2) recipe names for anointing or
    /// instilling this node. Empty when the node has no recipe.
    pub recipe: Vec<String>,
    /// Node icon path from upstream `tree.lua`.
    pub icon: Option<String>,
    /// Inactive mastery icon path when present (`PoE` 1).
    pub inactive_icon: Option<String>,
    /// Active mastery icon path when present (`PoE` 1).
    pub active_icon: Option<String>,
    /// Background effect art drawn behind an allocated mastery or cluster.
    pub active_effect_image: Option<String>,
    /// Frame art of a `PoE` 2 node whose frame differs from the frame of its node type.
    pub node_overlay: Option<NodeOverlay>,
    /// Connector art of a `PoE` 2 node (upstream `connectionArt`). Its connectors use it before
    /// the default art.
    pub connection_art: Option<String>,
    /// Reminder lines shown under the stats in the node tooltip.
    pub reminder_text: Vec<String>,
    /// Flavor lines shown at the end of the node tooltip.
    pub flavor_text: Vec<String>,
    /// Ascendancy of a `PoE` 2 Oracle unlock constraint (upstream `unlockConstraint.ascendancy`).
    /// It selects the Oracle tooltip art (`PassiveTreeView:AddNodeName`).
    pub unlock_ascendancy: Option<String>,
    /// The variant of a multiple-choice node that the node needs to show (`PoE` 2).
    pub variant_requirement: Option<VariantRequirement>,
    /// `PoE` 2 node that can only be allocated to a weapon set (`isOnlyWeaponSet`).
    pub only_weapon_set: bool,
    /// `PoE` 2 node that a quest flag controls (`isQuestFlagNode`).
    pub quest_flag: bool,
    /// What the user can choose on the node.
    pub choice: Option<NodeChoice>,
}

/// A choice that a passive node offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeChoice {
    /// The attribute that the node gives (`PoE` 2).
    Attribute,
    /// The variant of a multiple-choice variant node (`PoE` 2).
    Variant {
        /// The variants, in upstream order.
        variants: Vec<NodeVariantView>,
    },
    /// The class that starts at the node (`PoE` 1).
    Class {
        /// Class ID of the tree.
        class_id: u32,
        /// Display name.
        class_name: String,
    },
    /// A tattoo or a runegraft (`PoE` 1).
    Tattoo {
        /// Position of the tattoos that the node accepts in the tree view.
        group: usize,
    },
}

/// A variant of a multiple-choice variant node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeVariantView {
    /// Effect ID that the build saves.
    pub effect_id: u32,
    /// Display name of the node with the variant.
    pub name: String,
    /// Stat lines of the node with the variant.
    pub stats: Vec<String>,
    /// Reminder lines of the node with the variant. They replace those of the node.
    pub reminder_text: Vec<String>,
    /// Indexes of the lines of `stats` that the parser does not support.
    pub unsupported_lines: Vec<usize>,
}

impl NodeVariantView {
    /// The lines of `stats` with their indexes that the node tooltip lists for this variant:
    /// those that `node_stats`, the stats of the node without a choice, do not already show
    /// (`PassiveTree:ProcessNode`).
    pub fn extra_stats<'a>(
        &'a self,
        node_stats: &'a [String],
    ) -> impl Iterator<Item = (usize, &'a String)> {
        self.stats
            .iter()
            .enumerate()
            .filter(|(_, line)| !node_stats.contains(line))
    }
}

/// An option of the attribute nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeOptionView {
    /// The option.
    pub attribute: PassiveAttribute,
    /// Stat lines of a node with the option.
    pub stats: Vec<String>,
    /// Nodes of which one must be allocated to choose the option. Empty when every build can.
    pub unlocked_by: Vec<u32>,
}

/// The view of `node` of `tree` at the tree position `x`, `y`, without the text checks of
/// [`add_text_tooltips`] and without a choice.
#[must_use]
pub fn tree_node_view(tree: &PassiveTreeData, node: &TreeNode, (x, y): (f64, f64)) -> TreeNodeView {
    let mastery_effects = node
        .mastery_effect_ids
        .iter()
        .filter_map(|&effect_id| {
            tree.mastery_effect_stats(effect_id)
                .map(|stats| MasteryEffectView {
                    id: effect_id,
                    stats: stats.to_vec(),
                    unsupported_lines: Vec::new(),
                })
        })
        .collect();
    TreeNodeView {
        id: node.id,
        name: node.name.clone(),
        x,
        y,
        kind: node.kind.into(),
        ascendancy: node.ascendancy_name.is_some(),
        ascendancy_name: node.ascendancy_name.clone(),
        stats: node.stats.clone(),
        unsupported_lines: Vec::new(),
        granted_skills: Vec::new(),
        mastery_effects,
        recipe: node.recipe.clone(),
        icon: node.icon.clone(),
        inactive_icon: node.inactive_icon.clone(),
        active_icon: node.active_icon.clone(),
        active_effect_image: node.active_effect_image.clone(),
        node_overlay: node.node_overlay.clone(),
        connection_art: node.connection_art.clone(),
        reminder_text: node.reminder_text.clone(),
        flavor_text: node.flavor_text.clone(),
        unlock_ascendancy: node
            .unlock_ascendancy
            .clone()
            .filter(|_| !node.unlock_nodes.is_empty()),
        variant_requirement: node.variant_requirement,
        only_weapon_set: node.only_weapon_set,
        quest_flag: node.quest_flag,
        choice: None,
    }
}

/// Adds the unsupported lines and the granted skills of `nodes` and of their mastery effects.
pub fn add_text_tooltips(nodes: &mut [TreeNodeView], game_data: &GameData) {
    for view in nodes {
        view.unsupported_lines = game_data.unsupported_stat_lines(&view.stats);
        view.granted_skills = game_data.node_granted_skills(&view.stats);
        for effect in &mut view.mastery_effects {
            effect.unsupported_lines = game_data.unsupported_stat_lines(&effect.stats);
        }
    }
}
