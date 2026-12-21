//! The passive skill graph format (`.psg`, version 3), which places the nodes of a `PoE` 2
//! passive tree. A file holds a header, the root nodes, and groups of nodes. Each node lists its
//! orbit, its slot on the orbit, and its connections. The `PassiveSkills` table holds the rest of
//! each node, keyed by `PassiveSkillNodeId`.

use crate::error::Error;
use crate::reader::Reader;

const VERSION: u8 = 3;
/// The bytes of a root: a node ID and a `u32` that the format does not explain.
const ROOT_LEN: usize = 8;
/// The fewest bytes of a group: its position, two flags, the proxy byte, and the node count.
const GROUP_LEN: usize = 21;
/// The fewest bytes of a node: its ID, orbit, slot, and connection count.
const NODE_LEN: usize = 16;
/// The bytes of a connection: the other node and the orbit.
const CONNECTION_LEN: usize = 8;

/// A parsed passive skill graph.
#[derive(Debug, Clone, PartialEq)]
pub struct PassiveGraph {
    /// The graph type: `0` for a character tree, `1` for the Atlas tree.
    pub graph_type: u8,
    /// The node slots of each orbit.
    pub skills_per_orbit: Vec<u8>,
    /// The root node IDs, in file order.
    pub roots: Vec<u32>,
    /// The node groups, in file order.
    pub groups: Vec<GraphGroup>,
}

/// A positioned group of nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphGroup {
    /// World-space X coordinate.
    pub x: f32,
    /// World-space Y coordinate.
    pub y: f32,
    /// Whether the group is a proxy group.
    pub is_proxy: bool,
    /// The nodes of the group, in file order.
    pub nodes: Vec<GraphNode>,
}

/// A node of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNode {
    /// The node ID (`PassiveSkills.PassiveSkillNodeId`).
    pub id: u32,
    /// The orbit around the group center.
    pub orbit: u32,
    /// The slot on the orbit.
    pub orbit_index: u32,
    /// The connections from this node, in file order.
    pub connections: Vec<GraphConnection>,
}

/// A connection from one node to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphConnection {
    /// The ID of the other node.
    pub to: u32,
    /// The arc of the connection: `0` for the default, a signed orbit for an arc of that orbit's
    /// radius, or `i32::MAX` for a straight line.
    pub orbit: i32,
}

impl PassiveGraph {
    /// Parses a version 3 `.psg` file.
    ///
    /// # Errors
    ///
    /// Returns an error if the version is not 3, a count is past the end of the data, or bytes
    /// follow the last group.
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(data);
        let [version, graph_type, orbit_count] = reader.array()?;
        if version != VERSION {
            return Err(Error::format(format!(
                "passive skill graph version {version} is not {VERSION}"
            )));
        }
        let skills_per_orbit = reader.bytes(usize::from(orbit_count))?.to_vec();
        let root_count = reader.count(ROOT_LEN)?;
        let mut roots = Vec::with_capacity(root_count);
        for _ in 0..root_count {
            roots.push(reader.u32()?);
            reader.u32()?;
        }
        let group_count = reader.count(GROUP_LEN)?;
        let mut groups = Vec::with_capacity(group_count);
        for _ in 0..group_count {
            groups.push(read_group(&mut reader)?);
        }
        if reader.remaining() != 0 {
            return Err(Error::format(format!(
                "{} bytes follow the last passive skill graph group",
                reader.remaining()
            )));
        }
        Ok(Self {
            graph_type,
            skills_per_orbit,
            roots,
            groups,
        })
    }
}

fn read_group(reader: &mut Reader<'_>) -> Result<GraphGroup, Error> {
    let x = f32::from_le_bytes(reader.array()?);
    let y = f32::from_le_bytes(reader.array()?);
    if !x.is_finite() || !y.is_finite() {
        return Err(Error::format(
            "passive skill graph group has non-finite coordinate",
        ));
    }
    reader.u32()?;
    reader.u32()?;
    let [is_proxy] = reader.array()?;
    let node_count = reader.count(NODE_LEN)?;
    let mut nodes = Vec::with_capacity(node_count);
    for _ in 0..node_count {
        let id = reader.u32()?;
        let orbit = reader.u32()?;
        let orbit_index = reader.u32()?;
        let connection_count = reader.count(CONNECTION_LEN)?;
        let mut connections = Vec::with_capacity(connection_count);
        for _ in 0..connection_count {
            connections.push(GraphConnection {
                to: reader.u32()?,
                orbit: i32::from_le_bytes(reader.array()?),
            });
        }
        nodes.push(GraphNode {
            id,
            orbit,
            orbit_index,
            connections,
        });
    }
    Ok(GraphGroup {
        x,
        y,
        is_proxy: is_proxy != 0,
        nodes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph_bytes(trailing: &[u8]) -> Vec<u8> {
        let mut data = vec![VERSION, 1, 2, 1, 12];
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&[7, 0, 0, 0, 0, 0, 0, 0]);
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&1.5f32.to_le_bytes());
        data.extend_from_slice(&(-2.0f32).to_le_bytes());
        data.extend_from_slice(&[0; 8]);
        data.push(0);
        data.extend_from_slice(&2u32.to_le_bytes());
        for (id, orbit, index, link) in [(7u32, 0u32, 0u32, Some((9u32, -3i32))), (9, 1, 4, None)] {
            for value in [id, orbit, index, u32::from(link.is_some())] {
                data.extend_from_slice(&value.to_le_bytes());
            }
            if let Some((to, arc)) = link {
                data.extend_from_slice(&to.to_le_bytes());
                data.extend_from_slice(&arc.to_le_bytes());
            }
        }
        data.extend_from_slice(trailing);
        data
    }

    #[test]
    fn parses_roots_groups_nodes_and_signed_connection_orbits() -> Result<(), Error> {
        let graph = PassiveGraph::parse(&graph_bytes(&[]))?;
        assert_eq!(graph.graph_type, 1);
        assert_eq!(graph.skills_per_orbit, [1, 12]);
        assert_eq!(graph.roots, [7]);
        let [group] = graph.groups.as_slice() else {
            return Err(Error::format("expected one group"));
        };
        assert_eq!((group.x, group.y, group.is_proxy), (1.5, -2.0, false));
        assert_eq!(group.nodes.len(), 2);
        assert_eq!(
            group.nodes[0].connections,
            [GraphConnection { to: 9, orbit: -3 }]
        );
        assert_eq!((group.nodes[1].orbit, group.nodes[1].orbit_index), (1, 4));
        Ok(())
    }

    #[test]
    fn rejects_other_versions_trailing_bytes_and_short_data() {
        let mut other_version = graph_bytes(&[]);
        other_version[0] = 2;
        assert!(PassiveGraph::parse(&other_version).is_err());
        assert!(PassiveGraph::parse(&graph_bytes(&[0])).is_err());
        let full = graph_bytes(&[]);
        assert!(PassiveGraph::parse(&full[..full.len() - 1]).is_err());
    }
}
