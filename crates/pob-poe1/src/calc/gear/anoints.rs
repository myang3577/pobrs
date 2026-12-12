//! Items that can have more anoints (`ItemsTab:getMissingAnointCount` and
//! `missingAnointWarning` in `CalcSetup.lua:1022-1034`).

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use crate::item::{ItemBases, ParsedItem};

/// Equipment slots in the order of the Items tab (`baseSlots` in `ItemsTab.lua`). Jewel sockets
/// follow them.
const SLOT_ORDER: [&str; 22] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Graft 1",
    "Graft 2",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
    "Head",
    "Body",
    "Arm",
    "Leg",
];

/// Prefix of the slot names of tree jewels, such as `Jewel 26725`.
const JEWEL_PREFIX: &str = "Jewel ";

/// The label of each slot whose item can have more anoints, with the missing count when it is
/// more than one. `items` are the slot names and items that the build uses.
pub(in crate::calc) fn missing_anoints<'a>(
    items: impl IntoIterator<Item = (&'a str, &'a ParsedItem)>,
    options: &ItemBases,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
) -> Vec<String> {
    let mut missing: Vec<_> = items
        .into_iter()
        .filter_map(|(slot, item)| {
            let count = missing_count(item, options);
            (count > 0).then_some((slot, count))
        })
        .collect();
    missing.sort_by_key(|(slot, _)| slot_rank(slot));
    missing
        .into_iter()
        .map(|(slot, count)| {
            let label = slot_label(slot, tree, spec);
            if count > 1 {
                format!("{label} ({count} missing)")
            } else {
                label
            }
        })
        .collect()
}

/// How many more anoints the item can have.
fn missing_count(item: &ParsedItem, options: &ItemBases) -> usize {
    let base = item.base_name.as_deref().and_then(|name| options.get(name));
    let sub_type = base.and_then(|base| base.sub_type.as_deref());
    let blightcore = sub_type == Some("Blightcore");
    let anointable = sub_type != Some("Talisman")
        && (item.can_be_anointed
            || blightcore
            || base.is_some_and(|base| base.item_type == "Amulet"));
    if !anointable {
        return 0;
    }
    let max = if item.can_have_four_enchants || blightcore {
        4
    } else if item.can_have_three_enchants {
        3
    } else if item.can_have_two_enchants {
        2
    } else {
        1
    };
    max - anoint_count(item, blightcore).min(max)
}

/// The anoints of an item: its lines that allocate a passive, in all variants
/// (`ItemsTab:getAnoint`).
fn anoint_count(item: &ParsedItem, blightcore: bool) -> usize {
    [
        &item.enchants,
        &item.scourge_mods,
        &item.implicit_mods,
        &item.explicit_mods,
        &item.crucible_mods,
    ]
    .into_iter()
    .flatten()
    .filter(|line| {
        allocates_passive(&line.text)
            || (blightcore
                && line
                    .text
                    .to_lowercase()
                    .starts_with("1 added passive skill is "))
    })
    .count()
}

/// Whether the line has `Allocates ` and a letter or a space after it (Lua `Allocates ([a-zA-Z
/// ]+)`).
fn allocates_passive(line: &str) -> bool {
    line.match_indices("Allocates ").any(|(at, word)| {
        line[at + word.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == ' ')
    })
}

fn slot_rank(slot: &str) -> (usize, u32) {
    if let Some(node) = slot.strip_prefix(JEWEL_PREFIX) {
        return (SLOT_ORDER.len(), node.parse().unwrap_or(u32::MAX));
    }
    let rank = SLOT_ORDER.iter().position(|name| *name == slot);
    (rank.unwrap_or(SLOT_ORDER.len()), 0)
}

/// The label of a slot in the Items tab. A tree jewel socket is `Socket #N`, with the position of
/// the socket in the allocated sockets (`ItemsTab:UpdateSockets`).
fn slot_label(slot: &str, tree: &PassiveTreeData, spec: &TreeSpec) -> String {
    let Some(node) = slot
        .strip_prefix(JEWEL_PREFIX)
        .and_then(|id| id.parse::<u32>().ok())
    else {
        return slot.to_owned();
    };
    let is_socket = |id: &u32| {
        spec.sockets.contains_key(id)
            || tree
                .node(*id)
                .is_some_and(|node| node.kind == NodeKind::JewelSocket)
    };
    let position = spec
        .nodes
        .iter()
        .filter(|id| is_socket(id) && **id <= node)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    format!("Socket #{position}")
}
