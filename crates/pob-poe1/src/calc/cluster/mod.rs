//! `PoE` 1 cluster jewel subgraphs (`nodeId >= 65536`) and item anoints (`Allocates <Notable>`).
//!
//! Matches `Modules/CalcSetup.lua`, `Classes/PassiveSpec.lua:BuildSubgraph`, and
//! `Modules/ItemTools.lua:getClusterJewelNotableIndices`.

mod anoints;
mod graph;
mod layout;
mod legacy;
mod positions;
mod sockets;

use std::borrow::Borrow;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use pob_core::build_xml::TreeSpec;
use pob_core::item::card::CardNode;
use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::ClusterJewelDef;
use pob_data_gen::tree::{PassiveTreeData, TreeNode};

use self::anoints::{NodeIndex, add_node_stats, apply_anoints, index_tree_nodes};
pub(super) use self::anoints::{granted_nodes, granted_with_sources};
pub use self::graph::SubgraphLinks;
pub(super) use self::graph::{class_start_id, path_to_class_start, subgraph_links};
pub use self::layout::{ClusterNode, ClusterSubgraphs, cluster_subgraphs};
pub use self::legacy::legacy_cluster_node_map;
pub use self::positions::{ClusterNotablePosition, NotablePlace, cluster_notable_positions};
use self::sockets::{ExpansionSocket, child_socket, expansion_socket};
pub use self::sockets::{expansion_socket_max_size, is_child_expansion_socket};
use super::gear::active_item_lines;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// The ring of a cluster jewel size (`PassiveTreeExpansionJewels`).
#[derive(Debug, Clone, Default)]
struct ClusterLayout {
    size_index: u32,
    total_indices: u32,
    small_indices: Vec<u32>,
    notable_indices: Vec<u32>,
    socket_indices: Vec<u32>,
}

impl ClusterLayout {
    fn new(jewel: &ClusterJewelDef) -> Self {
        let indices = |list: &[u8]| list.iter().copied().map(u32::from).collect();
        Self {
            size_index: u32::from(jewel.size_index),
            total_indices: u32::from(jewel.total_indices),
            small_indices: indices(&jewel.small_indices),
            notable_indices: indices(&jewel.notable_indices),
            socket_indices: indices(&jewel.socket_indices),
        }
    }
}

#[derive(Debug)]
struct ClusterSpec {
    layout: ClusterLayout,
    node_count: Option<u32>,
    socket_count: u32,
    socket_override: Option<u32>,
    nothingness_count: u32,
    inc_effect: f64,
    keystone: Option<String>,
    /// The notables in item order, as the item card lists them.
    notables: Vec<String>,
    /// The notables in the order of `notableSortOrder`, as the ring places them. Unknown notables
    /// come last.
    ring_notables: Vec<String>,
    /// Whether a notable has no sort order in the game data.
    unknown_notable: bool,
    small_stats: Vec<String>,
    /// The name of the small passives (`ClusterJewels.lua` skill name).
    small_name: String,
    added_mods: Vec<String>,
}

impl ClusterSpec {
    fn new(layout: ClusterLayout) -> Self {
        Self {
            layout,
            node_count: None,
            socket_count: 0,
            socket_override: None,
            nothingness_count: 0,
            inc_effect: 0.0,
            keystone: None,
            notables: Vec::new(),
            ring_notables: Vec::new(),
            unknown_notable: false,
            small_stats: Vec::new(),
            small_name: String::new(),
            added_mods: Vec::new(),
        }
    }

    fn small_scale(&self) -> f64 {
        (1.0 + self.inc_effect / 100.0).max(0.0)
    }

    fn small_lines(&self) -> impl Iterator<Item = &String> {
        self.small_stats.iter().chain(&self.added_mods)
    }
}

/// Returns `true` when `item` is a cluster jewel of the game data.
pub(in crate::calc) fn is_cluster_jewel(item: &ParsedItem, parser: &ModParser) -> bool {
    jewel_of_item(item, parser).is_some()
}

/// The notables of the cluster jewel `item`, or else its keystone, with their stats in `tree`
/// (`ItemsTab.lua:4676-4698`). Empty for other items.
pub(in crate::calc) fn card_nodes(
    item: &ParsedItem,
    tree: &PassiveTreeData,
    parser: &ModParser,
) -> Vec<CardNode> {
    let Some(spec) = parse_cluster_spec(item, parser) else {
        return Vec::new();
    };
    let names = if spec.notables.is_empty() {
        spec.keystone.into_iter().collect()
    } else {
        spec.notables
    };
    let index = index_tree_nodes(tree);
    names
        .iter()
        .filter_map(|name| index.regular.get(&name.to_ascii_lowercase()))
        .map(|node| CardNode {
            name: node.name.clone(),
            stats: node.stats.clone(),
        })
        .collect()
}

