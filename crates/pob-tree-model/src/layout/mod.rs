//! The passive tree as a positioned graph: nodes, edges, orbit arcs, and the art placed on it.

mod ascendancies;
mod atlas;
mod backgrounds;
mod build;
mod choices;
mod cluster;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use pob_core::Game;
use pob_data_gen::tree::{NodeOverlay, VariantRequirement};
use rustc_hash::FxHashMap;

pub use self::ascendancies::{Ascendancy, AscendancyOwner};
pub use self::atlas::{AtlasLayout, AtlasSubtreeLayout};
pub use self::backgrounds::{ClassBackground, GroupBackground, ImageNode};
pub use self::choices::NodeTextOverride;
pub use self::cluster::ClusterGraph;
use crate::geometry::Point;
use crate::hit_test::NodeGrid;
use crate::radii::NodeRadii;

/// The class of a node, which picks its shape and art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeStyle {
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

impl From<pob_data_gen::tree::NodeKind> for NodeStyle {
    fn from(kind: pob_data_gen::tree::NodeKind) -> Self {
        use pob_data_gen::tree::NodeKind as Data;
        match kind {
            Data::Normal => Self::Normal,
            Data::Notable => Self::Notable,
            Data::Keystone => Self::Keystone,
            Data::Mastery => Self::Mastery,
            Data::JewelSocket => Self::Socket,
            Data::ClassStart | Data::AscendancyStart => Self::Start,
        }
    }
}

/// An effect that a mastery offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasteryEffect {
    /// Mastery effect id.
    pub id: u32,
    /// Stat lines.
    pub stats: Vec<String>,
}

/// A choice of a `PoE` 2 multiple-choice variant node that the build has not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphVariant {
    /// Effect ID of the choice (`VariantOverride effectId`).
    pub effect_id: u32,
    /// Display name of the node with the variant.
    pub name: String,
    /// Stat lines of the node with the variant.
    pub stats: Vec<String>,
}

/// A positioned node.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "graph node flags mirror upstream passive tree node properties"
)]
pub struct GraphNode {
    /// Node id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Position in tree units.
    pub position: Point,
    /// Node class.
    pub kind: NodeStyle,
    /// The ascendancy that the node belongs to.
    pub ascendancy_name: Option<String>,
    /// Stat lines.
    pub stats: Vec<String>,
    /// The effects of a `PoE` 1 mastery.
    pub mastery_effects: Vec<MasteryEffect>,
    /// The variants of a `PoE` 2 multiple-choice variant node. Empty once the build chose one.
    pub variants: Vec<GraphVariant>,
    /// Blight oil or Distilled Emotion recipe names that anoint or instill the node.
    pub recipe: Vec<String>,
    /// Icon path from upstream `tree.lua`.
    pub icon: Option<String>,
    /// Icon of an inactive `PoE` 1 mastery.
    pub inactive_icon: Option<String>,
    /// Icon of an active `PoE` 1 mastery.
    pub active_icon: Option<String>,
    /// Art behind an allocated mastery or notable.
    pub active_effect_image: Option<String>,
    /// Frame art of a `PoE` 2 node whose frame differs from the frame of its kind.
    pub node_overlay: Option<NodeOverlay>,
    /// Frame art of a `PoE` 2 jewel socket for each ascendancy that replaces its ascendancy.
    pub replacement_overlays: BTreeMap<String, NodeOverlay>,
    /// Connector art of a `PoE` 2 node (upstream `connectionArt`).
    pub connection_art: Option<String>,
    /// Nodes that must be allocated before the node shows (upstream `unlockConstraint.nodes`).
    pub unlock_nodes: Vec<u32>,
    /// Whether the node is an outer cluster (expansion) jewel socket (`PoE` 1).
    pub is_expansion_socket: bool,
    /// Whether a `PoE` 2 notable holds a jewel. It draws as a socket.
    pub contain_jewel_socket: bool,
    /// The variant of a multiple-choice node that the node needs to show (`PoE` 2).
    pub variant_requirement: Option<VariantRequirement>,
    /// `PoE` 2 node that costs no point (`isFreeAllocate`).
    pub free_allocate: bool,
    /// `PoE` 2 detached quest reward node (`isQuestReward`).
    pub quest_reward: bool,
    /// `PoE` 2 node that can only be allocated to a weapon set (`isOnlyWeaponSet`).
    pub only_weapon_set: bool,
    /// `PoE` 2 node whose connector edges are hidden (`isHideConnection`).
    pub hide_connection: bool,
    /// 1-based index of the chosen variant when a variant choice is applied (upstream
    /// `variantIndex` from `PassiveSpec:SwitchVariantNode`).
    pub variant_index: Option<usize>,
}

