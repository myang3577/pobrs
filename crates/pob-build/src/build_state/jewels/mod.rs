//! Jewels in the passive tree sockets of the active spec, and the timeless jewel seed finder.

mod timeless_finder;

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::TimelessConquerorDef;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

pub use timeless_finder::{
    ApplyTimelessSeedRequest, TimelessConquerorOption, TimelessFallbackSnapshot,
    TimelessFallbackWeightsRequest, TimelessFinderCatalog, TimelessJewelTypeOption,
    TimelessMatchedNode, TimelessModFilter, TimelessModOption, TimelessNodeOption,
    TimelessSeedApplied, TimelessSeedMatch, TimelessSeedSearchRequest, TimelessSeedSearchResult,
    TimelessSeedSearchSnapshot, TimelessSocketOption,
};

use super::BuildState;
use super::edit::{active_spec_mut, not_found};
use crate::evaluate::{CLUSTER_NODE_ID_MIN, active_spec};
use crate::{BuildError, item_craft_state_with_data};

/// The conqueror that the seed line `line` of a timeless jewel of `game` names. The seed can be a
/// range, as in the text of the unique item.
#[must_use]
pub fn timeless_conqueror(game: Game, line: &str) -> Option<&'static TimelessConquerorDef> {
    match game {
        Game::Poe1 => pob_poe1::calc::timeless_conqueror(line),
        Game::Poe2 => pob_poe2::calc::timeless_conqueror(line),
    }
}

/// Jewel base types whose name does not end with `Jewel`.
const PLAIN_JEWEL_BASES: [&str; 4] = ["Ruby", "Emerald", "Sapphire", "Diamond"];

/// `PoE` 1 charm jewel bases, which only charm sockets hold. Their names do not end with `Jewel`.
const CHARM_JEWEL_BASES: [&str; 3] = ["Ursine Charm", "Lupine Charm", "Corvine Charm"];

/// Item type words that follow a plain jewel base word in a non-jewel base name.
const NON_JEWEL_TYPE_WORDS: [&str; 6] = ["Ring", "Flask", "Charm", "Amulet", "Belt", "Talisman"];

/// Whether a magic item name line is a jewel.
///
/// A magic item has one name line, `prefix base suffix` (upstream `Item.lua`), so the base is
/// matched as a whole word. A plain base followed by an item type word (for example `Ring` or
/// `Flask`) is a non-jewel base, not a jewel.
fn is_magic_jewel_name(name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    name.starts_with("Time-Lost ")
        || is_charm_jewel_name(name)
        || words.iter().enumerate().any(|(index, word)| {
            let is_jewel_word = index > 0 && matches!(*word, "Jewel" | "Jewels");
            let is_plain_base = PLAIN_JEWEL_BASES.contains(word)
                && !words
                    .get(index + 1)
                    .is_some_and(|next| NON_JEWEL_TYPE_WORDS.contains(next));
            is_jewel_word || is_plain_base
        })
}

fn is_charm_jewel_name(line: &str) -> bool {
    CHARM_JEWEL_BASES.iter().any(|base| line.contains(base))
}

/// Whether the raw item text is a jewel.
///
/// Reads the `Item Class:` line and the name and base lines after `Rarity:`. An `Item Class:` line
/// that does not name a jewel class rejects the item. It never reads mod
/// lines, because `PoB` item text has no separator lines and a mod can name jewels (for example
/// "Effect of Socketed Abyss Jewels").
#[must_use]
pub fn is_jewel_text(text: &str) -> bool {
    let mut class_is_jewel = false;
    let mut is_magic = false;
    let mut header = Vec::with_capacity(2);
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if line == "--------" || header.len() == 2 {
            break;
        }
        if let Some(class) = line.strip_prefix("Item Class:") {
            if !class.contains("Jewel") {
                return false;
            }
            class_is_jewel = true;
        } else if let Some(rarity) = line.strip_prefix("Rarity:") {
            is_magic = rarity.trim().eq_ignore_ascii_case("MAGIC");
        } else {
            header.push(line);
        }
    }
    if is_magic {
        return class_is_jewel || header.first().is_some_and(|name| is_magic_jewel_name(name));
    }
    class_is_jewel
        || header.iter().any(|line| {
            line.ends_with(" Jewel")
                || line.ends_with(" Jewels")
                || PLAIN_JEWEL_BASES.contains(line)
                || line.starts_with("Time-Lost ")
                || is_charm_jewel_name(line)
        })
}

