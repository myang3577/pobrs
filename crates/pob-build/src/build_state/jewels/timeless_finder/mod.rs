//! Timeless jewel seed finder (`FindTimelessJewel` in `TreeTab.lua`): the catalog of jewel
//! types, sockets, and searchable Legion passives, the parallel seed search, and the jewel that
//! a found seed makes.

mod fallback;
mod game;
mod militant_faith;
mod score;
mod search;
mod totals;
mod types;

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe1::calc::active_ascendancy;

pub use fallback::TimelessFallbackSnapshot;
pub use search::TimelessSeedSearchSnapshot;
pub use types::{
    ApplyTimelessSeedRequest, TimelessConquerorOption, TimelessFallbackWeightsRequest,
    TimelessFinderCatalog, TimelessJewelTypeOption, TimelessMatchedNode, TimelessModFilter,
    TimelessModOption, TimelessNodeOption, TimelessSeedApplied, TimelessSeedMatch,
    TimelessSeedSearchRequest, TimelessSeedSearchResult, TimelessSocketOption,
};

use game::{JewelKind, Sockets, not_a_socket};
use totals::{TotalStat, total_stat};

use crate::build_state::edit::{active_spec_mut, not_found};
use crate::build_state::items::{new_raw_item, next_item_id};
use crate::build_state::passive::spec_and_tree;
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState, GameData};

/// Maximum number of search results.
const MAX_RESULTS: usize = 50;

/// The game data, spec, and tree of the active build.
struct FinderContext<'a> {
    doc: &'a BuildDocument,
    game_data: &'a GameData,
    spec: &'a TreeSpec,
    tree: &'a PassiveTreeData,
}

impl BuildState {
    fn finder_context(&self) -> Result<FinderContext<'_>, BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        let (spec, tree) = spec_and_tree(doc, game_data)?;
        Ok(FinderContext {
            doc,
            game_data,
            spec,
            tree,
        })
    }

    /// Returns the timeless jewel types, the jewel sockets of the active tree, and the
    /// searchable Legion passives of `jewel_type`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, it has no
    /// passive spec, or the game has no `jewel_type`.
    pub fn timeless_finder_catalog(
        &self,
        jewel_type: u8,
    ) -> Result<TimelessFinderCatalog, BuildError> {
        let context = self.finder_context()?;
        let selected = JewelKind::find(context.doc.game, jewel_type)?;
        let data = &context.game_data.data;
        Ok(TimelessFinderCatalog {
            jewel_types: JewelKind::all(context.doc.game)
                .into_iter()
                .map(|kind| jewel_type_option(kind, data))
                .collect(),
            sockets: socket_options(&context),
            ascendancy_notables: ascendancy_notables(&context),
            searchable_mods: searchable_mods(selected, data),
        })
    }

    /// Adds the unique timeless jewel of `request` to the item list as a new item. With
    /// `socket_jewel`, it goes into the socket when the active spec allocates the socket, in
    /// place of the jewel there (`TimelessJewelListControl:OnSelClick`). The change is one undo
    /// step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, it has no
    /// passive spec, the jewel type, conqueror, or seed is not valid, or the node is not a jewel
    /// socket of the tree.
    pub fn apply_timeless_seed(
        &mut self,
        request: &ApplyTimelessSeedRequest,
    ) -> Result<TimelessSeedApplied, BuildError> {
        let context = self.finder_context()?;
        let kind = context.jewel(
            request.jewel_type,
            &request.conqueror,
            request.socket_node_id,
        )?;
        let (min, max, step) = kind.item_seed_range();
        if !(min..=max).contains(&request.seed) || !(request.seed - min).is_multiple_of(step) {
            return Err(BuildError::InvalidInput(format!(
                "{} seeds are {min} to {max} in steps of {step}",
                kind.name()
            )));
        }
        let text = kind.item_text(request.seed, &request.conqueror, request.devotion_variants)?;
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
            let socket = request.socket_node_id;
            let socketed = request.socket_jewel && spec.nodes.contains(&socket);
            let item_id = next_item_id(doc);
            doc.items.push(new_raw_item(item_id, &text));
            if socketed {
                let spec = active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))?;
                spec.sockets.insert(socket, item_id);
            }
            Ok(TimelessSeedApplied { item_id, socketed })
        })
    }
}

/// The Legion passives that a search can look for. A total filter comes first and replaces the
/// additions to its stat (`ignoredMods`).
fn searchable_mods(kind: JewelKind, data: &GameDataBundle) -> Vec<TimelessModOption> {
    let total = total_stat(kind.id());
    let mods = kind
        .searchable_mods(data)
        .into_iter()
        .filter(|found| total.is_none_or(|total| !total.has_member(&found.def.id)))
        .map(|found| TimelessModOption {
            id: found.def.id.clone(),
            name: found.def.name.clone(),
            stat_lines: found.def.stat_lines.clone(),
            is_replacement: found.replaces,
            has_one_weight: kind.has_one_weight(found.replaces),
        });
    total
        .map(TotalStat::option)
        .into_iter()
        .chain(mods)
        .collect()
}

