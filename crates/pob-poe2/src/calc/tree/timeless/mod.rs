//! Timeless jewels: `Heroic Tragedy` (Kalguur) and `Undying Hate` (Abyss) conquer the passives
//! in their radius. The client rolls what each notable becomes from the seed and the socket, and
//! so does the app.

mod conquest;
mod kinds;
mod rolls;
mod scan;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{PassiveTreeData, TreeNode};

pub(super) use conquest::{Conquered, Conquest};
pub use kinds::{TimelessJewelKind, timeless_conqueror, timeless_jewel_kinds};
pub use scan::{TimelessSeedScan, TimelessSockets};

use super::radius::{active_jewels, socketed_radii};
use crate::item::Item;

/// `Limited to` key of every timeless jewel (`CalcSetup.lua:1281`).
const HISTORIC: &str = "Historic";

/// `Limited to: N` count of a jewel, with its key: `Historic` for timeless jewels, else the item
/// name (`CalcSetup.lua:1281`).
fn jewel_limit(raw: &RawItem, parser: &crate::mod_parser::ModParser) -> Option<(String, usize)> {
    let count = raw.text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("Limited to:")?;
        rest.split_whitespace().next()?.parse().ok()
    })?;
    let item = Item::from_raw_item(raw, None, parser);
    let key = if item.base_name.as_deref() == Some("Timeless Jewel") {
        HISTORIC.to_owned()
    } else {
        item.name
    };
    Some((key, count))
}

/// Active sockets whose jewel is over its `Limited to` count, in socket order, with the limit
/// key of the jewel. These jewels have no effect (`limitDisabled` in `CalcSetup.lua:1280-1290`).
pub(super) fn over_limit_sockets(
    doc: &BuildDocument,
    spec: &TreeSpec,
    active: &BTreeSet<u32>,
    parser: &crate::mod_parser::ModParser,
) -> BTreeMap<u32, String> {
    let mut used: BTreeMap<String, usize> = BTreeMap::new();
    active_jewels(doc, spec, active)
        .filter_map(|(socket, raw)| {
            let (key, limit) = jewel_limit(raw, parser)?;
            let count = used.entry(key.clone()).or_default();
            if *count >= limit {
                return Some((socket, key));
            }
            *count += 1;
            None
        })
        .collect()
}

/// Conquered passives of the timeless jewels in `active` sockets, in passive id order. A passive
/// in the radius of several jewels takes the last one.
pub(super) fn timeless_annotations(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, data, parser): (
        &PassiveTreeData,
        &GameDataBundle,
        &crate::mod_parser::ModParser,
    ),
    active: &BTreeSet<u32>,
) -> Vec<TimelessNodeAnnotation> {
    let mut conquered = BTreeMap::new();
    for jewel in socketed_radii(doc, spec, (tree, data, parser), active, 0.0) {
        let Some(conquest) = Conquest::new(&jewel, spec, (tree, data)) else {
            continue;
        };
        let jewel_name = doc
            .items
            .iter()
            .find(|item| item.id == jewel.item_id)
            .map_or_default(|raw| Item::from_raw_item(raw, None, parser).name);
        for id in conquest.nodes() {
            let annotation = tree
                .node(id)
                .and_then(|node| Some((node, conquest.change(node, data)?)))
                .map(|(node, change)| annotation(node, change, &jewel_name));
            conquered.insert(id, annotation);
        }
    }
    conquered.into_values().flatten().collect()
}

fn annotation(node: &TreeNode, change: Conquered<'_>, jewel_name: &str) -> TimelessNodeAnnotation {
    let (display_name, stats, replaced) = match change {
        Conquered::Replace(def) => (def.name.clone(), def.stat_lines.clone(), true),
        Conquered::Add(line) => (node.name.clone(), vec![line.to_owned()], false),
    };
    TimelessNodeAnnotation {
        node_id: node.id,
        original_name: node.name.clone(),
        display_name,
        stats,
        replaced,
        jewel_name: jewel_name.to_owned(),
    }
}
