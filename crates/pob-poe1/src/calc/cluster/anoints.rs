//! Tree node indexing, stat-line parsing, and item anoints (`Allocates <Notable>`).

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use pob_core::mod_db::{ModDB, ModStore};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::super::gear::active_item_lines;
use super::strip_prefix_ci;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// Allocatable tree nodes by lower case name.
pub(in crate::calc) struct NodeIndex<'a> {
    pub(super) regular: HashMap<String, &'a TreeNode>,
    pub(super) ascendancy: HashMap<String, &'a TreeNode>,
}

pub(super) fn index_tree_nodes(tree: &PassiveTreeData) -> NodeIndex<'_> {
    let mut regular: HashMap<String, &TreeNode> = HashMap::new();
    let mut ascendancy: HashMap<String, &TreeNode> = HashMap::new();
    for node in &tree.nodes {
        if !matches!(node.kind, NodeKind::Notable | NodeKind::Keystone) && !named_ascendancy(node) {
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

/// Normal ascendancy nodes that items can allocate by name: Ascendant choice nodes and the
/// named Ascendant nodes that are not attribute or passive point nodes (`PassiveTree.lua:624`).
fn named_ascendancy(node: &TreeNode) -> bool {
    if node.kind != NodeKind::Normal {
        return false;
    }
    let Some(ascendancy) = node.ascendancy_name.as_deref() else {
        return false;
    };
    if matches!(ascendancy, "Reliquarian" | "Luminary") {
        return false;
    }
    node.multiple_choice_option
        || (ascendancy == "Ascendant"
            && !["Dexterity", "Intelligence", "Strength", "Passive"]
                .iter()
                .any(|word| node.name.contains(word)))
}

pub(super) fn add_node_stats(
    db: &mut ModDB<'static>,
    source: &str,
    stats: &[String],
    scale: f64,
    parser: &ModParser,
) {
    let mods = parser.parse_stats_strings(stats, source);
    db.scale_add_list(&mods, scale);
}

/// Nodes that item lines allocate: anoints (`Allocates <Notable>`) and the ascendancy notable of a
/// Forbidden Flame/Flesh pair. The pair only counts when both jewels require the character class
/// (`CalcSetup.lua:1442-1454`).
///
/// `items` are the items that the build can use: a disallowed `Ring 3` or an abyssal jewel
/// without a socket must already be removed, as for any other item mod.
pub(in crate::calc) fn granted_nodes<'a, 'i>(
    index: &OnceCell<NodeIndex<'a>>,
    tree: &'a PassiveTreeData,
    class_name: &str,
    items: impl IntoIterator<Item = &'i ParsedItem>,
    parser: &ModParser,
) -> Vec<&'a TreeNode> {
    granted_with_sources(index, tree, class_name, items, parser)
        .into_iter()
        .map(|(node, _)| node)
        .collect()
}

/// Like [`granted_nodes`], with the name of the item that allocates each node. The ascendancy
/// notable of a Forbidden pair names both jewels: `<Flesh> + <Flame>`.
pub(in crate::calc) fn granted_with_sources<'a, 'i>(
    index: &OnceCell<NodeIndex<'a>>,
    tree: &'a PassiveTreeData,
    class_name: &str,
    items: impl IntoIterator<Item = &'i ParsedItem>,
    parser: &ModParser,
) -> Vec<(&'a TreeNode, String)> {
    let nodes = || index.get_or_init(|| index_tree_nodes(tree));
    granted_from_items(nodes, class_name, items, parser)
}

/// One `Allocates <Notable>` line of an item.
enum Allocation {
    /// Anoint of a regular or ascendancy notable.
    Anoint(String),
    /// Half of a Forbidden Flesh and Forbidden Flame pair.
    Flesh(String),
    Flame(String),
}

fn allocations(parsed: &ParsedItem, parser: &ModParser) -> Vec<Allocation> {
    const FLESH: &str = " if you have the matching modifier on forbidden flesh";
    const FLAME: &str = " if you have the matching modifier on forbidden flame";
    let parse = |line: String| {
        let rest = strip_prefix_ci(line.trim(), "Allocates ")?.to_ascii_lowercase();
        if let Some(name) = rest.strip_suffix(FLESH) {
            Some(Allocation::Flesh(name.trim().to_owned()))
        } else if let Some(name) = rest.strip_suffix(FLAME) {
            Some(Allocation::Flame(name.trim().to_owned()))
        } else {
            (!rest.contains(" if you have ")).then_some(Allocation::Anoint(rest))
        }
    };
    active_item_lines(parsed, parser)
        .into_iter()
        .filter_map(parse)
        .collect()
}

/// Names, required class, and item name of one side of a Forbidden pair.
#[derive(Default)]
struct ForbiddenSide<'a> {
    names: BTreeSet<String>,
    class: Option<&'a str>,
    item: &'a str,
}

/// Calls `nodes` only when an item allocates a node, because most items do not.
fn granted_from_items<'a: 'n, 'i, 'n>(
    nodes: impl Fn() -> &'n NodeIndex<'a>,
    class_name: &str,
    items: impl IntoIterator<Item = &'i ParsedItem>,
    parser: &ModParser,
) -> Vec<(&'a TreeNode, String)> {
    let (mut flesh, mut flame) = (ForbiddenSide::default(), ForbiddenSide::default());
    let mut granted = Vec::new();
    for parsed in items {
        let class = parsed.class_restriction.as_deref();
        for allocation in allocations(parsed, parser) {
            let (side, name) = match allocation {
                Allocation::Flesh(name) => (&mut flesh, name),
                Allocation::Flame(name) => (&mut flame, name),
                Allocation::Anoint(name) => {
                    let index = nodes();
                    let node = index
                        .regular
                        .get(&name)
                        .or_else(|| index.ascendancy.get(&name));
                    granted.extend(node.map(|node| (*node, parsed.name.clone())));
                    continue;
                }
            };
            side.names.insert(name);
            side.class = class;
            side.item = &parsed.name;
        }
    }
    if flesh.class == Some(class_name) && flame.class == Some(class_name) {
        let source = format!("{} + {}", flesh.item, flame.item);
        granted.extend(
            flesh
                .names
                .intersection(&flame.names)
                .filter_map(|name| nodes().ascendancy.get(name))
                .map(|node| (*node, source.clone())),
        );
    }
    granted
}

/// Adds the stats of granted nodes that the tree does not already allocate.
pub(super) fn apply_anoints(
    db: &mut ModDB<'static>,
    alloc_nodes: &HashSet<u32>,
    granted: &[&TreeNode],
    parser: &ModParser,
) {
    let mut applied: HashSet<u32> = alloc_nodes.clone();
    for node in granted {
        if applied.insert(node.id) {
            // Upstream adds anointed nodes to the allocated nodes, so they read as tree mods.
            add_node_stats(db, &format!("Tree:{}", node.name), &node.stats, 1.0, parser);
        }
    }
}