/// Checks that `node_id` can hold a jewel in the active spec.
///
/// Cluster jewel sockets are synthetic nodes that the tree data does not list, so they pass when
/// the node is allocated.
pub(super) fn validate_socket_node(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    node_id: u32,
) -> Result<(), BuildError> {
    let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
    if !spec.nodes.contains(&node_id) {
        return Err(BuildError::InvalidInput(format!(
            "passive node {node_id} is not allocated"
        )));
    }
    let Some(tree) = tree else {
        return Ok(());
    };
    match tree.node(node_id) {
        Some(node) if node.kind == NodeKind::JewelSocket => Ok(()),
        Some(_) => Err(BuildError::InvalidInput(format!(
            "node {node_id} is not a jewel socket"
        ))),
        None if node_id >= CLUSTER_NODE_ID_MIN => Ok(()),
        None => Err(not_found(format_args!("passive node {node_id}"))),
    }
}

/// Charm sockets hold only charms, and charms fit only charm sockets (upstream
/// `ItemsTabClass:IsItemValidForSlot`). Without game data the base of the item is unknown.
fn check_charm_socket(
    game: Game,
    tree: Option<&PassiveTreeData>,
    game_data: Option<&crate::GameData>,
    node_id: u32,
    item: &RawItem,
) -> Result<(), BuildError> {
    let Some(game_data) = game_data else {
        return Ok(());
    };
    let base_name = item_craft_state_with_data(game, item, Some(game_data)).base_name;
    let charm = game_data
        .data
        .base_by_name(&base_name)
        .is_some_and(|base| base.sub_type.as_deref() == Some("Charm"));
    let charm_socket = tree
        .and_then(|tree| tree.node(node_id))
        .is_some_and(|node| node.name == "Charm Socket");
    match (charm_socket, charm) {
        (true, false) => Err(BuildError::InvalidInput(format!(
            "node {node_id} is a charm socket, which holds only charms"
        ))),
        (false, true) => Err(BuildError::InvalidInput(format!(
            "a charm fits only a charm socket, and node {node_id} is not one"
        ))),
        _ => Ok(()),
    }
}

impl BuildState {
    /// Sets or clears the jewel in a passive tree socket of the active spec.
    ///
    /// A jewel that sits in another socket of the spec moves to this socket. Clearing a socket
    /// that holds a jewel always works, also when the node is no longer allocated.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, the node is not
    /// allocated or (when game data is loaded) not a jewel socket, the item does not exist, or the
    /// item is not a jewel. The build stays unchanged in that case.
    pub fn set_tree_jewel(&mut self, node_id: u32, item_id: Option<u32>) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let holds_jewel =
                active_spec(doc).is_some_and(|spec| spec.sockets.contains_key(&node_id));
            if item_id.is_some() || !holds_jewel {
                validate_socket_node(doc, state.active_tree()?, node_id)?;
            }
            if let Some(id) = item_id {
                let item = doc
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .ok_or_else(|| not_found(format_args!("item {id}")))?;
                if !is_jewel_text(&item.text) {
                    return Err(BuildError::InvalidInput(format!(
                        "item {id} is not a jewel"
                    )));
                }
                check_charm_socket(
                    doc.game,
                    state.active_tree()?,
                    state.game_data(doc.game),
                    node_id,
                    item,
                )?;
            }
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            match item_id {
                Some(id) => {
                    spec.sockets.retain(|_, socketed| *socketed != id);
                    spec.sockets.insert(node_id, id);
                }
                None => {
                    spec.sockets.remove(&node_id);
                }
            }
            Ok(())
        })
    }
}
