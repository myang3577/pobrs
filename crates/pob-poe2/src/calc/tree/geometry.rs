//! Passive node positions and jewel radius membership (`PassiveTree.lua` and `Data.lua`).

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

use pob_data_gen::tree::{NodeKind, PassiveTreeData};

/// Orbit radii of the `PoE` 2 tree (`constants.orbitRadii`) and the node count of each orbit
/// (`constants.skillsPerOrbit`).
const ORBITS: [(f64, u32); 10] = [
    (0.0, 1),
    (82.0, 12),
    (162.0, 24),
    (335.0, 24),
    (493.0, 72),
    (662.0, 72),
    (846.0, 72),
    (251.0, 24),
    (1080.0, 72),
    (1322.0, 144),
];
/// `PassiveTreeJewelDistanceMultiplier` (`Misc.lua`).
const DISTANCE_MULTIPLIER: f64 = 1.2;
/// Outer radius of each fixed jewel radius (`data.jewelRadii["0_1"]`).
const FIXED_RADII: [(&str, f64); 4] = [
    ("Small", 1000.0),
    ("Medium", 1150.0),
    ("Large", 1300.0),
    ("Very Large", 1500.0),
];

/// Position of every node that belongs to a group of one tree.
pub(super) struct TreeGeometry {
    at: HashMap<u32, (f64, f64)>,
}

impl TreeGeometry {
    pub(super) fn new(tree: &PassiveTreeData) -> Self {
        let centres: HashMap<u32, (f64, f64)> =
            tree.groups.iter().map(|g| (g.id, (g.x, g.y))).collect();
        let mut at = HashMap::new();
        for node in &tree.nodes {
            let placed = node
                .group_id
                .and_then(|group| centres.get(&group))
                .zip(node.orbit.zip(node.orbit_index));
            let Some((&(gx, gy), (orbit, slot))) = placed else {
                continue;
            };
            let Some(&(radius, count)) = ORBITS.get(usize::try_from(orbit).unwrap_or(usize::MAX))
            else {
                continue;
            };
            let angle = TAU * f64::from(slot) / f64::from(count);
            at.insert(
                node.id,
                (gx + radius * angle.sin(), gy - radius * angle.cos()),
            );
        }
        Self { at }
    }

    /// Ids of the nodes inside a jewel radius of a socket. The socket itself, masteries, and
    /// nodes without a position are never inside a radius. Unknown labels give no nodes.
    pub(super) fn nodes_in_radius(
        &self,
        tree: &PassiveTreeData,
        socket: u32,
        label: &str,
    ) -> HashSet<u32> {
        let outer = FIXED_RADII
            .iter()
            .find_map(|&(name, outer)| (name == label).then_some(outer * DISTANCE_MULTIPLIER));
        let (Some(outer), Some(&(sx, sy))) = (outer, self.at.get(&socket)) else {
            return HashSet::new();
        };
        let within = |&(x, y): &(f64, f64)| (x - sx).hypot(y - sy) <= outer;
        tree.nodes
            .iter()
            .filter(|node| node.id != socket && node.kind != NodeKind::Mastery)
            .filter(|node| self.at.get(&node.id).is_some_and(within))
            .map(|node| node.id)
            .collect()
    }
}