/// Returns `true` when `raw` is a cluster jewel structural/subgraph descriptor line rather than a
/// direct character modifier.
pub(in crate::calc) fn is_descriptor_line(raw: &str, parser: &ModParser) -> bool {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let mut dummy = ClusterSpec::new(ClusterLayout::default());
    parse_cluster_line(trimmed, &lower, &mut dummy, parser)
}

fn jewel_of_item<'a>(item: &ParsedItem, parser: &'a ModParser) -> Option<&'a ClusterJewelDef> {
    let base = item.base_name.as_deref()?;
    parser
        .cluster_jewels()
        .iter()
        .find(|jewel| jewel.base_name == base)
}

/// The small passive name of the enchantment lines `stats` (`ClusterJewels.lua` skill name):
/// `Nothingness` without a line, else the name of the skill of a line.
fn small_passive_name(jewel: &ClusterJewelDef, stats: &[String]) -> String {
    if stats.is_empty() {
        return "Nothingness".to_owned();
    }
    let has_line = |lines: &[String]| {
        lines
            .iter()
            .any(|line| stats.iter().any(|stat| stat.eq_ignore_ascii_case(line)))
    };
    jewel
        .skills
        .iter()
        .find(|skill| has_line(&skill.stats))
        .map_or_else(|| "Small Passive".to_owned(), |skill| skill.name.clone())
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

fn parse_cluster_spec(item: &ParsedItem, parser: &ModParser) -> Option<ClusterSpec> {
    let jewel = jewel_of_item(item, parser)?;
    let mut spec = ClusterSpec::new(ClusterLayout::new(jewel));
    for line in active_item_lines(item, parser) {
        let lower = line.trim().to_ascii_lowercase();
        parse_cluster_line(line.trim(), &lower, &mut spec, parser);
    }
    spec.small_name = small_passive_name(jewel, &spec.small_stats);
    let order = |name: &str| parser.cluster_notable_sort_order(name);
    spec.unknown_notable = spec.notables.iter().any(|name| order(name).is_none());
    spec.ring_notables = spec.notables.clone();
    spec.ring_notables
        .sort_by_key(|name| order(name).unwrap_or(u32::MAX));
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

fn parse_cluster_line(raw: &str, lower: &str, spec: &mut ClusterSpec, parser: &ModParser) -> bool {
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
        && parser.is_cluster_keystone(ks)
    {
        spec.keystone = Some(ks.to_owned());
        return true;
    }
    false
}

pub(super) fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(text[prefix.len()..].trim())
    } else {
        None
    }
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
    for &raw_idx in &layout.notable_indices {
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
    for &raw_idx in &layout.small_indices {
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

struct SubgraphCtx<'a> {
    alloc_nodes: &'a HashSet<u32>,
    clusters: &'a HashMap<u32, ClusterSpec>,
    nodes: &'a NodeIndex<'a>,
    parser: &'a ModParser,
}

/// Ring indices of the sockets of a cluster and the child expansion socket at each.
fn collect_cluster_sockets(
    layout: &ClusterLayout,
    socket_count: u32,
    socket_id: u32,
) -> Vec<(u32, Option<ExpansionSocket>)> {
    if layout.size_index == 2 && socket_count == 1 {
        return vec![(6, child_socket(socket_id, 1))];
    }
    let get_jewels = [0, 2, 1];
    let limit = (socket_count as usize).min(layout.socket_indices.len());
    layout
        .socket_indices
        .iter()
        .zip(get_jewels)
        .take(limit)
        .map(|(&idx, jewel)| (idx, child_socket(socket_id, jewel)))
        .collect()
}

/// Where the nodes of a non-keystone cluster sit on its ring.
struct Placement {
    /// Notables in the order of their ring indices.
    notables: Vec<String>,
    notable_indices: Vec<u32>,
    small_indices: Vec<u32>,
    sockets: Vec<(u32, Option<ExpansionSocket>)>,
}

fn place(cluster: &ClusterSpec, socket_id: u32) -> Placement {
    let notables = cluster.ring_notables.clone();
    let sc = cluster.socket_override.unwrap_or(cluster.socket_count);
    let notable_u32 = u32::try_from(notables.len()).unwrap_or(u32::MAX);
    let nc = cluster
        .node_count
        .unwrap_or(sc + notable_u32 + cluster.nothingness_count);
    let small_count = (nc as usize).saturating_sub(sc as usize + notables.len());
    let sockets = collect_cluster_sockets(&cluster.layout, sc, socket_id);
    let mut occupied: HashSet<u32> = sockets.iter().map(|(idx, _)| *idx).collect();
    let notable_indices = notable_indices(&cluster.layout, sc, nc, notables.len(), &occupied);
    occupied.extend(&notable_indices);
    let small_indices = small_indices(&cluster.layout, nc, small_count, &occupied);
    Placement {
        notables,
        notable_indices,
        small_indices,
        sockets,
    }
}

/// Node id of an expansion socket subgraph, with and without the cluster size bits.
fn subgraph_ids(cluster: &ClusterSpec, exp: ExpansionSocket, base_id: u32) -> (u32, u32) {
    let id_with_exp = base_id
        | match exp.size {
            2 => exp.index << 6,
            1 => exp.index << 9,
            _ => 0,
        };
    (id_with_exp, id_with_exp | (cluster.layout.size_index << 4))
}

fn apply_cluster_notables(
    db: &mut ModDB<'static>,
    ctx: &SubgraphCtx<'_>,
    subgraph_id: u32,
    notables: &[String],
    n_indices: &[u32],
) {
    for (name, node_idx) in notables.iter().zip(n_indices) {
        let node_id = subgraph_id | *node_idx;
        if ctx.alloc_nodes.contains(&node_id)
            && let Some(node) = ctx.nodes.regular.get(&name.to_ascii_lowercase())
        {
            add_node_stats(
                db,
                &format!("Tree:Cluster:{node_id}"),
                &node.stats,
                1.0,
                ctx.parser,
            );
            db.add_mod(Mod::number(
                "Multiplier:AllocatedNotable",
                ModType::Base,
                1.0,
            ));
        }
    }
}

fn apply_subgraph(
    db: &mut ModDB<'static>,
    ctx: &SubgraphCtx<'_>,
    socket_id: u32,
    exp: ExpansionSocket,
    base_id: u32,
) {
    let Some(cluster) = ctx.clusters.get(&socket_id) else {
        return;
    };
    if cluster.layout.size_index > exp.size {
        return;
    }
    let (id_with_exp, subgraph_id) = subgraph_ids(cluster, exp, base_id);
    if let Some(keystone) = &cluster.keystone {
        if ctx.alloc_nodes.contains(&subgraph_id)
            && let Some(node) = ctx.nodes.regular.get(&keystone.to_ascii_lowercase())
        {
            add_node_stats(
                db,
                &format!("Tree:Cluster:{subgraph_id}"),
                &node.stats,
                1.0,
                ctx.parser,
            );
        }
        return;
    }

    let placed = place(cluster, socket_id);
    apply_cluster_notables(
        db,
        ctx,
        subgraph_id,
        &placed.notables,
        &placed.notable_indices,
    );

    let small_scale = cluster.small_scale();
    let small_lines: Vec<_> = cluster.small_lines().cloned().collect();
    for node_idx in &placed.small_indices {
        let node_id = subgraph_id | node_idx;
        if ctx.alloc_nodes.contains(&node_id) {
            add_node_stats(
                db,
                &format!("Tree:Cluster:{node_id}"),
                &small_lines,
                small_scale,
                ctx.parser,
            );
        }
    }

    for child in placed.sockets.iter().filter_map(|(_, child)| *child) {
        if ctx.alloc_nodes.contains(&child.id) {
            apply_subgraph(db, ctx, child.id, child, id_with_exp);
        }
    }
}

/// The cluster jewels in the sockets, by socket node id.
fn cluster_specs(
    entries: impl IntoIterator<Item = (u32, impl Borrow<ParsedItem>)>,
    parser: &ModParser,
) -> HashMap<u32, ClusterSpec> {
    entries
        .into_iter()
        .filter_map(|(socket, parsed)| Some((socket, parse_cluster_spec(parsed.borrow(), parser)?)))
        .collect()
}

/// The cluster jewels that the tree of the spec mounts, by socket node ID.
pub(in crate::calc) struct ClusterJewels(HashMap<u32, ClusterSpec>);

impl ClusterJewels {
    /// The cluster jewels of `jewels`, which are `(socket, jewel)` pairs.
    pub(in crate::calc) fn new(jewels: &[(u32, &ParsedItem)], parser: &ModParser) -> Self {
        Self(cluster_specs(jewels.iter().copied(), parser))
    }
}

/// Applies cluster jewel subgraph nodes (`node_id >= 65536`) and item anoints
/// (`Allocates <Notable>`).
pub(super) fn apply<'a>(
    db: &mut ModDB<'static>,
    index: &OnceCell<NodeIndex<'a>>,
    (tree, spec): (&'a PassiveTreeData, &TreeSpec),
    ClusterJewels(clusters): &ClusterJewels,
    granted: &[&TreeNode],
    parser: &ModParser,
) {
    let alloc_nodes: HashSet<u32> = spec.nodes.iter().copied().collect();

    if !clusters.is_empty() {
        let ctx = SubgraphCtx {
            alloc_nodes: &alloc_nodes,
            clusters,
            nodes: index.get_or_init(|| index_tree_nodes(tree)),
            parser,
        };
        for &socket_id in clusters.keys() {
            if let Some(exp) = expansion_socket(socket_id)
                && exp.size == 2
                && alloc_nodes.contains(&socket_id)
            {
                apply_subgraph(db, &ctx, socket_id, exp, 0x10000);
            }
        }
    }

    apply_anoints(db, &alloc_nodes, granted, parser);
}
