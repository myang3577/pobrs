//! Versioned `PoE 1` and `PoE 2` Atlas passive skill tree schema and helpers.
//!
//! Wraps [`PassiveTreeData`] (with empty classes) so tree layout and search code can reuse the
//! normalized graph without adding Atlas-only fields to character passive trees.

mod masters;
mod subtrees;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::str::FromStr;

use pob_core::Game;
use serde::{Deserialize, Serialize};

pub use self::masters::{AtlasMaster, AtlasMasterKeystone, MASTER_KEYSTONE_ROWS};
pub use self::subtrees::{AtlasNodeInfo, AtlasRoot, AtlasSubtree};
use super::{NodeKind, PassiveTreeData, TreeNode, read_bundle};

/// Ruleset variant of an Atlas passive tree. `PoE 2` has only [`Self::Standard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AtlasVariant {
    /// Standard and challenge league Atlas tree (`data.json`).
    Standard,
    /// Ruthless Atlas tree (`ruthless.json`).
    Ruthless,
}

impl AtlasVariant {
    /// All supported Atlas variants in canonical order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Ruthless];

    /// Lowercase variant identifier (`"standard"` or `"ruthless"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Ruthless => "ruthless",
        }
    }

    /// Filename suffix after `<version>` (`""` or `"_ruthless"`).
    #[must_use]
    pub const fn file_suffix(self) -> &'static str {
        match self {
            Self::Standard => "",
            Self::Ruthless => "_ruthless",
        }
    }
}

impl fmt::Display for AtlasVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AtlasVariant {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "standard" => Ok(Self::Standard),
            "ruthless" => Ok(Self::Ruthless),
            _ => Err(format!(
                "unknown atlas variant '{value}': expected 'standard' or 'ruthless'"
            )),
        }
    }
}

/// A pair of connected Atlas Gateway (`isWormhole`) nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AtlasGatewayPair {
    /// First gateway node ID (`from < to`).
    pub from: u32,
    /// Second gateway node ID (`from < to`).
    pub to: u32,
}

/// Explicit connector geometry for an Atlas edge (`connections` in GGG's export).
///
/// When `orbit == 0`, the edge is drawn straight even if both nodes share a group and orbit.
/// When `orbit > 0`, the edge is drawn as an arc of that orbit's radius around `center`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtlasConnection {
    /// Source node ID of the connection record.
    pub from: u32,
    /// Target node ID of the connection record.
    pub to: u32,
    /// Orbit index for the arc radius, or `0` for an explicit straight line.
    pub orbit: u32,
    /// Explicit world-space arc center `(x, y)` when `orbit > 0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
}

/// World-space offset of a group's decorative background art (`offsetX` / `offsetY`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GroupBackgroundOffset {
    /// Horizontal offset from the group origin.
    pub x: f64,
    /// Vertical offset from the group origin.
    pub y: f64,
}

#[derive(Deserialize)]
struct RawAtlasTreeData {
    variant: AtlasVariant,
    tree: PassiveTreeData,
    start_node: u32,
    points: u32,
    gateways: Vec<AtlasGatewayPair>,
    #[serde(default)]
    connections: Vec<AtlasConnection>,
    #[serde(default)]
    group_background_offsets: BTreeMap<u32, GroupBackgroundOffset>,
    #[serde(default)]
    subtrees: Vec<AtlasSubtree>,
    #[serde(default)]
    node_info: BTreeMap<u32, AtlasNodeInfo>,
    #[serde(default)]
    masters: Vec<AtlasMaster>,
}

