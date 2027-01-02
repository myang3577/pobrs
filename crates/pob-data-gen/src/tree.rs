//! Internal versioned passive skill tree schema, loader, and graph query helpers.
//!
//! The JSON bundle is produced by `tools/data-gen/export_tree.sh` from pinned GGG tree exports.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};

mod art;
pub mod atlas;
mod choices;
#[cfg(feature = "game-files")]
pub mod export;
mod layout;
mod names;

pub use art::{NodeOverlay, TreeImageNode};
pub use atlas::{
    AtlasConnection, AtlasGatewayPair, AtlasTreeData, AtlasVariant, GroupBackgroundOffset,
};
pub use choices::{AttributeOption, NodeVariant, VariantRequirement};
pub use layout::Orbits;
pub use names::TreeNames;

/// Classification of a passive tree node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    /// Ordinary small passive.
    Normal,
    /// Notable passive.
    Notable,
    /// Keystone passive.
    Keystone,
    /// Mastery passive.
    Mastery,
    /// Jewel socket.
    JewelSocket,
    /// Starting node of a base class.
    ClassStart,
    /// Starting node of an ascendancy.
    AscendancyStart,
}

/// Decorative background art drawn behind a passive tree group (`PoE 1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupBackground {
    /// Upstream background image key (for example `PSGroupBackground3`).
    pub image: String,
    /// True when the sprite represents half of a symmetric background that is mirrored.
    pub is_half_image: bool,
}

/// Positioned background art for a base class or ascendancy (`PoE 2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AscendancyBackground {
    /// World-space X coordinate on the passive tree canvas.
    pub x: f64,
    /// World-space Y coordinate on the passive tree canvas.
    pub y: f64,
    /// World-space width on the passive tree canvas.
    pub width: f64,
    /// World-space height on the passive tree canvas.
    pub height: f64,
    /// Upstream sprite identifier (for example `ClassesStormweaver`).
    pub image: String,
}

/// The flavour text on the art of an ascendancy (`PoE 2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AscendancyFlavour {
    /// The text, with `\n` between its paragraphs.
    pub text: String,
    /// Red, green, and blue.
    pub color: [u8; 3],
    /// The center of the text from the center of the art, in units of the art size.
    pub x: i32,
    /// The center of the text from the center of the art, in units of the art size.
    pub y: i32,
    /// The width of the text in units of the art size.
    pub width: u32,
}

/// An ascendancy that belongs to a [`TreeClass`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeAscendancy {
    /// Upstream ascendancy identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Stable upstream id (`internalId`), for example `Ranger1`. `PoE` 2 only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_id: Option<String>,
    /// The ascendancy whose nodes this one uses, for a `PoE` 2 ascendancy without nodes of its
    /// own: `Lich` for `Abyssal Lich`. Upstream switches those nodes to this ascendancy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_ascendancy: Option<String>,
    /// Optional ascendancy background placement on the tree canvas (`PoE 2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<AscendancyBackground>,
    /// The text on the ascendancy art (`PoE` 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flavour: Option<AscendancyFlavour>,
}

/// A base character class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeClass {
    /// Class id. `PoE 1`: 0-based `classStartIndex`. `PoE 2`: upstream `class.integerId`.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Base strength.
    pub base_str: u32,
    /// Base dexterity.
    pub base_dex: u32,
    /// Base intelligence.
    pub base_int: u32,
    /// Class start node id. `PoE 2` classes can share one start node.
    pub start_node: Option<u32>,
    /// Ascendancies of this class.
    pub ascendancies: Vec<TreeAscendancy>,
    /// Optional class background placement on the tree canvas (`PoE 2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<AscendancyBackground>,
}

/// A secondary ascendancy (`PoE 1` bloodline) that any class can select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeAlternateAscendancy {
    /// Secondary ascendancy ID used by `secondaryAscendClassId` and tree URLs.
    pub id: u32,
    /// Upstream identifier. Nodes of the ascendancy use it as [`TreeNode::ascendancy_name`].
    pub upstream_id: String,
    /// Display name.
    pub name: String,
    /// Start node id.
    pub start_node: Option<u32>,
}

