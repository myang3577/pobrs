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
/// Inner and outer distance of each jewel radius, in `data.jewelRadii["0_1"]` order. Indices
/// `0..4` are fixed radii, `4..12` are `Variable` rings, and `12..16` are the `+40%` Time-Lost
/// radius tiers (`Baryanic Leylines`).
const RADII: [(f64, f64); 16] = [
    (0.0, 1000.0),
    (0.0, 1150.0),
    (0.0, 1300.0),
    (0.0, 1500.0),
    (650.0, 950.0),
    (800.0, 1100.0),
    (950.0, 1250.0),
    (1100.0, 1400.0),
    (1250.0, 1550.0),
    (1400.0, 1700.0),
    (1650.0, 1950.0),
    (1800.0, 2100.0),
    (0.0, 1400.0),
    (0.0, 1610.0),
    (0.0, 1820.0),
    (0.0, 2100.0),
];

/// Upgraded radius tiers for `"Non-Unique Time-Lost Jewels have X% increased radius"`
/// (`data.nonUniqueTimeLostJewelRadiusUpgrades` in `Data.lua`).
const TIME_LOST_UPGRADES: [(f64, [usize; 4]); 1] = [(40.0, [12, 13, 14, 15])];

/// Index into [`RADII`] of a fixed radius label such as `Very Large`.
pub(super) fn fixed_radius_index(label: &str) -> Option<usize> {
    ["Small", "Medium", "Large", "Very Large"]
        .iter()
        .position(|&name| name == label)
}

/// Resolves the effective radius index for a non-unique Time-Lost jewel (`Data.lua`).
pub(super) fn resolve_time_lost_radius_index(base_index: usize, upgrade_pct: f64) -> usize {
    if upgrade_pct <= 0.0 || base_index >= 4 {
        return base_index;
    }
    TIME_LOST_UPGRADES
        .iter()
        .filter(|&&(pct, _)| pct <= upgrade_pct)
        .max_by(|(a, _), (b, _)| a.total_cmp(b))
        .map_or(base_index, |(_, map)| map[base_index])
}

/// Inner and outer distance in tree units of the jewel radius at an index of [`RADII`], with the
/// jewel distance multiplier applied.
pub(super) fn ring(radius: usize) -> Option<(f64, f64)> {
    let &(inner, outer) = RADII.get(radius)?;
    Some((inner * DISTANCE_MULTIPLIER, outer * DISTANCE_MULTIPLIER))
}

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

    /// Whether a node has a position in the tree.
    pub(super) fn has_position(&self, node: u32) -> bool {
        self.at.contains_key(&node)
    }

    /// Ids of the nodes inside a jewel radius of a socket. `radius` indexes [`RADII`]. The socket
    /// itself, masteries, and nodes without a position are never inside a radius. Unknown
    /// indexes give no nodes.
    pub(super) fn nodes_in_radius(
        &self,
        tree: &PassiveTreeData,
        socket: u32,
        radius: usize,
    ) -> HashSet<u32> {
        let (Some((inner, outer)), Some(&(sx, sy))) = (ring(radius), self.at.get(&socket)) else {
            return HashSet::new();
        };
        let within = |&(x, y): &(f64, f64)| {
            let distance = (x - sx).hypot(y - sy);
            (inner..=outer).contains(&distance)
        };
        tree.nodes
            .iter()
            .filter(|node| node.id != socket && node.kind != NodeKind::Mastery)
            .filter(|node| self.at.get(&node.id).is_some_and(within))
            .map(|node| node.id)
            .collect()
    }
}
