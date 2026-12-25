//! Normalizes declared edges into the directed graph used by the bundle.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::super::{NodeKind, TreeNode};

#[derive(Default)]
pub(super) struct Graph {
    nodes: BTreeMap<u32, TreeNode>,
    proxies: BTreeSet<u32>,
}

impl Graph {
    pub(super) fn insert(&mut self, mut node: TreeNode, proxy: bool) {
        if proxy {
            self.proxies.insert(node.id);
            node.group_id = None;
        }
        self.nodes.insert(node.id, node);
    }

    fn links(&self) -> BTreeSet<(u32, u32)> {
        self.nodes
            .values()
            .flat_map(|node| {
                node.out_edges
                    .iter()
                    .map(|&to| (node.id, to))
                    .chain(node.in_edges.iter().map(|&from| (from, node.id)))
            })
            .filter(|&(from, to)| from != to && self.contains(from) && self.contains(to))
            .collect()
    }

    fn contains(&self, id: u32) -> bool {
        self.nodes.contains_key(&id) && !self.proxies.contains(&id)
    }

    pub(super) fn finish(mut self) -> Vec<TreeNode> {
        let links = self.links();
        for node in self.nodes.values_mut() {
            node.out_edges.clear();
            node.in_edges.clear();
        }
        for (from, to) in links {
            if let Some(node) = self.nodes.get_mut(&from) {
                node.out_edges.push(to);
            }
            if let Some(node) = self.nodes.get_mut(&to) {
                node.in_edges.push(from);
            }
        }
        for node in self.nodes.values_mut() {
            node.connection_orbits
                .retain(|id, _| node.out_edges.binary_search(id).is_ok());
        }
        self.nodes.into_values().collect()
    }
}

pub(super) const fn node(id: u32, name: String, kind: NodeKind) -> TreeNode {
    TreeNode {
        id,
        name,
        kind,
        ascendancy_name: None,
        class_start_index: None,
        group_id: None,
        orbit: None,
        orbit_index: None,
        out_edges: Vec::new(),
        in_edges: Vec::new(),
        connection_orbits: BTreeMap::new(),
        stats: Vec::new(),
        grant_passive_points: 0,
        mastery_effect_ids: Vec::new(),
        multiple_choice: false,
        multiple_choice_option: false,
        contain_jewel_socket: false,
        options: BTreeMap::new(),
        variants: Vec::new(),
        variant_requirement: None,
        recipe: Vec::new(),
        icon: None,
        inactive_icon: None,
        active_icon: None,
        active_effect_image: None,
        node_overlay: None,
        replacement_overlays: BTreeMap::new(),
        connection_art: None,
        reminder_text: Vec::new(),
        flavor_text: Vec::new(),
        unlock_nodes: Vec::new(),
        unlock_ascendancy: None,
        string_id: None,
        free_allocate: false,
        quest_reward: false,
        quest_flag: false,
        apply_to_armour: false,
        only_weapon_set: false,
        hide_connection: false,
    }
}

pub(super) fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.is_empty())
}

pub(super) fn parse_id(text: &str) -> Result<u32, String> {
    text.parse()
        .map_err(|err| format!("invalid passive id {text:?}: {err}"))
}

pub(super) fn parse_ids(ids: &[String]) -> Result<Vec<u32>, String> {
    ids.iter()
        .filter(|id| id.as_str() != "root")
        .map(|id| parse_id(id))
        .collect()
}

pub(super) fn set_placement(
    node: &mut TreeNode,
    group: Option<u32>,
    orbit: Option<u32>,
    orbit_index: Option<u32>,
    out_ids: &[String],
    in_ids: &[String],
) -> Result<(), String> {
    node.group_id = group;
    node.orbit = orbit;
    node.orbit_index = orbit_index;
    node.out_edges = parse_ids(out_ids)?;
    node.in_edges = parse_ids(in_ids)?;
    Ok(())
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
pub(super) enum Flag {
    #[default]
    Off,
    On,
}

impl From<bool> for Flag {
    fn from(value: bool) -> Self {
        if value { Self::On } else { Self::Off }
    }
}

impl Flag {
    pub(super) const fn enabled(self) -> bool {
        matches!(self, Self::On)
    }
}
