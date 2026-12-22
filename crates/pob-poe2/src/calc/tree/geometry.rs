//! Passive node positions and jewel radius membership (`PassiveTree.lua` and `Data.lua`).

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

use pob_data_gen::game_data::{GameDataBundle, JewelRadiusDef};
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
/// The `Non-Unique Time-Lost Jewels have X% increased radius` percent from which such jewels take
/// the increased disc of their size (`data.nonUniqueTimeLostJewelRadiusUpgrades` in `Data.lua`).
const TIME_LOST_UPGRADE_PERCENT: f64 = 40.0;

/// All jewel radii in upstream `data.jewelRadii["0_1"]` order, in tree units, from the exported
/// game data.
#[must_use]
pub fn jewel_radii(data: &GameDataBundle) -> Vec<JewelRadiusDef> {
    data.jewel_radii.clone()
}

/// Resolves the effective radius index for a non-unique Time-Lost jewel (`Data.lua`): from
/// `TIME_LOST_UPGRADE_PERCENT`, a disc becomes the increased disc of its size.
pub(super) fn resolve_time_lost_radius_index(
    data: &GameDataBundle,
    base_index: usize,
    upgrade_pct: f64,
) -> usize {
    if upgrade_pct < TIME_LOST_UPGRADE_PERCENT {
        return base_index;
    }
    data.increased_jewel_disc_index(base_index)
        .unwrap_or(base_index)
}

/// Inner and outer distance in tree units of the jewel radius at `radius` in `data.jewel_radii`.
pub(super) fn ring(data: &GameDataBundle, radius: usize) -> Option<(f64, f64)> {
    let entry = data.jewel_radii.get(radius)?;
    Some((entry.inner, entry.outer))
}

/// Position of every node that belongs to a group of one tree.
pub(super) struct TreeGeometry {
    at: HashMap<u32, (f64, f64)>,
}

impl TreeGeometry {
    pub(super) fn new(tree: &PassiveTreeData) -> Self {
        let centers: HashMap<u32, (f64, f64)> =
            tree.groups.iter().map(|g| (g.id, (g.x, g.y))).collect();
        let mut at = HashMap::new();
        for node in &tree.nodes {
            let placed = node
                .group_id
                .and_then(|group| centers.get(&group))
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

    /// Ids of the nodes inside a jewel radius of a socket. `radius` indexes `data.jewel_radii`. The
    /// socket itself, masteries, and nodes without a position are never inside a radius. Unknown
    /// indexes give no nodes.
    pub(super) fn nodes_in_radius(
        &self,
        tree: &PassiveTreeData,
        data: &GameDataBundle,
        socket: u32,
        radius: usize,
    ) -> HashSet<u32> {
        tree.nodes
            .iter()
            .filter(|node| node.id != socket && node.kind != NodeKind::Mastery)
            .filter(|node| self.within(data, socket, radius, node.id))
            .map(|node| node.id)
            .collect()
    }

    /// Whether `node` is inside the jewel radius at `radius` around the node `center`. A node
    /// without a position is never inside a radius.
    pub(super) fn within(
        &self,
        data: &GameDataBundle,
        center: u32,
        radius: usize,
        node: u32,
    ) -> bool {
        let (Some((inner, outer)), Some(&(cx, cy)), Some(&(x, y))) =
            (ring(data, radius), self.at.get(&center), self.at.get(&node))
        else {
            return false;
        };
        (inner..=outer).contains(&(x - cx).hypot(y - cy))
    }
}
