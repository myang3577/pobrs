//! Tree node indexing, stat-line parsing, and item anoints (`Allocates <Notable>`).

use std::collections::{HashMap, HashSet};

use pob_core::mod_db::{Mod, ModDB, ModStore};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::super::gear::{SlotItem, active_item_lines};
use super::strip_prefix_ci;
use crate::item::ParsedItem;
use crate::mod_parser::{ModParser, parse_stats_strings};

pub(super) struct NodeIndex<'a> {
    pub(super) regular: HashMap<String, &'a TreeNode>,
    pub(super) ascendancy: HashMap<String, &'a TreeNode>,
}

pub(super) fn index_tree_nodes(tree: &PassiveTreeData) -> NodeIndex<'_> {
    let mut regular: HashMap<String, &TreeNode> = HashMap::new();
    let mut ascendancy: HashMap<String, &TreeNode> = HashMap::new();
    for node in &tree.nodes {
        if !matches!(node.kind, NodeKind::Notable | NodeKind::Keystone) {
            continue;
        }
        let key = node.name.to_ascii_lowercase();
        if node.ascendancy_name.is_some() {
            ascendancy.entry(key).or_insert(node);
        } else if node.group_id.is_some() || !regular.contains_key(&key) {
            regular.insert(key, node);
        }
    }
    NodeIndex {
        regular,
        ascendancy,
    }
}

pub(super) fn add_node_stats(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    source: &str,
    stats: &[String],
    scale: f64,
) {
    let mods = parse_stats_strings(parser, stats, source);
    db.scale_add_list(&mods, scale);
}

pub(super) fn apply_anoints(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    alloc_nodes: &HashSet<u32>,
    nodes: &NodeIndex<'_>,
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let mut applied: HashSet<u32> = alloc_nodes.clone();
    let mut flesh: HashSet<String> = HashSet::new();
    let mut flame: HashSet<String> = HashSet::new();
    for (_, parsed, _) in entries {
        for line in active_item_lines(parsed) {
            let Some(rest) = strip_prefix_ci(line.trim(), "Allocates ") else {
                continue;
            };
            let rest_lower = rest.to_ascii_lowercase();
            if let Some(name) =
                rest_lower.strip_suffix(" if you have the matching modifier on forbidden flesh")
            {
                flesh.insert(name.trim().to_owned());
            } else if let Some(name) =
                rest_lower.strip_suffix(" if you have the matching modifier on forbidden flame")
            {
                flame.insert(name.trim().to_owned());
            } else if !rest_lower.contains(" if you have ")
                && let Some(node) = nodes
                    .regular
                    .get(&rest_lower)
                    .or_else(|| nodes.ascendancy.get(&rest_lower))
                && applied.insert(node.id)
            {
                // Upstream adds anointed nodes to the allocated nodes, so they read as tree mods.
                add_node_stats(db, parser, &format!("Tree:{}", node.name), &node.stats, 1.0);
            }
        }
    }
    for name in flesh.intersection(&flame) {
        if let Some(node) = nodes.ascendancy.get(name)
            && applied.insert(node.id)
        {
            add_node_stats(db, parser, &format!("Tree:{}", node.name), &node.stats, 1.0);
        }
    }
}