/// The [`TreeAlternateAscendancy::upstream_id`] of each bloodline that players cannot get any
/// more. GGG's tree export has no flag for it; upstream lists the same ids
/// (`legacyAlternateAscendancyIds` of `Build.lua`).
const LEGACY_BLOODLINES: [&str; 3] = ["Warden", "Warlock", "Primalist"];

impl TreeAlternateAscendancy {
    /// Whether players cannot get the bloodline any more. Upstream lists such a bloodline only
    /// while a build selects it.
    #[must_use]
    pub fn is_legacy(&self) -> bool {
        LEGACY_BLOODLINES.contains(&self.upstream_id.as_str())
    }
}

/// A positioned group of nodes that share orbits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeGroup {
    /// Group id.
    pub id: u32,
    /// X coordinate on the tree canvas.
    pub x: f64,
    /// Y coordinate on the tree canvas.
    pub y: f64,
    /// Orbit indexes used by the group.
    pub orbits: Vec<u32>,
    /// Ids of the nodes in the group.
    pub nodes: Vec<u32>,
    /// Optional decorative background art drawn behind the group (`PoE 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<GroupBackground>,
}

/// A passive tree node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "node flags mirror upstream passive tree node properties"
)]
pub struct TreeNode {
    /// Node id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Node classification.
    pub kind: NodeKind,
    /// Ascendancy that owns the node, if any.
    pub ascendancy_name: Option<String>,
    /// `PoE 1` class start index. Always `None` for `PoE 2`; use [`TreeClass::start_node`].
    pub class_start_index: Option<u32>,
    /// Group that contains the node. Absent for proxy nodes.
    pub group_id: Option<u32>,
    /// Orbit number inside the group.
    pub orbit: Option<u32>,
    /// Position on the orbit.
    pub orbit_index: Option<u32>,
    /// Ids of nodes this node connects to.
    pub out_edges: Vec<u32>,
    /// Ids of nodes that connect to this node.
    pub in_edges: Vec<u32>,
    /// The signed orbit of each `PoE` 2 connection from this node that is not 0, keyed by the id
    /// of the other node. Upstream draws such a connection as an arc of that orbit's radius, with
    /// its center on the side the sign gives (`PassiveTree:BuildConnector`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub connection_orbits: BTreeMap<u32, i32>,
    /// Stat lines granted by the node.
    pub stats: Vec<String>,
    /// Passive points granted by allocating the node.
    pub grant_passive_points: u32,
    /// Ids of the effects a mastery node offers, in upstream order. Look the stats up with
    /// [`PassiveTreeData::mastery_effect_stats`]. Empty for other nodes and for `PoE 2`.
    pub mastery_effect_ids: Vec<u32>,
    /// Multiple-choice parent node (`isMultipleChoice`), such as `PoE` 2 `Path Seeker` or
    /// `Traditions of Combat`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple_choice: bool,
    /// `PoE 1` Ascendant or `PoE 2` multiple-choice option node (`isMultipleChoiceOption`).
    /// Items can grant it by name in `PoE 1` (`PassiveTree.lua:624-626`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple_choice_option: bool,
    /// `PoE 2` notable that holds a jewel, such as the Lich Crystalline Phylactery (upstream
    /// `containJewelSocket`). Upstream draws it as a socket.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contain_jewel_socket: bool,
    /// Replacements for a switchable `PoE 2` node, keyed by class or ascendancy name
    /// (`PassiveSpec.lua:1518`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, SwitchOption>,
    /// Choices of a `PoE` 2 multiple-choice variant node (`isMultipleChoiceVariant`), in upstream
    /// order. The chosen variant replaces the name and the stats of the node. Empty for other
    /// nodes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<NodeVariant>,
    /// The variant that a `PoE` 2 node needs on a multiple-choice node to show and to be
    /// allocatable (upstream `variantRequirement`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_requirement: Option<VariantRequirement>,
    /// Blight oil (`PoE 1`) or Distilled Emotion (`PoE 2`) recipe names for anointing or
    /// instilling this node. Empty when the node has no recipe or the bundle predates recipes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe: Vec<String>,
    /// Node icon path from upstream `tree.lua` (for example `Art/2DArt/SkillIcons/passives/...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Inactive mastery icon path when present (`PoE 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inactive_icon: Option<String>,
    /// Active mastery icon path when present (`PoE 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_icon: Option<String>,
    /// Background effect art drawn behind an allocated mastery or cluster (`PoE 1` and `PoE 2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_effect_image: Option<String>,
    /// Frame art of a `PoE 2` node whose frame differs from the frame of its node type (upstream
    /// `nodeOverlay`), such as an ascendancy or Oracle node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_overlay: Option<NodeOverlay>,
    /// Frame art of a `PoE 2` jewel socket of an ascendancy for each ascendancy that replaces it,
    /// keyed by the replacing ascendancy (upstream `options["Abyssal Lich"].nodeOverlay`). Other
    /// nodes of a replaced ascendancy swap the ascendancy name in the names of their frames.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub replacement_overlays: BTreeMap<String, NodeOverlay>,
    /// Connector art of a `PoE 2` node, such as `CharacterPlanned` (upstream `connectionArt`).
    /// The connectors of the node use it before the default art of the tree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_art: Option<String>,
    /// Reminder lines shown under the stats in the node tooltip (upstream `reminderText`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminder_text: Vec<String>,
    /// Flavor lines shown at the end of the node tooltip (upstream `flavourText`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "flavour_text")]
    pub flavor_text: Vec<String>,
    /// Nodes that must all be allocated before a path can reach this `PoE 2` node (upstream
    /// `unlockConstraint.nodes`). Empty for a node without the constraint.
    pub unlock_nodes: Vec<u32>,
    /// Ascendancy of an Oracle unlock constraint (upstream `unlockConstraint.ascendancy`). Other
    /// unlock constraints have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock_ascendancy: Option<String>,
    /// Stable upstream id (`stringId`), for example `dexterity31`. Only `PoE` 2 trees from 0.4
    /// have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_id: Option<String>,
    /// `PoE 2` node that costs no point (upstream `isFreeAllocate`).
    pub free_allocate: bool,
    /// `PoE 2` detached quest reward node (upstream `isQuestReward`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quest_reward: bool,
    /// `PoE 2` node that a quest flag controls (upstream `isQuestFlagNode`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quest_flag: bool,
    /// `PoE 2` notable that applies to body armour or weapon mastery (upstream `applyToArmour`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub apply_to_armour: bool,
    /// `PoE 2` node that can only be allocated to a weapon set (upstream `isOnlyWeaponSet`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub only_weapon_set: bool,
    /// `PoE 2` node whose connector edges are hidden (upstream `isHideConnection`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_connection: bool,
}

