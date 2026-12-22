//! Node IDs of cluster jewel passives in specs that upstream saved before cluster hash format 2
//! (`PassiveSpec.lua` `BeginLegacyClusterHashConversion` to `EndLegacyClusterHashConversion`).
//!
//! Version 1 placed a cluster jewel that is smaller than its socket in the group of a smaller
//! socket, and positioned the passives from the orbit index of the proxy node. The IDs of its
//! child sockets and passives can differ from the current IDs.

use std::collections::{BTreeMap, HashMap};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::PassiveTreeData;

use super::sockets::{EXPANSION_SOCKETS, ExpansionSocket, orbit_offset};
use super::{CLUSTER_BASES, ClusterSpec, cluster_specs, place, subgraph_ids};
use crate::calc::gear;
use crate::item::{ItemBase, ItemBases};
use crate::mod_parser::ModParser;

/// Passives on each orbit of a group (`tree.skillsPerOrbit`).
const SKILLS_PER_ORBIT: [u32; 7] = [1, 6, 16, 16, 40, 72, 72];

/// Returns the map from version 1 node IDs to current node IDs of the cluster jewels of `spec`
/// (`legacyClusterNodeMap`). An ID that does not change is not in the map.
#[must_use]
pub fn legacy_cluster_node_map(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    parser: &ModParser,
) -> BTreeMap<u32, u32> {
    let mut options = ItemBases::default();
    for &(name, _) in CLUSTER_BASES {
        options.insert(ItemBase {
            name: name.to_owned(),
            item_type: "Jewel".to_owned(),
            ..ItemBase::default()
        });
    }
    // Upstream builds the subgraphs without the jewel limits.
    let jewels = gear::socketed_jewels(doc, spec, &options, parser, true);
    let mut conversion = Conversion {
        tree,
        clusters: cluster_specs(jewels, parser),
        allocated: spec.nodes.clone(),
        map: BTreeMap::new(),
        reverse: HashMap::new(),
    };
    for &socket in EXPANSION_SOCKETS.iter().filter(|socket| socket.size == 2) {
        if conversion.allocated.contains(&socket.id) {
            conversion.mount(socket, 0x10000);
        }
    }
    conversion.map
}

struct Conversion<'a> {
    tree: &'a PassiveTreeData,
    clusters: HashMap<u32, ClusterSpec>,
    allocated: Vec<u32>,
    map: BTreeMap<u32, u32>,
    reverse: HashMap<u32, u32>,
}