impl GraphNode {
    /// A node of `kind` at `position` with no text or art.
    #[must_use]
    pub fn new(id: u32, kind: NodeStyle, position: Point) -> Self {
        Self {
            id,
            name: String::new(),
            position,
            kind,
            ascendancy_name: None,
            stats: Vec::new(),
            mastery_effects: Vec::new(),
            variants: Vec::new(),
            recipe: Vec::new(),
            icon: None,
            inactive_icon: None,
            active_icon: None,
            active_effect_image: None,
            node_overlay: None,
            replacement_overlays: BTreeMap::new(),
            connection_art: None,
            unlock_nodes: Vec::new(),
            is_expansion_socket: false,
            contain_jewel_socket: false,
            variant_requirement: None,
            free_allocate: false,
            quest_reward: false,
            only_weapon_set: false,
            hide_connection: false,
            variant_index: None,
        }
    }

    /// Whether the node is a base class start. `PoE` 2 hides them behind the class wheel art.
    #[must_use]
    pub fn is_class_start(&self) -> bool {
        self.kind == NodeStyle::Start && self.ascendancy_name.is_none()
    }

    /// Whether the node is a variant preview, which shows but which a build cannot allocate.
    #[must_use]
    pub fn is_variant_preview(&self) -> bool {
        self.variant_requirement
            .as_ref()
            .is_some_and(|requirement| requirement.effect_id.is_none())
    }
}

/// A circular arc that draws an edge along the orbit of its two nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitArc {
    /// The group center in tree units.
    pub center: Point,
    /// The orbit radius in tree units.
    pub radius: f64,
}

/// An edge between two nodes. Each pair appears once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// One end, the lower id for the edges of the tree data.
    pub from: u32,
    /// The other end.
    pub to: u32,
    /// The orbit arc that the edge follows. Straight when absent.
    pub arc: Option<OrbitArc>,
}

/// The kind of a passive tree, which picks its art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeKind {
    /// The passive tree of a character.
    Character,
    /// An Atlas passive tree.
    Atlas,
}

/// The art of a tree version that does not change with the build.
#[derive(Debug, Default, PartialEq)]
struct TreeArtLayout {
    version: String,
    group_backgrounds: Vec<GroupBackground>,
    class_backgrounds: Vec<ClassBackground>,
    image_nodes: Vec<ImageNode>,
    ascendancies: Vec<Ascendancy>,
    /// The parts of an Atlas tree. `None` for a character tree.
    atlas: Option<AtlasLayout>,
}

/// The positioned graph of a passive tree, with indexes for lookups by node id.
#[derive(Debug)]
pub struct TreeGraph {
    game: Game,
    nodes: Vec<GraphNode>,
    edges: Vec<Edge>,
    art: Arc<TreeArtLayout>,
    by_id: FxHashMap<u32, usize>,
    /// The positions in `edges` of the edges of each node, by node index.
    edges_of: Vec<Vec<usize>>,
    grid: OnceLock<NodeGrid>,
}