/// Normalized Atlas passive tree bundle for one game, version, and variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawAtlasTreeData")]
pub struct AtlasTreeData {
    /// Ruleset variant (`Standard` or `Ruthless`).
    pub variant: AtlasVariant,
    /// Normalized passive tree graph (empty classes, choices in `TreeNode::variants`).
    pub tree: PassiveTreeData,
    /// Start node of the main tree (`PoE 1` `root.out`, `29045` in 3.30).
    pub start_node: u32,
    /// Point budget of the main tree (`PoE 1` `points.totalPoints`, `150` in 3.30).
    pub points: u32,
    /// Connected Atlas gateway (`isWormhole`) pairs, sorted by `(from, to)`.
    pub gateways: Vec<AtlasGatewayPair>,
    /// Explicit connector geometry overrides (`connections` in GGG's export), sorted by
    /// `(from, to)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<AtlasConnection>,
    /// Decorative group background offsets (`offsetX`/`offsetY`), keyed by group ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub group_background_offsets: BTreeMap<u32, GroupBackgroundOffset>,
    /// Mechanic sub-trees (`PoE 2`), each with its own start node and point budget.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtrees: Vec<AtlasSubtree>,
    /// Atlas data of every node, keyed by node ID (`PoE 2`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub node_info: BTreeMap<u32, AtlasNodeInfo>,
    /// Atlas Masters (`PoE 2`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masters: Vec<AtlasMaster>,
}

impl TryFrom<RawAtlasTreeData> for AtlasTreeData {
    type Error = String;

    fn try_from(raw: RawAtlasTreeData) -> Result<Self, Self::Error> {
        if raw.tree.game == Game::Poe2 && raw.variant != AtlasVariant::Standard {
            return Err(format!("a poe2 atlas tree has no {} variant", raw.variant));
        }
        if raw.tree.game == Game::Poe1
            && !(raw.subtrees.is_empty() && raw.node_info.is_empty() && raw.masters.is_empty())
        {
            return Err("a poe1 atlas tree has no sub-trees, node data, or masters".to_owned());
        }
        if raw.tree.node(raw.start_node).is_none() {
            return Err(format!(
                "atlas start node {} does not exist in tree",
                raw.start_node
            ));
        }
        if raw.points == 0 {
            return Err("atlas tree point budget must be greater than zero".to_owned());
        }
        validate_gateways(&raw.tree, &raw.gateways)?;
        validate_connections(&raw.tree, &raw.connections)?;
        validate_group_offsets(&raw.tree, &raw.group_background_offsets)?;
        subtrees::validate_subtrees(&raw.tree, raw.start_node, &raw.subtrees)?;
        let roots: BTreeSet<u32> = std::iter::once(raw.start_node)
            .chain(raw.subtrees.iter().map(|subtree| subtree.start_node))
            .collect();
        subtrees::validate_node_info(&raw.tree, &roots, &raw.node_info)?;
        masters::validate_masters(&raw.masters)?;
        Ok(Self {
            variant: raw.variant,
            tree: raw.tree,
            start_node: raw.start_node,
            points: raw.points,
            gateways: raw.gateways,
            connections: raw.connections,
            group_background_offsets: raw.group_background_offsets,
            subtrees: raw.subtrees,
            node_info: raw.node_info,
            masters: raw.masters,
        })
    }
}

fn validate_gateways(tree: &PassiveTreeData, gateways: &[AtlasGatewayPair]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for pair in gateways {
        if pair.from == pair.to {
            return Err(format!(
                "atlas gateway node {} pairs with itself",
                pair.from
            ));
        }
        for id in [pair.from, pair.to] {
            if tree.node(id).is_none() {
                return Err(format!("atlas gateway node {id} does not exist in tree"));
            }
            if !seen.insert(id) {
                return Err(format!(
                    "atlas gateway node {id} appears in more than one pair"
                ));
            }
        }
    }
    Ok(())
}

fn validate_connections(
    tree: &PassiveTreeData,
    connections: &[AtlasConnection],
) -> Result<(), String> {
    for conn in connections {
        if conn.from == conn.to {
            return Err(format!(
                "atlas connection on node {} loops to itself",
                conn.from
            ));
        }
        if tree.node(conn.from).is_none() || tree.node(conn.to).is_none() {
            return Err(format!(
                "atlas connection {} -> {} references an unknown node",
                conn.from, conn.to
            ));
        }
        match (conn.orbit, conn.center) {
            (0, None) => {}
            (0, Some(_)) => {
                return Err(format!(
                    "straight atlas connection {} -> {} must not have an arc center",
                    conn.from, conn.to
                ));
            }
            (_, Some([x, y])) if x.is_finite() && y.is_finite() => {}
            (_, _) => {
                return Err(format!(
                    "arc atlas connection {} -> {} (orbit {}) requires a finite center",
                    conn.from, conn.to, conn.orbit
                ));
            }
        }
    }
    Ok(())
}

