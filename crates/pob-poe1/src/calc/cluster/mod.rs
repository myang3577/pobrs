//! `PoE` 1 cluster jewel subgraphs (`nodeId >= 65536`) and item anoints (`Allocates <Notable>`).
//!
//! Matches `Modules/CalcSetup.lua`, `Classes/PassiveSpec.lua:BuildSubgraph`, and
//! `Modules/ItemTools.lua:getClusterJewelNotableIndices`.

mod data;
mod sockets;

use std::collections::{HashMap, HashSet};

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::{Mod, ModDB, ModStore, ModValue};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use self::data::{CLUSTER_KEYSTONES, notable_sort_order};
use self::sockets::{ExpansionSocket, child_socket, expansion_socket};
use super::gear::{SlotItem, active_item_lines};
use super::modlib::scale_value;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

#[derive(Debug, Clone, Copy)]
struct ClusterLayout {
    size_index: u32,
    small_indices: &'static [u32],
    notable_indices: &'static [u32],
    socket_indices: &'static [u32],
}

const SMALL_LAYOUT: ClusterLayout = ClusterLayout {
    size_index: 0,
    small_indices: &[0, 4, 2],
    notable_indices: &[4],
    socket_indices: &[4],
};

const MEDIUM_LAYOUT: ClusterLayout = ClusterLayout {
    size_index: 1,
    small_indices: &[0, 6, 8, 4, 10, 2],
    notable_indices: &[6, 10, 2, 0],
    socket_indices: &[6],
};

const LARGE_LAYOUT: ClusterLayout = ClusterLayout {
    size_index: 2,
    small_indices: &[0, 4, 6, 8, 10, 2, 7, 5, 9, 3, 11, 1],
    notable_indices: &[6, 4, 8, 10, 2],
    socket_indices: &[4, 8, 6],
};

#[derive(Debug)]
struct ClusterSpec {
    layout: &'static ClusterLayout,
    node_count: Option<u32>,
    socket_count: u32,
    socket_override: Option<u32>,
    nothingness_count: u32,
    inc_effect: f64,
    keystone: Option<String>,
    notables: Vec<String>,
    small_stats: Vec<String>,
    added_mods: Vec<String>,
}

impl ClusterSpec {
    fn new(layout: &'static ClusterLayout) -> Self {
        Self {
            layout,
            node_count: None,
            socket_count: 0,
            socket_override: None,
            nothingness_count: 0,
            inc_effect: 0.0,
            keystone: None,
            notables: Vec::new(),
            small_stats: Vec::new(),
            added_mods: Vec::new(),
        }
    }
}

/// Returns `true` when `item` is a Small, Medium, or Large Cluster Jewel.
pub(in crate::calc) fn is_cluster_jewel(item: &ParsedItem) -> bool {
    layout_for_item(item).is_some()
}

/// Returns `true` when `raw` is a cluster jewel structural/subgraph descriptor line rather than a
/// direct character modifier.
pub(in crate::calc) fn is_descriptor_line(raw: &str) -> bool {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let mut dummy = ClusterSpec::new(&SMALL_LAYOUT);
    parse_cluster_line(trimmed, &lower, &mut dummy)
}

fn layout_for_item(item: &ParsedItem) -> Option<&'static ClusterLayout> {
    match item.base_name.as_deref()? {
        "Small Cluster Jewel" => Some(&SMALL_LAYOUT),
        "Medium Cluster Jewel" => Some(&MEDIUM_LAYOUT),
        "Large Cluster Jewel" => Some(&LARGE_LAYOUT),
        _ => None,
    }
}

fn parse_prefix_u32(lower: &str, prefix: &str, suffixes: &[&str]) -> Option<u32> {
    let rest = lower.strip_prefix(prefix)?;
    for suffix in suffixes {
        if let Some(num) = rest.strip_suffix(suffix)
            && let Ok(val) = num.trim().parse::<u32>()
        {
            return Some(val);
        }
    }
    None
}