impl FinderContext<'_> {
    /// The kind `jewel_type` of a jewel with `conqueror`, once the jewel can go into `socket`.
    fn jewel(&self, jewel_type: u8, conqueror: &str, socket: u32) -> Result<JewelKind, BuildError> {
        let kind = JewelKind::find(self.doc.game, jewel_type)?;
        let node = (self.tree.node(socket))
            .ok_or_else(|| not_found(format_args!("passive node {socket}")))?;
        if !Sockets::accepts(self.doc.game, &self.game_data.data, node) {
            return Err(not_a_socket(socket));
        }
        if !kind.has_conqueror(conqueror) {
            return Err(BuildError::InvalidInput(format!(
                "{conqueror:?} is not a conqueror of {}",
                kind.name()
            )));
        }
        Ok(kind)
    }
}

/// Name line of an item: the first line after the `Rarity:` line.
fn item_name(text: &str) -> Option<&str> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.find(|line| line.starts_with("Rarity:"))?;
    lines.next()
}

fn jewel_type_option(kind: JewelKind, data: &GameDataBundle) -> TimelessJewelTypeOption {
    let searchable = kind.is_searchable(data);
    let (seed_min, seed_max, seed_step) = kind.item_seed_range();
    TimelessJewelTypeOption {
        id: kind.id(),
        name: kind.name().to_owned(),
        item_name: kind.item_name().to_owned(),
        seed_min,
        seed_max,
        seed_step,
        conquerors: kind
            .conquerors(data)
            .into_iter()
            .map(|conqueror| TimelessConquerorOption {
                variant_text: match &conqueror.keystone {
                    Some(keystone) => format!("{} ({keystone})", conqueror.name),
                    None => conqueror.name.clone(),
                },
                name: conqueror.name,
                keystone: conqueror.keystone,
                searchable,
            })
            .collect(),
    }
}

/// The passives of `ids`, sorted by name, as upstream sorts the protect list.
fn by_name(tree: &PassiveTreeData, ids: impl Iterator<Item = u32>) -> Vec<TimelessNodeOption> {
    let mut options: Vec<TimelessNodeOption> = ids
        .filter_map(|id| {
            tree.node(id).map(|node| TimelessNodeOption {
                node_id: id,
                name: node.name.clone(),
            })
        })
        .collect();
    options.sort_by(|a, b| a.name.cmp(&b.name).then(a.node_id.cmp(&b.node_id)));
    options
}

/// Allocated notables of the active ascendancy (`setAllocatedNodes` of Reclaimed Malevolence). No
/// jewel of `PoE` 2 changes them.
fn ascendancy_notables(context: &FinderContext<'_>) -> Vec<TimelessNodeOption> {
    if context.doc.game == Game::Poe2 {
        return Vec::new();
    }
    let Some(ascendancy) = active_ascendancy(context.tree, context.spec) else {
        return Vec::new();
    };
    let notables = context.spec.nodes.iter().copied().filter(|&id| {
        context.tree.node(id).is_some_and(|node| {
            node.kind == NodeKind::Notable && node.ascendancy_name.as_deref() == Some(ascendancy)
        })
    });
    by_name(context.tree, notables)
}

/// The sockets that can hold a timeless jewel, in node id order.
fn socket_options(context: &FinderContext<'_>) -> Vec<TimelessSocketOption> {
    let (tree, data, game) = (context.tree, &context.game_data.data, context.doc.game);
    let areas = Sockets::new(game, data, tree);
    let allocated = |id: u32| context.spec.nodes.contains(&id);
    let mut sockets: Vec<_> = tree
        .nodes
        .iter()
        .filter(|node| Sockets::accepts(game, data, node))
        .map(|socket| {
            let notables = areas.notables(socket.id);
            let area = areas.area_name(socket.id);
            TimelessSocketOption {
                node_id: socket.id,
                label: match area {
                    Some(area) => format!("Jewel Socket {} ({area})", socket.id),
                    None => format!("Jewel Socket {}", socket.id),
                },
                allocated: allocated(socket.id),
                notables_in_radius: notables.len(),
                allocated_notables_in_radius: notables.iter().filter(|&&id| allocated(id)).count(),
                allocated_notables: by_name(
                    tree,
                    notables.iter().copied().filter(|&id| allocated(id)),
                ),
                current_jewel: context
                    .spec
                    .sockets
                    .get(&socket.id)
                    .and_then(|item_id| context.doc.items.iter().find(|item| item.id == *item_id))
                    .and_then(|item| item_name(&item.text))
                    .map(str::to_owned),
            }
        })
        .collect();
    sockets.sort_by_key(|socket| socket.node_id);
    sockets
}