fn validate_group_offsets(
    tree: &PassiveTreeData,
    offsets: &BTreeMap<u32, GroupBackgroundOffset>,
) -> Result<(), String> {
    let group_ids: BTreeSet<u32> = tree.groups.iter().map(|group| group.id).collect();
    for (&group_id, offset) in offsets {
        if !group_ids.contains(&group_id) {
            return Err(format!(
                "atlas group background offset references unknown group {group_id}"
            ));
        }
        if !offset.x.is_finite() || !offset.y.is_finite() {
            return Err(format!(
                "atlas group {group_id} background offset must be finite"
            ));
        }
    }
    Ok(())
}

impl AtlasTreeData {
    /// Loads and validates an Atlas tree bundle from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read, is not valid bundle JSON, or fails Atlas
    /// schema validation.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        read_bundle(path)
    }

    /// Returns whether `node_id` is an Atlas Gateway (`isWormhole`) node.
    #[must_use]
    pub fn is_gateway(&self, node_id: u32) -> bool {
        self.gateway_partner(node_id).is_some()
    }

    /// Returns the partner gateway node ID if `node_id` is an Atlas Gateway.
    #[must_use]
    pub fn gateway_partner(&self, node_id: u32) -> Option<u32> {
        self.gateways.iter().find_map(|pair| {
            if pair.from == node_id {
                Some(pair.to)
            } else if pair.to == node_id {
                Some(pair.from)
            } else {
                None
            }
        })
    }

    /// Returns whether `node_id` is a decorative Atlas mastery marker (no stats, no links, no
    /// selectable mastery effects).
    #[must_use]
    pub fn is_decorative_mastery(&self, node_id: u32) -> bool {
        self.tree.node(node_id).is_some_and(|node| {
            node.kind == NodeKind::Mastery && node.mastery_effect_ids.is_empty()
        })
    }

    /// Returns the explicit connector override for the undirected edge between `a` and `b`, if any.
    #[must_use]
    pub fn connection(&self, a: u32, b: u32) -> Option<&AtlasConnection> {
        self.connections
            .iter()
            .find(|conn| (conn.from == a && conn.to == b) || (conn.from == b && conn.to == a))
    }

    /// Returns the decorative background offset for `group_id`, if any.
    #[must_use]
    pub fn group_background_offset(&self, group_id: u32) -> Option<GroupBackgroundOffset> {
        self.group_background_offsets.get(&group_id).copied()
    }

    /// The trees of the Atlas with their start nodes and point budgets: the main tree first, then
    /// the sub-trees in data order.
    #[must_use]
    pub fn roots(&self) -> Vec<AtlasRoot<'_>> {
        let main = AtlasRoot {
            start_node: self.start_node,
            points: self.points,
            subtree: None,
        };
        std::iter::once(main)
            .chain(self.subtrees.iter().map(|subtree| AtlasRoot {
                start_node: subtree.start_node,
                points: subtree.points,
                subtree: Some(subtree),
            }))
            .collect()
    }

    /// The start node of the tree that holds `node_id`, or `None` for an unknown node. Every node
    /// of a tree without sub-trees belongs to the main tree.
    #[must_use]
    pub fn root_of(&self, node_id: u32) -> Option<u32> {
        self.tree.node(node_id)?;
        Some(
            self.node_info
                .get(&node_id)
                .map_or(self.start_node, |info| info.root),
        )
    }

    /// The Atlas Master with the table ID `id`.
    #[must_use]
    pub fn master(&self, id: &str) -> Option<&AtlasMaster> {
        self.masters.iter().find(|master| master.id == id)
    }

    /// Iterates over all multiple-choice Atlas nodes (`!node.variants.is_empty()`).
    pub fn choice_nodes(&self) -> impl Iterator<Item = &TreeNode> {
        self.tree
            .nodes
            .iter()
            .filter(|node| !node.variants.is_empty())
    }
}