fn parse_cluster_spec(item: &ParsedItem) -> Option<ClusterSpec> {
    let mut spec = ClusterSpec::new(layout_for_item(item)?);
    for line in active_item_lines(item) {
        let lower = line.trim().to_ascii_lowercase();
        parse_cluster_line(line.trim(), &lower, &mut spec);
    }
    Some(spec)
}

fn parse_cluster_counts(lower: &str, spec: &mut ClusterSpec) -> bool {
    if let Some(n) = parse_prefix_u32(lower, "adds ", &[" passive skills", " passive skill"]) {
        spec.node_count = Some(n);
    } else if lower == "1 added passive skill is a jewel socket" {
        spec.socket_count = 1;
    } else if let Some(n) =
        parse_prefix_u32(lower, "", &[" added passive skills are jewel sockets"])
    {
        spec.socket_count = n;
    } else if let Some(n) = parse_prefix_u32(lower, "adds ", &[" jewel socket passive skills"]) {
        spec.socket_override = Some(n);
    } else if let Some(n) = parse_prefix_u32(
        lower,
        "adds ",
        &[
            " small passive skills which grant nothing",
            " small passive skill which grant nothing",
            " small passive skills which grants nothing",
            " small passive skill which grants nothing",
        ],
    ) {
        spec.nothingness_count = n;
    } else if let Some(rest) = lower.strip_prefix("added small passive skills have ")
        && let Some(num) = rest.strip_suffix("% increased effect")
        && let Ok(pct) = num.trim().parse::<f64>()
    {
        spec.inc_effect += pct;
    } else {
        return false;
    }
    true
}

fn parse_cluster_line(raw: &str, lower: &str, spec: &mut ClusterSpec) -> bool {
    if parse_cluster_counts(lower, spec) {
        return true;
    }
    if lower == "added small passive skills grant nothing" {
        return true;
    }
    if let Some(stat) = strip_prefix_ci(raw, "Added Small Passive Skills grant: ") {
        if !stat.eq_ignore_ascii_case("nothing") {
            spec.small_stats.push(stat.to_owned());
        }
        return true;
    }
    if let Some(stat) = strip_prefix_ci(raw, "Added Small Passive Skills also grant: ") {
        spec.added_mods.push(stat.to_owned());
        return true;
    }
    if let Some(name) = strip_prefix_ci(raw, "1 Added Passive Skill is ") {
        if !name.eq_ignore_ascii_case("a Jewel Socket") {
            spec.notables.push(name.to_owned());
        }
        return true;
    }
    if let Some(ks) = strip_prefix_ci(raw, "Adds ")
        && CLUSTER_KEYSTONES.contains(&ks.to_ascii_lowercase().as_str())
    {
        spec.keystone = Some(ks.to_owned());
        return true;
    }
    false
}

fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(text[prefix.len()..].trim())
    } else {
        None
    }
}

fn index_tree_nodes(tree: &PassiveTreeData) -> HashMap<String, &TreeNode> {
    let mut map = HashMap::new();
    for node in &tree.nodes {
        if matches!(node.kind, NodeKind::Notable | NodeKind::Keystone) {
            map.entry(node.name.to_ascii_lowercase()).or_insert(node);
        }
    }
    map
}

fn remap_medium_notable(idx: u32, socket_count: u32, node_count: u32, notable_count: usize) -> u32 {
    if socket_count == 0 && notable_count == 2 {
        return match idx {
            6 => 4,
            10 => 8,
            _ => idx,
        };
    }
    if node_count == 4 {
        return match idx {
            10 => 9,
            2 => 3,
            _ => idx,
        };
    }
    idx
}

fn notable_indices(
    layout: &ClusterLayout,
    socket_count: u32,
    node_count: u32,
    notable_count: usize,
    sockets: &HashSet<u32>,
) -> Vec<u32> {
    let mut out = Vec::with_capacity(notable_count);
    for &raw_idx in layout.notable_indices {
        if out.len() == notable_count {
            break;
        }
        let idx = if layout.size_index == 1 {
            remap_medium_notable(raw_idx, socket_count, node_count, notable_count)
        } else {
            raw_idx
        };
        if !sockets.contains(&idx) {
            out.push(idx);
        }
    }
    out.sort_unstable();
    out
}