impl TreeGraph {
    fn with_parts(
        game: Game,
        nodes: Vec<GraphNode>,
        edges: Vec<Edge>,
        art: Arc<TreeArtLayout>,
    ) -> Self {
        let by_id: FxHashMap<u32, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id, index))
            .collect();
        let mut edges_of = vec![Vec::new(); nodes.len()];
        for (position, edge) in edges.iter().enumerate() {
            for end in [edge.from, edge.to] {
                if let Some(list) = by_id.get(&end).and_then(|&index| edges_of.get_mut(index)) {
                    list.push(position);
                }
            }
        }
        Self {
            game,
            nodes,
            edges,
            art,
            by_id,
            edges_of,
            grid: OnceLock::new(),
        }
    }

    /// A graph of `nodes` and `edges` without background art, as tests and previews build.
    #[must_use]
    pub fn from_parts(game: Game, nodes: Vec<GraphNode>, edges: Vec<Edge>) -> Self {
        Self::with_parts(game, nodes, edges, Arc::default())
    }

    /// The game of the tree.
    #[must_use]
    pub fn game(&self) -> Game {
        self.game
    }

    /// The tree version, for example `3_30`.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.art.version
    }

    /// The kind of the tree.
    #[must_use]
    pub fn kind(&self) -> TreeKind {
        if self.art.atlas.is_some() {
            TreeKind::Atlas
        } else {
            TreeKind::Character
        }
    }

    /// The parts of an Atlas tree. `None` for a character tree.
    #[must_use]
    pub fn atlas(&self) -> Option<&AtlasLayout> {
        self.art.atlas.as_ref()
    }

    /// The radius of `node` in tree units of `radii`. An Atlas gateway is as large as a
    /// keystone, and a `PoE` 2 quest reward node uses the notable overlay radius.
    #[must_use]
    pub fn node_radius(&self, radii: &NodeRadii, node: &GraphNode) -> f64 {
        if self.atlas().is_some_and(|atlas| atlas.is_gateway(node.id)) {
            radii.keystone
        } else if node.quest_reward {
            radii.notable
        } else {
            radii.of(node.kind)
        }
    }

    /// The nodes, in tree order.
    #[must_use]
    pub fn nodes(&self) -> &[GraphNode] {
        &self.nodes
    }

    /// The node with `id`.
    #[must_use]
    pub fn node(&self, id: u32) -> Option<&GraphNode> {
        self.by_id.get(&id).and_then(|&index| self.nodes.get(index))
    }

    /// Whether the graph has a node with `id`.
    #[must_use]
    pub fn contains(&self, id: u32) -> bool {
        self.by_id.contains_key(&id)
    }

    /// The edges, in graph order.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The positions in [`Self::edges`] of the edges of node `id`, in ascending order.
    #[must_use]
    pub fn edges_of(&self, id: u32) -> &[usize] {
        self.by_id
            .get(&id)
            .and_then(|&index| self.edges_of.get(index))
            .map_or(&[], Vec::as_slice)
    }

    /// The nodes next to node `id`.
    pub fn neighbors(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        self.edges_of(id).iter().filter_map(move |&position| {
            let edge = self.edges.get(position)?;
            Some(if edge.from == id { edge.to } else { edge.from })
        })
    }

    /// The group background art (`PoE` 1).
    #[must_use]
    pub fn group_backgrounds(&self) -> &[GroupBackground] {
        &self.art.group_backgrounds
    }

    /// The class and ascendancy background art (`PoE` 2).
    #[must_use]
    pub fn class_backgrounds(&self) -> &[ClassBackground] {
        &self.art.class_backgrounds
    }

    /// The art of the image-only nodes (`PoE` 2).
    #[must_use]
    pub fn image_nodes(&self) -> &[ImageNode] {
        &self.art.image_nodes
    }

    /// The ascendancies of the classes, then the bloodlines by name.
    #[must_use]
    pub fn ascendancies(&self) -> &[Ascendancy] {
        &self.art.ascendancies
    }

    /// The grid of the node positions, built on first use.
    pub(crate) fn grid(&self) -> &NodeGrid {
        self.grid.get_or_init(|| NodeGrid::new(&self.nodes))
    }
}
