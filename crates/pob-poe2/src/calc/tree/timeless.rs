//! Timeless jewels: `Heroic Tragedy` (Kalguur) and `Undying Hate` (Abyss) conquer the passives
//! in their radius (`PassiveSpec.lua:1608-1790`). `PoE` 2 has no lookup tables yet, so only the
//! keystones and the Abyss small passives change.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::game_data::{GameDataBundle, LegionNodeDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::radius::{RadiusLine, active_jewels, socketed_radii};
use crate::item::Item;

/// Stat that conquered attribute passives gain (`PassiveSpec.lua:1781`).
const ABYSS_ATTRIBUTE_LINE: &str = "+3 to Tribute";
/// Legion passive that replaces the other conquered small passives (`PassiveSpec.lua:1783`).
const ABYSS_SMALL_PASSIVE: &str = "abyss_small_tribute";
/// Passive names that count as attribute passives (`PassiveSpec.lua:1478`).
const ATTRIBUTE_NAMES: [&str; 4] = ["Dexterity", "Intelligence", "Strength", "Attribute"];
/// The `AlternateTreeVersions` id of `Heroic Tragedy`.
const KALGUURAN: &str = "Kalguuran";
/// The `AlternateTreeVersions` id of `Undying Hate`.
const ABYSS: &str = "Abyss";
/// Conquerors of the Kalguur with the `ConquerorIndex` of their keystone (`conquerorList` in
/// `ModParser.lua`).
const KALGUUR_CONQUERORS: [(&str, u8); 3] = [("vorana", 1), ("medved", 2), ("olroth", 3)];
/// Conquerors of the Abyss with the `ConquerorIndex` of their keystone.
const ABYSS_CONQUERORS: [(&str, u8); 5] = [
    ("amanamu", 1),
    ("kulemak", 2),
    ("kurgal", 3),
    ("tecrod", 4),
    ("ulaman", 5),
];
/// `Limited to` key of every timeless jewel (`CalcSetup.lua:1281`).
const HISTORIC: &str = "Historic";

/// Conqueror of a timeless jewel line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) struct Conqueror {
    /// The `AlternateTreeVersions` id of the jewel type: `Kalguuran` or `Abyss`.
    jewel_type: &'static str,
    /// The `ConquerorIndex` of the keystone of the conqueror in `AlternatePassiveSkills`.
    index: u8,
}

impl Conqueror {
    /// Reads a lowercase `Remembrancing N songworthy deeds by the line of <name>` or
    /// `Glorifying the defilement of N souls in tribute to <name>` line.
    pub(in crate::calc) fn parse(lower: &str) -> Option<Self> {
        let (jewel_type, names, name) =
            if let Some((_, name)) = lower.split_once(" songworthy deeds by the line of ") {
                (KALGUURAN, &KALGUUR_CONQUERORS[..], name)
            } else {
                let (_, name) = lower.split_once(" souls in tribute to ")?;
                (ABYSS, &ABYSS_CONQUERORS[..], name)
            };
        let &(_, index) = names.iter().find(|&&(known, _)| known == name.trim())?;
        Some(Self { jewel_type, index })
    }
}

/// How a conquest changes a passive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Conquered<'a> {
    /// The passive takes the stats of a Legion passive.
    Replace(&'a LegionNodeDef),
    /// The passive keeps its stats and gains a line.
    Add(&'static str),
}

/// How a conqueror changes a passive in the jewel radius. Ascendancy passives, sockets, and
/// class starts never change.
pub(super) fn conquered<'a>(
    conqueror: Conqueror,
    node: &TreeNode,
    data: &'a GameDataBundle,
) -> Option<Conquered<'a>> {
    if node.ascendancy_name.is_some() {
        return None;
    }
    match node.kind {
        NodeKind::Keystone => data
            .timeless_keystone(conqueror.jewel_type, conqueror.index, 0)
            .map(Conquered::Replace),
        NodeKind::Normal if conqueror.jewel_type == ABYSS => {
            if ATTRIBUTE_NAMES.contains(&node.name.as_str()) {
                Some(Conquered::Add(ABYSS_ATTRIBUTE_LINE))
            } else {
                data.legion
                    .node_by_id(ABYSS_SMALL_PASSIVE)
                    .map(Conquered::Replace)
            }
        }
        _ => None,
    }
}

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
    let mut conquests = BTreeMap::new();
    for jewel in socketed_radii(doc, spec, (tree, data, parser), active, 0.0) {
        let Some(conqueror) = jewel.lines.iter().find_map(RadiusLine::conqueror) else {
            continue;
        };
        let name = doc
            .items
            .iter()
            .find(|item| item.id == jewel.item_id)
            .map_or_default(|raw| Item::from_raw_item(raw, None, parser).name);
        for id in jewel.nodes {
            conquests.insert(id, (conqueror, name.clone()));
        }
    }
    conquests
        .into_iter()
        .filter_map(|(id, (conqueror, jewel_name))| {
            let node = tree.node(id)?;
            let (display_name, stats, replaced) = match conquered(conqueror, node, data)? {
                Conquered::Replace(def) => (def.name.clone(), def.stat_lines.clone(), true),
                Conquered::Add(line) => (node.name.clone(), vec![line.to_owned()], false),
            };
            Some(TimelessNodeAnnotation {
                node_id: id,
                original_name: node.name.clone(),
                display_name,
                stats,
                replaced,
                jewel_name,
            })
        })
        .collect()
}