fn remap_medium_small(idx: u32, node_count: u32) -> u32 {
    if node_count == 5 && idx == 4 {
        return 3;
    }
    if node_count == 4 {
        return match idx {
            8 => 9,
            4 => 3,
            _ => idx,
        };
    }
    idx
}

fn small_indices(
    layout: &ClusterLayout,
    node_count: u32,
    small_count: usize,
    occupied: &HashSet<u32>,
) -> Vec<u32> {
    let mut out = Vec::with_capacity(small_count);
    for &raw_idx in layout.small_indices {
        if out.len() == small_count {
            break;
        }
        let idx = if layout.size_index == 1 {
            remap_medium_small(raw_idx, node_count)
        } else {
            raw_idx
        };
        if !occupied.contains(&idx) {
            out.push(idx);
        }
    }
    out
}

fn add_node_stats(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    source: &str,
    stats: &[String],
    scale: f64,
) {
    for stat in stats {
        for mut m in parser.parse(stat).with_source(source).mods {
            if (scale - 1.0).abs() > f64::EPSILON
                && let ModValue::Number(val) = m.value
            {
                m.value = ModValue::Number(scale_value(val, scale));
            }
            db.add_mod(m);
        }
    }
}

struct SubgraphCtx<'a> {
    alloc_nodes: &'a HashSet<u32>,
    clusters: &'a HashMap<u32, ClusterSpec>,
    named_nodes: &'a HashMap<String, &'a TreeNode>,
}

fn collect_cluster_sockets(
    layout: &ClusterLayout,
    socket_count: u32,
    socket_id: u32,
) -> (HashSet<u32>, Vec<ExpansionSocket>) {
    let mut socket_set = HashSet::new();
    let mut children = Vec::new();
    if layout.size_index == 2 && socket_count == 1 {
        socket_set.insert(6);
        children.extend(child_socket(socket_id, 1));
        return (socket_set, children);
    }
    let get_jewels = [0, 2, 1];
    let limit = (socket_count as usize).min(layout.socket_indices.len());
    for (i, &idx) in layout.socket_indices.iter().take(limit).enumerate() {
        socket_set.insert(idx);
        children.extend(child_socket(socket_id, get_jewels[i]));
    }
    (socket_set, children)
}

fn apply_cluster_notables(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    ctx: &SubgraphCtx<'_>,
    subgraph_id: u32,
    notables: &[String],
    n_indices: &[u32],
) {
    for (name, node_idx) in notables.iter().zip(n_indices) {
        let node_id = subgraph_id | *node_idx;
        if ctx.alloc_nodes.contains(&node_id)
            && let Some(node) = ctx.named_nodes.get(&name.to_ascii_lowercase())
        {
            add_node_stats(
                db,
                parser,
                &format!("Tree:Cluster:{node_id}"),
                &node.stats,
                1.0,
            );
        }
    }
}

