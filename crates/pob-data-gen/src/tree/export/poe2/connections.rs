//! Signed connection orbits and the unlock conditions on the passive graph.

use std::collections::BTreeMap;

use super::super::super::VariantRequirement;
use super::node_id;
use super::source::{Edge, Node, SourceTree};

pub(super) struct Connections {
    pub out: Vec<u32>,
    pub orbits: BTreeMap<u32, i32>,
}

pub(super) fn connections(source: &SourceTree, node: &Node) -> Result<Connections, String> {
    let by_target: BTreeMap<_, _> = node
        .connections
        .iter()
        .map(|edge| (edge.to.as_str(), edge))
        .collect();
    let mut out = Vec::new();
    let mut orbits = BTreeMap::new();
    for target in &node.out {
        if source.nodes.contains_key(target) && source.node(target).is_none() {
            continue;
        }
        let id = node_id(target)?;
        out.push(id);
        if let Some(edge) = by_target.get(target.as_str())
            && let Some(orbit) = edge.orbit
        {
            orbits.insert(id, signed_orbit(source, node, edge, orbit)?);
        }
    }
    Ok(Connections { out, orbits })
}

fn signed_orbit(source: &SourceTree, node: &Node, edge: &Edge, orbit: i32) -> Result<i32, String> {
    if orbit == 0 && edge.orbit_x.is_none() && edge.orbit_y.is_none() {
        return Ok(i32::MAX);
    }
    let target = source
        .node(&edge.to)
        .ok_or_else(|| format!("missing connection target {}", edge.to))?;
    let x = edge
        .orbit_x
        .ok_or_else(|| format!("missing orbit X for connection to {}", edge.to))?;
    let y = edge
        .orbit_y
        .ok_or_else(|| format!("missing orbit Y for connection to {}", edge.to))?;
    let cross = (node.x - x) * (target.y - y) - (node.y - y) * (target.x - x);
    let magnitude = orbit
        .checked_add(1)
        .ok_or_else(|| format!("invalid connection orbit {orbit}"))?;
    Ok(if cross > 0.0 { -magnitude } else { magnitude })
}

pub(super) fn unlock_nodes(
    source: &SourceTree,
    node: &Node,
    requirement: Option<VariantRequirement>,
) -> Vec<u32> {
    node.unlock_constraint
        .iter()
        .flat_map(|constraint| &constraint.nodes)
        .copied()
        .filter(|&id| {
            requirement.and_then(|required| required.effect_id) != Some(id)
                && source.node(&id.to_string()).is_some()
        })
        .collect()
}