/// What a switchable node becomes for one class or ascendancy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchOption {
    /// Display name of the replacement.
    pub name: String,
    /// Stat lines of the replacement.
    pub stats: Vec<String>,
}

/// Wire format. Converted to [`PassiveTreeData`], which adds a lookup index.
#[derive(Deserialize)]
struct RawPassiveTreeData {
    game: Game,
    tree_version: String,
    upstream_commit: String,
    classes: Vec<TreeClass>,
    #[serde(default)]
    alternate_ascendancies: Vec<TreeAlternateAscendancy>,
    groups: Vec<TreeGroup>,
    nodes: Vec<TreeNode>,
    #[serde(default)]
    image_nodes: Vec<TreeImageNode>,
    #[serde(default)]
    attribute_options: Vec<AttributeOption>,
    mastery_effects: BTreeMap<u32, Vec<String>>,
}

/// Normalized passive tree bundle for one game and tree version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawPassiveTreeData")]
pub struct PassiveTreeData {
    /// Game the tree belongs to.
    pub game: Game,
    /// Upstream tree version, for example `3_30`.
    pub tree_version: String,
    /// Upstream commit the bundle was exported from.
    pub upstream_commit: String,
    /// Base classes.
    pub classes: Vec<TreeClass>,
    /// Secondary ascendancies by ID. Empty for `PoE 2`, for trees without bloodlines, and for
    /// older bundles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternate_ascendancies: Vec<TreeAlternateAscendancy>,
    /// Node groups.
    pub groups: Vec<TreeGroup>,
    /// All nodes.
    pub nodes: Vec<TreeNode>,
    /// Image-only nodes (`PoE` 2), which are not part of the graph. Empty for `PoE` 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_nodes: Vec<TreeImageNode>,
    /// Options of the `PoE` 2 attribute nodes, in upstream order. Empty for `PoE` 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attribute_options: Vec<AttributeOption>,
    /// Stat lines of each mastery effect by effect id. Effect ids are unique in a tree, and several
    /// mastery nodes can offer the same effect. Empty for `PoE 2` and for older bundles.
    pub mastery_effects: BTreeMap<u32, Vec<String>>,
    #[serde(skip)]
    index: HashMap<u32, usize>,
}

