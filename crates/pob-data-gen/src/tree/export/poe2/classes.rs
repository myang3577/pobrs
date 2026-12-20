//! Base classes, shared start nodes, and ascendancy background identifiers.

use std::collections::BTreeMap;

use super::super::super::{AscendancyBackground, TreeAscendancy, TreeClass};
use super::node_id;
use super::source::{Class, Node, SourceTree};

pub(super) const SHARED_ASCENDANCY: (&str, &str) = ("Lich", "Abyssal Lich");

pub(super) fn ascendancy_names(source: &SourceTree) -> BTreeMap<&str, &str> {
    source
        .classes
        .iter()
        .flat_map(|class| &class.ascendancies)
        .filter_map(|asc| Some((asc.id.as_str(), asc.name.as_deref()?)))
        .collect()
}

pub(super) fn build_classes(
    source: &SourceTree,
    ascendancy_names: &BTreeMap<&str, &str>,
) -> Result<Vec<TreeClass>, String> {
    let mut starts = BTreeMap::new();
    for (id, node) in &source.nodes {
        if node.id.is_some() {
            for &index in &node.class_start_index {
                starts.entry(index).or_insert(node_id(id)?);
            }
        }
    }
    source
        .classes
        .iter()
        .enumerate()
        .filter(|(_, class)| !class.ascendancies.is_empty())
        .map(|(index, class)| {
            build_class(
                source,
                ascendancy_names,
                index,
                class,
                starts.get(&index).copied(),
            )
        })
        .collect()
}

fn build_class(
    source: &SourceTree,
    ascendancy_names: &BTreeMap<&str, &str>,
    index: usize,
    class: &Class,
    start_node: Option<u32>,
) -> Result<TreeClass, String> {
    let ascendancies = class
        .ascendancies
        .iter()
        .zip(1..)
        .filter_map(|(asc, slot)| {
            let name = asc.name.clone()?;
            let (original, replacement) = SHARED_ASCENDANCY;
            // The Lua exporter keeps the last matching owner in passive ID order.
            let node_ascendancy = asc
                .override_pairs
                .keys()
                .rev()
                .filter_map(|&id| source.passive(id)?.ascendancy_id.as_deref())
                .find_map(|id| ascendancy_names.get(id).copied())
                .or_else(|| (name == replacement).then_some(original))
                .map(str::to_owned);
            Some(TreeAscendancy {
                id: name.clone(),
                node_ascendancy,
                name,
                internal_id: Some(asc.id.clone()),
                background: Some(background(&class.name, slot, asc.offset_x, asc.offset_y)),
            })
        })
        .collect();
    Ok(TreeClass {
        id: u32::try_from(index).map_err(|err| err.to_string())?,
        name: class.name.clone(),
        base_str: class.base_str,
        base_dex: class.base_dex,
        base_int: class.base_int,
        start_node,
        ascendancies,
        background: Some(background(&class.name, 0, 0.0, 0.0)),
    })
}

fn background(class: &str, slot: u32, x: f64, y: f64) -> AscendancyBackground {
    AscendancyBackground {
        x,
        y,
        width: 1500.0,
        height: 1500.0,
        image: format!("class{class}:Class{slot}"),
    }
}

// Upstream runs the placement once per class on a shared start node.
pub(super) fn class_starts(source: &SourceTree) -> impl Iterator<Item = &Node> {
    source
        .nodes
        .values()
        .filter(|node| node.id.is_some())
        .flat_map(|node| node.class_start_index.iter().map(move |_| node))
}
