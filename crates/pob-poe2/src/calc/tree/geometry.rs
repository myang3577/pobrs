//! Passive node positions and jewel radius membership (`PassiveTree.lua` and `Data.lua`).

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

use pob_data_gen::game_data::{GameDataBundle, JewelRadiusDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

/// All jewel radii in upstream `data.jewelRadii["0_1"]` order, in tree units, from the exported
/// game data.
#[must_use]
pub fn jewel_radii(data: &GameDataBundle) -> Vec<JewelRadiusDef> {
    data.jewel_radii.clone()
}

/// Resolves the effective radius index for a non-unique Time-Lost jewel
/// (`data.resolveTimeLostRadiusIndex` in `Data.lua`): with `Non-Unique Time-Lost Jewels have X%
/// increased radius` of at least the percent of the increased disc of its size, a disc becomes
/// that disc.
pub(super) fn resolve_time_lost_radius_index(
    data: &GameDataBundle,
    base_index: usize,
    upgrade_pct: f64,
) -> usize {
    data.increased_jewel_disc_index(base_index)
        .filter(|&index| {
            (data.jewel_radii.get(index))
                .and_then(|disc| disc.increased_percent)
                .is_some_and(|percent| upgrade_pct >= f64::from(percent))
        })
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
        let orbits = tree.orbits();
        let mut at = HashMap::new();
        for node in &tree.nodes {
            let placed = node
                .group_id
                .and_then(|group| centers.get(&group))
                .zip(node.orbit.zip(node.orbit_index));
            let Some((&(gx, gy), (orbit, slot))) = placed else {
                continue;
            };
            let index = usize::try_from(orbit).unwrap_or(usize::MAX);
            let of_orbit = orbits.radii().get(index).zip(orbits.slots().get(index));
            let Some((&radius, &count)) = of_orbit else {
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use pob_data_gen::game_data::GameDataBundle;
    use pob_data_gen::tree::PassiveTreeData;

    use super::TreeGeometry;

    /// The sets of upstream `nodesInRadius` for a socket whose radii end close to nodes.
    #[test]
    fn the_radius_of_a_socket_reaches_the_nodes_of_upstream() -> Result<(), String> {
        const SOCKET: u32 = 344;
        const TOTEM_DAMAGE: u32 = 38_124;
        const BREAKING_POINT: u32 = 7777;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let tree = PassiveTreeData::from_path(&dir.join("tree-poe2-1_0.json"))?;
        let data = GameDataBundle::from_path(&dir.join("game-data-poe2.json"))?;
        let geometry = TreeGeometry::new(&tree);
        let small = geometry.nodes_in_radius(&tree, &data, SOCKET, 0);
        let medium = geometry.nodes_in_radius(&tree, &data, SOCKET, 1);
        assert!(!small.contains(&TOTEM_DAMAGE));
        assert!(medium.contains(&TOTEM_DAMAGE));
        assert!(medium.contains(&BREAKING_POINT));
        Ok(())
    }
}
