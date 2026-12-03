//! Passive tree node positions and jewel radius membership (`PassiveTree.lua`, `Data.lua`).

use std::collections::{HashMap, HashSet};

use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeGroup, TreeNode};

use super::super::cluster::is_child_expansion_socket;

/// Orbit radii of the tree. Orbit 0 is the group centre.
const ORBIT_RADII: [f64; 7] = [0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0];
/// Node count of each orbit.
const SKILLS_PER_ORBIT: [u32; 7] = [1, 6, 16, 16, 40, 72, 72];
/// Angles in degrees of the first quarter of the 16-node orbits. The game places nodes at 30 and
/// 45 degree steps. The other quarters repeat the pattern.
const QUARTER_16: [f64; 4] = [0.0, 30.0, 45.0, 60.0];
/// Angles in degrees of the first quarter of the 40-node orbits (10 and 45 degree steps).
const QUARTER_40: [f64; 10] = [0.0, 10.0, 20.0, 30.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0];

/// Jewel radius ring: label, inner, and outer radius (`data.jewelRadii["3_16"]`).
const JEWEL_RADII: [(&str, f64, f64); 5] = [
    ("Small", 0.0, 960.0),
    ("Medium", 0.0, 1440.0),
    ("Large", 0.0, 1800.0),
    ("Very Large", 0.0, 2400.0),
    ("Massive", 0.0, 2880.0),
];

/// Returns the ring of a fixed jewel radius label. Variable radii are not supported.
fn ring_for_label(label: &str) -> Option<(f64, f64)> {
    JEWEL_RADII
        .iter()
        .find(|(name, _, _)| *name == label.trim())
        .map(|&(_, inner, outer)| (inner, outer))
}

fn quarter_angle(quarter: &[f64], index: usize) -> Option<f64> {
    let turn = f64::from(u32::try_from(index / quarter.len()).ok()?);
    Some(90.0 * turn + quarter.get(index % quarter.len())?)
}

fn orbit_angle(orbit: usize, index: u32) -> Option<f64> {
    let count = *SKILLS_PER_ORBIT.get(orbit)?;
    let slot = usize::try_from(index).ok()?;
    let degrees = match count {
        16 => quarter_angle(&QUARTER_16, slot)?,
        40 => quarter_angle(&QUARTER_40, slot)?,
        _ => 360.0 * f64::from(index) / f64::from(count),
    };
    Some(degrees.to_radians())
}

/// Positions of the nodes of one tree.
pub(super) struct TreeGeometry {
    positions: HashMap<u32, (f64, f64)>,
}

impl TreeGeometry {
    /// Computes the position of every node that belongs to a group.
    pub(super) fn new(tree: &PassiveTreeData) -> Self {
        let groups: HashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
        let positions = tree
            .nodes
            .iter()
            .filter_map(|node| Some((node.id, position(node, &groups)?)))
            .collect();
        Self { positions }
    }

    /// Ids of the nodes inside the radius ring of a socket. The socket itself, masteries, and
    /// nodes without a position are never inside a radius. Sockets inside a cluster jewel have
    /// no radius (upstream builds no node list for them).
    pub(super) fn nodes_in_radius(
        &self,
        tree: &PassiveTreeData,
        socket: u32,
        label: &str,
    ) -> HashSet<u32> {
        let (Some(&(sx, sy)), Some((inner, outer))) =
            (self.positions.get(&socket), ring_for_label(label))
        else {
            return HashSet::new();
        };
        if is_child_expansion_socket(socket) {
            return HashSet::new();
        }
        tree.nodes
            .iter()
            .filter(|node| node.id != socket && node.kind != NodeKind::Mastery)
            .filter(|node| {
                self.positions.get(&node.id).is_some_and(|&(x, y)| {
                    let dist_squared = (x - sx).powi(2) + (y - sy).powi(2);
                    inner * inner <= dist_squared && dist_squared <= outer * outer
                })
            })
            .map(|node| node.id)
            .collect()
    }
}

fn position(node: &TreeNode, groups: &HashMap<u32, &TreeGroup>) -> Option<(f64, f64)> {
    let group = groups.get(&node.group_id?)?;
    let orbit = usize::try_from(node.orbit?).ok()?;
    let angle = orbit_angle(orbit, node.orbit_index?)?;
    let radius = *ORBIT_RADII.get(orbit)?;
    Some((
        group.x + angle.sin() * radius,
        group.y - angle.cos() * radius,
    ))
}
