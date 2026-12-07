//! Timeless jewels: `Heroic Tragedy` (Kalguur) and `Undying Hate` (Abyss) conquer the passives
//! in their radius (`PassiveSpec.lua:1608-1790`). `PoE` 2 has no lookup tables yet, so only the
//! keystones and the Abyss small passives change.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::game_data::{GameDataBundle, LegionData, LegionNodeDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::radius::{RadiusLine, socketed_radii};
use crate::item::Item;

/// Stat that conquered attribute passives gain (`PassiveSpec.lua:1781`).
const ABYSS_ATTRIBUTE_LINE: &str = "+3 to Tribute";
/// Legion passive that replaces the other conquered small passives (`PassiveSpec.lua:1783`).
const ABYSS_SMALL_PASSIVE: &str = "abyss_small_tribute";
/// Passive names that count as attribute passives (`PassiveSpec.lua:1478`).
const ATTRIBUTE_NAMES: [&str; 4] = ["Dexterity", "Intelligence", "Strength", "Attribute"];
/// Conquerors of the Kalguur, in the order of their ids (`conquerorList` in `ModParser.lua`).
const KALGUUR_CONQUERORS: [&str; 3] = ["vorana", "medved", "olroth"];
/// Conquerors of the Abyss, in the order of their ids (`conquerorList` in `ModParser.lua`).
const ABYSS_CONQUERORS: [&str; 5] = ["amanamu", "kulemak", "kurgal", "tecrod", "ulaman"];
/// `Limited to` key of every timeless jewel (`CalcSetup.lua:1281`).
const HISTORIC: &str = "Historic";
/// The conquest passives of `LegionPassives.lua`: id, name, and stat lines. Game data bundles
/// exported before the `PoE` 2 Legion table use them.
const BUILTIN_PASSIVES: [(&str, &str, &[&str]); 9] = [
    (
        "kalguur_keystone_1",
        "Black Scythe Training",
        &[
            "Gain no inherent bonus from Strength",
            "1% increased Energy Shield per 2 Strength",
        ],
    ),
    (
        "kalguur_keystone_2",
        "Circular Teachings",
        &[
            "Gain no inherent bonus from Dexterity",
            "1% increased Armour per 2 Dexterity",
        ],
    ),
    (
        "kalguur_keystone_3",
        "Knightly Tenets",
        &[
            "Gain no inherent bonus from Intelligence",
            "1% increased Evasion Rating per 2 Intelligence",
        ],
    ),
    (
        "abyss_keystone_1",
        "Sacrifice of Flesh",
        &[
            "When taking damage from Hits, 20% of Life Loss is prevented, then 150% of Life Loss prevented this way is Lost over 4 seconds",
        ],
    ),
    (
        "abyss_keystone_2",
        "Sacrifice of Loyalty",
        &[
            "You deal 1% more Damage per 2 total Power of your Undead Minions",
            "Undead Minions have 25% less maximum Life",
        ],
    ),
    (
        "abyss_keystone_3",
        "Sacrifice of Mind",
        &[
            "Mana Recovery from Regeneration Overflows maximum Mana",
            "50% less Mana Regeneration Rate",
        ],
    ),
    (
        "abyss_keystone_4",
        "Sacrifice of Blood",
        &[
            "Regenerate 1 Life per second per 16 Life spent in the past 4 seconds",
            "20% more Life Cost of Skills",
        ],
    ),
    (
        "abyss_keystone_5",
        "Sacrifice of Sight",
        &[
            "Projectiles do one of the following at random:",
            "Fork an additional time",
            "Chain an additional time",
            "Chain from Terrain an additional time",
            "Cannot collide with targets",
        ],
    ),
    ("abyss_small_tribute", "Tribute", &["+5 to Tribute"]),
];