impl TryFrom<RawPassiveTreeData> for PassiveTreeData {
    type Error = String;

    fn try_from(raw: RawPassiveTreeData) -> Result<Self, Self::Error> {
        let mut index = HashMap::with_capacity(raw.nodes.len());
        for (position, node) in raw.nodes.iter().enumerate() {
            if index.insert(node.id, position).is_some() {
                return Err(format!("duplicate node id {}", node.id));
            }
        }
        for node in &raw.nodes {
            let dangling = node
                .out_edges
                .iter()
                .chain(&node.in_edges)
                .find(|id| !index.contains_key(id));
            if let Some(id) = dangling {
                return Err(format!("node {} has an edge to unknown node {id}", node.id));
            }
        }
        let unknown_effect = raw.nodes.iter().find_map(|node| {
            node.mastery_effect_ids
                .iter()
                .find(|id| !raw.mastery_effects.contains_key(id))
                .map(|id| (node.id, *id))
        });
        if let Some((node, effect)) = unknown_effect {
            return Err(format!(
                "node {node} offers unknown mastery effect {effect}"
            ));
        }
        let groups: HashSet<u32> = raw.groups.iter().map(|group| group.id).collect();
        if let Some(image) = raw
            .image_nodes
            .iter()
            .find(|image| !groups.contains(&image.group_id))
        {
            return Err(format!(
                "image node {} is in unknown group {}",
                image.id, image.group_id
            ));
        }
        let tree = Self {
            game: raw.game,
            tree_version: raw.tree_version,
            upstream_commit: raw.upstream_commit,
            classes: raw.classes,
            alternate_ascendancies: raw.alternate_ascendancies,
            groups: raw.groups,
            nodes: raw.nodes,
            image_nodes: raw.image_nodes,
            attribute_options: raw.attribute_options,
            mastery_effects: raw.mastery_effects,
            index,
        };
        if let Some(node) = choices::unknown_variant_requirement(&tree) {
            return Err(format!("node {node} needs an unknown variant"));
        }
        Ok(tree)
    }
}

impl PassiveTreeData {
    /// The orbits of the groups of the tree.
    #[must_use]
    pub fn orbits(&self) -> Orbits {
        Orbits::of(self.game, &self.tree_version)
    }