impl Conversion<'_> {
    /// `RegisterLegacyClusterNodeMap`.
    fn register(&mut self, legacy: u32, current: u32) {
        self.map.insert(legacy, current);
        self.reverse.insert(current, legacy);
    }

    /// The cluster jewel in a socket, also when the spec has it in the version 1 socket
    /// (`GetSocketedJewel`).
    fn cluster(&self, socket: u32) -> Option<&ClusterSpec> {
        self.clusters.get(&socket).or_else(|| {
            let legacy = self.reverse.get(&socket)?;
            self.clusters.get(legacy)
        })
    }

    /// `BuildSubgraph` with the version 1 mappings.
    fn mount(&mut self, socket: ExpansionSocket, base_id: u32) {
        let Some(cluster) = self.cluster(socket.id) else {
            return;
        };
        if cluster.layout.size_index > socket.size || cluster.keystone.is_some() {
            return;
        }
        let layout = cluster.layout;
        let (id_with_exp, subgraph_id) = subgraph_ids(cluster, socket, base_id);
        let placed = place(cluster, socket.id);
        let Some(group) = self.proxy_group(socket.proxy) else {
            return;
        };
        let legacy_group = self.legacy_proxy_group(group, socket.size, layout.size_index);
        let mut indices: BTreeMap<u32, u32> = BTreeMap::new();
        let mut children = Vec::new();
        for &(index, child) in &placed.sockets {
            let Some(child) = child else {
                continue;
            };
            indices.insert(index, child.id);
            children.push(child);
            if let Some(legacy) = self.find_socket(legacy_group, child.index) {
                self.register(legacy.id, child.id);
            }
        }
        for &index in placed.notable_indices.iter().chain(&placed.small_indices) {
            indices.insert(index, subgraph_id | index);
        }
        if let Some(offset) = orbit_offset(socket.proxy, layout.size_index as usize) {
            self.map_orbits(
                &indices,
                socket.proxy,
                offset,
                layout.size_index,
                layout.total_indices,
            );
        }
        for child in children {
            if self.allocated.contains(&child.id) {
                self.mount(child, id_with_exp);
            }
        }
    }

    /// `BuildLegacyClusterOrbitMappings`: the version 1 ID at each position maps to the current
    /// ID at the same position.
    fn map_orbits(
        &mut self,
        indices: &BTreeMap<u32, u32>,
        proxy: u32,
        offset: u32,
        size_index: u32,
        total: u32,
    ) {
        let Some(proxy) = self.tree.node(proxy) else {
            return;
        };
        let (Some(proxy_orbit), Some(proxy_index)) = (proxy.orbit, proxy.orbit_index) else {
            return;
        };
        let skills = orbit_skills(size_index + 1);
        let legacy_skills = orbit_skills(proxy_orbit);
        let legacy_start = translate(proxy_index, legacy_skills, total);
        let mut legacy_ids = BTreeMap::new();
        let mut current_ids = BTreeMap::new();
        for (&index, &id) in indices {
            let legacy = translate((index + legacy_start) % total, total, legacy_skills);
            legacy_ids.insert(legacy, id);
            let current = translate((index + offset) % total, total, skills);
            let current = translate(translate(current, skills, total), total, legacy_skills);
            current_ids.insert(current, id);
        }
        for (position, legacy) in legacy_ids {
            if let Some(&current) = current_ids.get(&position)
                && legacy != current
            {
                self.register(legacy, current);
            }
        }
    }

    fn proxy_group(&self, proxy: u32) -> Option<u32> {
        self.tree.node(proxy)?.group_id.or_else(|| {
            self.tree
                .groups
                .iter()
                .find(|group| group.nodes.contains(&proxy))
                .map(|group| group.id)
        })
    }

    /// `FindClusterSocket`: the expansion socket of `group` with the jewel index `index`.
    fn find_socket(&self, group: u32, index: u32) -> Option<ExpansionSocket> {
        let group = self.tree.groups.iter().find(|g| g.id == group)?;
        group.nodes.iter().find_map(|&id| {
            EXPANSION_SOCKETS
                .iter()
                .find(|socket| socket.id == id && socket.index == index)
                .copied()
        })
    }

    /// `BuildLegacyProxyGroup`: version 1 moved inwards while the jewel was smaller than the
    /// group.
    fn legacy_proxy_group(&self, group: u32, size: u32, size_index: u32) -> u32 {
        let (mut group, mut size) = (group, size);
        for _ in 0..4 {
            if size_index >= size {
                break;
            }
            let Some(socket) = self
                .find_socket(group, 1)
                .or_else(|| self.find_socket(group, 0))
            else {
                break;
            };
            let Some(next) = self.proxy_group(socket.proxy) else {
                break;
            };
            (group, size) = (next, socket.size);
        }
        group
    }
}

fn orbit_skills(orbit: u32) -> u32 {
    SKILLS_PER_ORBIT
        .get(orbit as usize)
        .copied()
        .unwrap_or(SKILLS_PER_ORBIT[0])
}

/// `TranslateClusterOrbitIndex`: converts an orbit index between orbits of `from` and `to`
/// positions.
fn translate(index: u32, from: u32, to: u32) -> u32 {
    let table: &[u32] = match (from, to) {
        _ if from == to => return index,
        (12, 16) => &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
        (16, 12) => &[0, 1, 1, 2, 3, 4, 4, 5, 6, 7, 7, 8, 9, 10, 10, 11],
        (6, 16) => &[0, 3, 5, 8, 11, 13],
        (16, 6) => &[0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5, 5, 5],
        _ => return index * to / from,
    };
    table.get(index as usize).copied().unwrap_or(index)
}
