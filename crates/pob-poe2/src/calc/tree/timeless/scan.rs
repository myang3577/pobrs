//! The jewel sockets and the seeds of the timeless jewel finder (`FindTimelessJewel` in
//! `TreeTab.lua`). A seed changes the tree as the scan shows, as both roll the same conquests.

use std::collections::HashSet;

use pob_data_gen::game_data::{GameDataBundle, TimelessNodeChange, TimelessSeedNode};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::conquest::{SocketRolls, is_notable};
use super::kinds::{TimelessJewelKind, replacement};
use crate::calc::tree::geometry::{TreeGeometry, is_sinister_socket};

/// The radius of both timeless jewels.
const RADIUS: &str = "Very Large";

/// The sockets of a tree that can hold a timeless jewel.
pub struct TimelessSockets<'a> {
    data: &'a GameDataBundle,
    tree: &'a PassiveTreeData,
    geometry: TreeGeometry,
}

impl<'a> TimelessSockets<'a> {
    /// Reads the positions of the passives of `tree`.
    #[must_use]
    pub fn new(data: &'a GameDataBundle, tree: &'a PassiveTreeData) -> Self {
        Self {
            data,
            tree,
            geometry: TreeGeometry::new(tree),
        }
    }

    /// Whether the passive is a socket that can hold a timeless jewel.
    #[must_use]
    pub fn accepts(data: &GameDataBundle, node: &TreeNode) -> bool {
        node.kind == NodeKind::JewelSocket
            && node.ascendancy_name.is_none()
            && !is_sinister_socket(node)
            && data.legion.conquest.slot_index(node.id).is_some()
    }

    /// The keystones and notables that a timeless jewel in `socket` conquers, in passive id order.
    #[must_use]
    pub fn radius_nodes(&self, socket: u32) -> Vec<&'a TreeNode> {
        let Some(radius) = self.data.jewel_disc_index(RADIUS) else {
            return Vec::new();
        };
        let ids = self
            .geometry
            .nodes_in_radius(self.tree, self.data, socket, radius);
        let mut nodes: Vec<_> = ids
            .into_iter()
            .filter_map(|id| self.tree.node(id))
            .filter(|node| node.ascendancy_name.is_none())
            .filter(|node| matches!(node.kind, NodeKind::Keystone | NodeKind::Notable))
            .collect();
        nodes.sort_by_key(|node| node.id);
        nodes
    }

    /// The name of the keystone closest to `socket` in the radius, or of the closest notable when
    /// the radius has no keystone.
    #[must_use]
    pub fn area_name(&self, socket: u32) -> Option<&'a str> {
        let nodes = self.radius_nodes(socket);
        let closest = |kind: NodeKind| {
            nodes
                .iter()
                .filter(|node| node.kind == kind)
                .filter_map(|node| Some((self.geometry.distance(socket, node.id)?, node)))
                .min_by(|(a, _), (b, _)| a.total_cmp(b))
                .map(|(_, node)| node.name.as_str())
        };
        closest(NodeKind::Keystone).or_else(|| closest(NodeKind::Notable))
    }
}

/// Seed scan of one kind of timeless jewel in one socket.
pub struct TimelessSeedScan<'a> {
    kind: &'static TimelessJewelKind,
    rolls: SocketRolls<'a>,
    /// The notables in the radius that the scan reads, in passive id order.
    notables: Vec<u32>,
}

impl<'a> TimelessSeedScan<'a> {
    /// Prepares a scan of `kind` in `socket`. With `only`, the scan reads only those passives
    /// (`Filter Nodes`). `None` when the socket cannot hold a timeless jewel, or when `tree` is not
    /// the current tree.
    #[must_use]
    pub fn new(
        data: &'a GameDataBundle,
        tree: &PassiveTreeData,
        kind: &'static TimelessJewelKind,
        socket: u32,
        only: Option<&HashSet<u32>>,
    ) -> Option<Self> {
        if !TimelessSockets::accepts(data, tree.node(socket)?) {
            return None;
        }
        let notables = TimelessSockets::new(data, tree)
            .radius_nodes(socket)
            .into_iter()
            .filter(|node| is_notable(node))
            .map(|node| node.id)
            .filter(|id| only.is_none_or(|only| only.contains(id)))
            .collect();
        Some(Self {
            kind,
            rolls: SocketRolls::new(kind, socket, (tree, data))?,
            notables,
        })
    }

    /// All item seeds of the jewel, lowest first.
    #[must_use]
    pub fn seeds(&self) -> Vec<u32> {
        let (min, max) = self.kind.seeds;
        (min..=max).collect()
    }

    /// What `seed` gives to each notable of the scan, in passive id order.
    #[must_use]
    pub fn seed_nodes(&self, seed: u32) -> Vec<TimelessSeedNode<'a>> {
        self.rolls
            .conquer(seed, self.notables.iter().copied())
            .into_iter()
            .map(|(node_id, def)| TimelessSeedNode {
                node_id,
                mods: vec![replacement(def)],
            })
            .collect()
    }

    /// How `seed` changes a notable of the scan.
    #[must_use]
    pub fn node_change(&self, seed: u32, node_id: u32) -> Option<TimelessNodeChange> {
        let notable = self.notables.iter().copied().find(|id| *id == node_id)?;
        let (_, def) = self.rolls.conquer(seed, [notable]).pop()?;
        Some(TimelessNodeChange {
            name: def.name.clone(),
            stat_lines: def.stat_lines.clone(),
            replaced: true,
        })
    }
}