    /// Loads and validates a tree bundle from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read, is not valid bundle JSON, has duplicate
    /// node ids, has edges to unknown nodes, has mastery nodes with unknown effect ids, has
    /// nodes that need an unknown variant, or has image nodes in unknown groups.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        read_bundle(path)
    }

    /// Returns the node with the given id.
    #[must_use]
    pub fn node(&self, id: u32) -> Option<&TreeNode> {
        self.index
            .get(&id)
            .and_then(|&position| self.nodes.get(position))
    }

    /// Returns the secondary ascendancy with the given ID.
    #[must_use]
    pub fn alternate_ascendancy(&self, id: u32) -> Option<&TreeAlternateAscendancy> {
        self.alternate_ascendancies.iter().find(|asc| asc.id == id)
    }

    /// Returns the stat lines of the mastery effect with the given id.
    #[must_use]
    pub fn mastery_effect_stats(&self, effect_id: u32) -> Option<&[String]> {
        self.mastery_effects.get(&effect_id).map(Vec::as_slice)
    }

    /// Returns the sorted, unique ids of nodes linked to `id` in either direction.
    ///
    /// Returns an empty list for an unknown id.
    #[must_use]
    pub fn neighbors(&self, id: u32) -> Vec<u32> {
        let Some(node) = self.node(id) else {
            return Vec::new();
        };
        let mut ids: Vec<u32> = node
            .out_edges
            .iter()
            .chain(&node.in_edges)
            .copied()
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Returns the sorted ids of allocated nodes connected to `class_start`.
    ///
    /// Delegates to [`Self::validate_allocated_from_roots`] with a single root.
    #[must_use]
    pub fn validate_allocated(&self, class_start: u32, allocated: &[u32]) -> Vec<u32> {
        self.validate_allocated_from_roots(&[class_start], allocated)
    }

    /// Returns the sorted ids of allocated nodes connected to any root in `roots`.
    ///
    /// Matches `PoB` connectivity rules: callers pass the base class start node plus any active
    /// ascendancy start node. Traversal never expands out of [`NodeKind::Mastery`] nodes, does
    /// not walk through non-root [`NodeKind::ClassStart`] nodes, and does not step from a
    /// main-tree node into an ascendancy node (`PassiveSpec:FindStartFromNode`). An ascendancy
    /// node such as `Path of the Sorceress` links its ascendancy to the main tree, not back.
    #[must_use]
    pub fn validate_allocated_from_roots(&self, roots: &[u32], allocated: &[u32]) -> Vec<u32> {
        self.validate_allocated_from_roots_with(roots, allocated, |id| self.neighbors(id))
    }

    /// Returns the sorted ids of allocated nodes connected to a root through the supplied edges.
    ///
    /// The callback supplies all neighbors and may include allocated ids absent from the tree.
    /// Roots must be tree nodes. The same mastery, class start, and ascendancy rules apply as in
    /// [`Self::validate_allocated_from_roots`]. Ids absent from the tree are main-tree nodes.
    #[must_use]
    pub fn validate_allocated_from_roots_with<F, I>(
        &self,
        roots: &[u32],
        allocated: &[u32],
        neighbors: F,
    ) -> Vec<u32>
    where
        F: Fn(u32) -> I,
        I: IntoIterator<Item = u32>,
    {
        let allocated_set: HashSet<u32> = allocated.iter().copied().collect();
        let root_set: HashSet<u32> = roots
            .iter()
            .copied()
            .filter(|id| self.node(*id).is_some())
            .collect();
        if root_set.is_empty() {
            return Vec::new();
        }
        let mut visited: HashSet<u32> = root_set.clone();
        let mut queue: VecDeque<u32> = root_set.iter().copied().collect();
        let in_ascendancy = |id: u32| {
            self.node(id)
                .is_some_and(|node| node.ascendancy_name.is_some())
        };
        while let Some(current) = queue.pop_front() {
            let kind = self.node(current).map(|node| node.kind);
            if kind == Some(NodeKind::Mastery)
                || (kind == Some(NodeKind::ClassStart) && !root_set.contains(&current))
            {
                continue;
            }
            let from_main_tree = !in_ascendancy(current);
            for next in neighbors(current) {
                if allocated_set.contains(&next)
                    && !(from_main_tree && in_ascendancy(next))
                    && visited.insert(next)
                {
                    queue.push_back(next);
                }
            }
        }
        let mut connected: Vec<u32> = visited
            .into_iter()
            .filter(|id| allocated_set.contains(id))
            .collect();
        connected.sort_unstable();
        connected
    }

    /// Counts nodes of the given kind.
    #[must_use]
    pub fn count_kind(&self, kind: NodeKind) -> usize {
        self.nodes.iter().filter(|node| node.kind == kind).count()
    }

    /// Extracts keystone and character class names from this tree for the modifier parser.
    #[must_use]
    pub fn parser_names(&self) -> TreeNames {
        TreeNames::from_tree(self)
    }
}

pub(crate) fn read_bundle<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("failed to parse {}: {err}", path.display()))
}
