//! Passive node views and orbit positions.

use std::f64::consts::TAU;

use pob_app::{GameBundle, PassiveAttribute};
use pob_core::Game;
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_data_gen::tree::{NodeKind, NodeOverlay, TreeGroup, TreeNode, VariantRequirement};
use serde::Serialize;

/// Orbit radii in tree units, by orbit number. Upstream `constants.orbitRadii`.
const POE1_ORBIT_RADII: [f64; 7] = [0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0];
/// Node slots per orbit. Upstream `constants.skillsPerOrbit`.
const POE1_SKILLS_PER_ORBIT: [u32; 7] = [1, 6, 16, 16, 40, 72, 72];
const POE2_ORBIT_RADII: [f64; 10] = [
    0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0, 251.0, 1080.0, 1322.0,
];
const POE2_SKILLS_PER_ORBIT: [u32; 10] = [1, 12, 24, 24, 72, 72, 72, 24, 72, 144];

/// Upstream `orbitAnglesByOrbit` for 16 slots, in degrees. Nodes bunch toward the cardinals.
const ANGLES_16: [f64; 16] = [
    0.0, 30.0, 45.0, 60.0, 90.0, 120.0, 135.0, 150.0, 180.0, 210.0, 225.0, 240.0, 270.0, 300.0,
    315.0, 330.0,
];
/// Upstream `orbitAnglesByOrbit` for 40 slots, in degrees.
const ANGLES_40: [f64; 40] = [
    0.0, 10.0, 20.0, 30.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0,
    135.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0, 200.0, 210.0, 220.0, 225.0, 230.0, 240.0,
    250.0, 260.0, 270.0, 280.0, 290.0, 300.0, 310.0, 315.0, 320.0, 330.0, 340.0, 350.0,
];

/// Node class for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MasteryEffectView {
    /// Mastery effect id.
    pub id: u32,
    /// Stat lines granted when this effect is active.
    pub stats: Vec<String>,
    /// Indexes of the lines of `stats` that the parser does not support.
    pub unsupported_lines: Vec<usize>,
}

/// A positioned passive node.
#[derive(Debug, Clone, PartialEq, Serialize)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe: Vec<String>,
    /// Node icon path from upstream `tree.lua`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Inactive mastery icon path when present (`PoE` 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inactive_icon: Option<String>,
    /// Active mastery icon path when present (`PoE` 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_icon: Option<String>,
    /// Background effect art drawn behind an allocated mastery or cluster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_effect_image: Option<String>,
    /// Frame art of a `PoE` 2 node whose frame differs from the frame of its node type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_overlay: Option<NodeOverlay>,
    /// Connector art of a `PoE` 2 node (upstream `connectionArt`). Its connectors use it before
    /// the default art.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_art: Option<String>,
    /// Reminder lines shown under the stats in the node tooltip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminder_text: Vec<String>,
    /// Flavour lines shown at the end of the node tooltip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flavour_text: Vec<String>,
    /// Ascendancy of a `PoE` 2 Oracle unlock constraint (upstream `unlockConstraint.ascendancy`).
    /// It selects the Oracle tooltip art (`PassiveTreeView:AddNodeName`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock_ascendancy: Option<String>,
    /// Nodes that a path to this `PoE` 2 node needs allocated first (upstream
    /// `unlockConstraint.nodes`). The tooltip names the ones that the spec lacks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlock_nodes: Vec<u32>,
    /// Whether the node is an outer cluster (expansion) jewel socket (`PoE` 1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_expansion_socket: bool,
    /// Whether a `PoE` 2 notable holds a jewel (upstream `containJewelSocket`). It draws as a
    /// socket.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contain_jewel_socket: bool,
    /// The variant of a multiple-choice node that the node needs to show (`PoE` 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_requirement: Option<VariantRequirement>,
    /// What the user can choose on the node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<NodeChoice>,
}

/// A choice that a passive node offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NodeVariantView {
    /// Effect ID that the build saves.
    pub effect_id: u32,
    /// Display name of the node with the variant.
    pub name: String,
    /// Stat lines of the node with the variant.
    pub stats: Vec<String>,
}

/// An option of the attribute nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttributeOptionView {
    /// The option.
    pub attribute: PassiveAttribute,
    /// Nodes of which one must be allocated to choose the option. Empty when every build can.
    pub unlocked_by: Vec<u32>,
}

fn orbit_angle(slots: u32, index: u32) -> f64 {
    let degrees = match slots {
        16 => ANGLES_16.get(index as usize).copied(),
        40 => ANGLES_40.get(index as usize).copied(),
        _ => None,
    };
    degrees.map_or_else(
        || TAU * f64::from(index) / f64::from(slots.max(1)),
        f64::to_radians,
    )
}

fn orbit_tables(game: Game) -> (&'static [f64], &'static [u32]) {
    match game {
        Game::Poe1 => (&POE1_ORBIT_RADII, &POE1_SKILLS_PER_ORBIT),
        Game::Poe2 => (&POE2_ORBIT_RADII, &POE2_SKILLS_PER_ORBIT),
    }
}

/// The radius of an orbit in tree units.
#[must_use]
pub fn orbit_radius(game: Game, orbit: u32) -> f64 {
    orbit_tables(game)
        .0
        .get(orbit as usize)
        .copied()
        .unwrap_or(0.0)
}

/// The position of a passive node within its group.
#[must_use]
pub fn node_position(game: Game, group: &TreeGroup, node: &TreeNode) -> (f64, f64) {
    orbit_position(
        game,
        group,
        node.orbit.unwrap_or(0),
        node.orbit_index.unwrap_or(0),
    )
}

/// The position of slot `index` of `orbit` around the center of `group`.
#[must_use]
pub fn orbit_position(game: Game, group: &TreeGroup, orbit: u32, index: u32) -> (f64, f64) {
    let (radii, slots) = orbit_tables(game);
    let radius = radii.get(orbit as usize).copied().unwrap_or(0.0);
    let slot_count = slots.get(orbit as usize).copied().unwrap_or(1);
    let angle = orbit_angle(slot_count, index);
    (
        radius.mul_add(angle.sin(), group.x),
        radius.mul_add(-angle.cos(), group.y),
    )
}

/// Adds the unsupported lines and the granted skills of `nodes` and of their mastery effects.
pub fn add_text_tooltips(nodes: &mut [TreeNodeView], bundle: &GameBundle) {
    for view in nodes {
        view.unsupported_lines = bundle.unsupported_stat_lines(&view.stats);
        view.granted_skills = bundle.node_granted_skills(&view.stats);
        for effect in &mut view.mastery_effects {
            effect.unsupported_lines = bundle.unsupported_stat_lines(&effect.stats);
        }
    }
}