static BUILTIN_LEGION: LazyLock<LegionData> = LazyLock::new(|| LegionData {
    nodes: BUILTIN_PASSIVES
        .iter()
        .map(|(id, name, lines)| LegionNodeDef {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            stat_lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            sorted_stats: Vec::new(),
            stats: Vec::new(),
        })
        .collect(),
    ..LegionData::default()
});

/// Legion passives of the game data, or the built-in conquest passives when the bundle has none.
fn legion(data: &GameDataBundle) -> &LegionData {
    if data.legion.nodes.is_empty() {
        &BUILTIN_LEGION
    } else {
        &data.legion
    }
}

/// Conqueror of a timeless jewel line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) struct Conqueror {
    /// `kalguur` or `abyss`.
    kind: &'static str,
    /// 1-based id of the conqueror within its kind.
    id: usize,
}

impl Conqueror {
    /// Reads a lowercase `Remembrancing N songworthy deeds by the line of <name>` or
    /// `Glorifying the defilement of N souls in tribute to <name>` line.
    pub(in crate::calc) fn parse(lower: &str) -> Option<Self> {
        let (kind, names, name) =
            if let Some((_, name)) = lower.split_once(" songworthy deeds by the line of ") {
                ("kalguur", &KALGUUR_CONQUERORS[..], name)
            } else {
                let (_, name) = lower.split_once(" souls in tribute to ")?;
                ("abyss", &ABYSS_CONQUERORS[..], name)
            };
        let position = names.iter().position(|&known| known == name.trim())?;
        Some(Self {
            kind,
            id: position + 1,
        })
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
    let legion = legion(data);
    match node.kind {
        NodeKind::Keystone => {
            let id = format!("{}_keystone_{}", conqueror.kind, conqueror.id);
            legion.node_by_id(&id).map(Conquered::Replace)
        }
        NodeKind::Normal if conqueror.kind == "abyss" => {
            if ATTRIBUTE_NAMES.contains(&node.name.as_str()) {
                Some(Conquered::Add(ABYSS_ATTRIBUTE_LINE))
            } else {
                legion
                    .node_by_id(ABYSS_SMALL_PASSIVE)
                    .map(Conquered::Replace)
            }
        }
        _ => None,
    }
}

/// `Limited to: N` count of a jewel, with its key: `Historic` for timeless jewels, else the item
/// name (`CalcSetup.lua:1281`).
fn jewel_limit(raw: &RawItem) -> Option<(String, usize)> {
    let count = raw.text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("Limited to:")?;
        rest.split_whitespace().next()?.parse().ok()
    })?;
    let item = Item::from_raw_item(raw);
    let key = if item.base_name.as_deref() == Some("Timeless Jewel") {
        HISTORIC.to_owned()
    } else {
        item.name
    };
    Some((key, count))
}

/// Active sockets whose jewel is over its `Limited to` count, in socket order. These jewels have
/// no effect (`limitDisabled` in `CalcSetup.lua:1280-1290`).
pub(super) fn over_limit_sockets(
    doc: &BuildDocument,
    spec: &TreeSpec,
    active: &BTreeSet<u32>,
) -> BTreeSet<u32> {
    let mut used: BTreeMap<String, usize> = BTreeMap::new();
    spec.sockets
        .iter()
        .filter(|(socket, _)| active.contains(socket))
        .filter_map(|(&socket, &item_id)| {
            let raw = doc.items.iter().find(|item| item.id == item_id)?;
            let (key, limit) = jewel_limit(raw)?;
            let count = used.entry(key).or_default();
            if *count >= limit {
                return Some(socket);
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
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    active: &BTreeSet<u32>,
) -> Vec<TimelessNodeAnnotation> {
    let mut conquests = BTreeMap::new();
    for jewel in socketed_radii(doc, spec, (tree, data), active, 0.0) {
        let Some(conqueror) = jewel.lines.iter().find_map(RadiusLine::conqueror) else {
            continue;
        };
        let name = doc
            .items
            .iter()
            .find(|item| item.id == jewel.item_id)
            .map_or_default(|raw| Item::from_raw_item(raw).name);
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