fn apply_subgraph(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    ctx: &SubgraphCtx<'_>,
    socket_id: u32,
    exp: ExpansionSocket,
    base_id: u32,
) {
    let Some(cluster) = ctx.clusters.get(&socket_id) else {
        return;
    };
    let id_with_exp = base_id
        | match exp.size {
            2 => exp.index << 6,
            1 => exp.index << 9,
            _ => 0,
        };
    let subgraph_id = id_with_exp | (cluster.layout.size_index << 4);
    if let Some(keystone) = &cluster.keystone {
        if ctx.alloc_nodes.contains(&subgraph_id)
            && let Some(node) = ctx.named_nodes.get(&keystone.to_ascii_lowercase())
        {
            add_node_stats(
                db,
                parser,
                &format!("Tree:Cluster:{subgraph_id}"),
                &node.stats,
                1.0,
            );
        }
        return;
    }

    let mut notables = cluster.notables.clone();
    notables.sort_by_key(|n| notable_sort_order(&n.to_ascii_lowercase()));
    let sc = cluster.socket_override.unwrap_or(cluster.socket_count);
    let notable_u32 = u32::try_from(notables.len()).unwrap_or(u32::MAX);
    let nc = cluster
        .node_count
        .unwrap_or(sc + notable_u32 + cluster.nothingness_count);
    let small_count = (nc as usize).saturating_sub(sc as usize + notables.len());

    let (socket_set, children) = collect_cluster_sockets(cluster.layout, sc, socket_id);
    let n_indices = notable_indices(cluster.layout, sc, nc, notables.len(), &socket_set);
    let mut occupied = socket_set;
    occupied.extend(&n_indices);
    apply_cluster_notables(db, parser, ctx, subgraph_id, &notables, &n_indices);

    let s_indices = small_indices(cluster.layout, nc, small_count, &occupied);
    let small_scale = (1.0 + cluster.inc_effect / 100.0).max(0.0);
    let mut small_lines = cluster.small_stats.clone();
    small_lines.extend(cluster.added_mods.iter().cloned());
    for node_idx in s_indices {
        let node_id = subgraph_id | node_idx;
        if ctx.alloc_nodes.contains(&node_id) {
            add_node_stats(
                db,
                parser,
                &format!("Tree:Cluster:{node_id}"),
                &small_lines,
                small_scale,
            );
        }
    }

    for child in children {
        if ctx.alloc_nodes.contains(&child.id) {
            apply_subgraph(db, parser, ctx, child.id, child, id_with_exp);
        }
    }
}

/// Applies cluster jewel subgraph nodes (`node_id >= 65536`) and item anoints
/// (`Allocates <Notable>`).
pub(super) fn apply(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let alloc_nodes: HashSet<u32> = spec.nodes.iter().copied().collect();
    let named_nodes = index_tree_nodes(tree);

    let mut clusters = HashMap::new();
    for (slot, parsed, _) in entries {
        if let Some(sock_str) = slot.slot.strip_prefix("Jewel ")
            && let Ok(socket_id) = sock_str.parse::<u32>()
            && let Some(c_spec) = parse_cluster_spec(parsed)
        {
            clusters.insert(socket_id, c_spec);
        }
    }
    if !clusters.is_empty() {
        let ctx = SubgraphCtx {
            alloc_nodes: &alloc_nodes,
            clusters: &clusters,
            named_nodes: &named_nodes,
        };
        for &socket_id in clusters.keys() {
            if let Some(exp) = expansion_socket(socket_id)
                && exp.size == 2
                && alloc_nodes.contains(&socket_id)
            {
                apply_subgraph(db, parser, &ctx, socket_id, exp, 0x10000);
            }
        }
    }

    apply_anoints(db, parser, &alloc_nodes, &named_nodes, entries);
}

fn apply_anoints(
    db: &mut ModDB<'static>,
    parser: &mut ModParser,
    alloc_nodes: &HashSet<u32>,
    named_nodes: &HashMap<String, &TreeNode>,
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let mut applied: HashSet<String> = HashSet::new();
    let mut flesh: HashSet<String> = HashSet::new();
    let mut flame: HashSet<String> = HashSet::new();
    for (slot, parsed, _) in entries {
        let source = format!("Anoint:{}", slot.slot);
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
                && applied.insert(rest_lower.clone())
                && let Some(node) = named_nodes.get(&rest_lower)
                && !alloc_nodes.contains(&node.id)
            {
                add_node_stats(db, parser, &source, &node.stats, 1.0);
            }
        }
    }
    for name in flesh.intersection(&flame) {
        if applied.insert(name.clone())
            && let Some(node) = named_nodes.get(name)
            && !alloc_nodes.contains(&node.id)
        {
            add_node_stats(db, parser, "ForbiddenFleshFlame", &node.stats, 1.0);
        }
    }
}
