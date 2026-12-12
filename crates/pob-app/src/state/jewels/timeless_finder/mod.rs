//! Timeless jewel seed finder (`FindTimelessJewel` in `TreeTab.lua`): the catalog of jewel
//! types, sockets, and searchable Legion passives, the parallel seed search, and the jewel that
//! a found seed makes.

mod fallback;
mod score;
mod search;
mod totals;
mod types;

#[cfg(test)]
mod fallback_tests;
#[cfg(test)]
mod node_filter_tests;
#[cfg(test)]
mod rolls_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod totals_tests;
#[cfg(test)]
mod validation_tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};
use pob_poe1::calc::{
    TimelessJewelKind, TreeGeometry, active_ascendancy, is_child_expansion_socket,
    timeless_jewel_kind, timeless_jewel_kinds, timeless_radius_nodes_with,
};

pub use fallback::TimelessFallbackSnapshot;
pub use search::TimelessSeedSearchSnapshot;
pub use types::{
    ApplyTimelessSeedRequest, TimelessConquerorOption, TimelessFallbackWeightsRequest,
    TimelessFinderCatalog, TimelessJewelTypeOption, TimelessMatchedNode, TimelessModFilter,
    TimelessModOption, TimelessNodeOption, TimelessSeedApplied, TimelessSeedMatch,
    TimelessSeedSearchRequest, TimelessSeedSearchResult, TimelessSocketOption,
};

use totals::{TotalStat, total_stat};

use crate::evaluate::active_spec;
use crate::state::edit::{active_spec_mut, not_found};
use crate::state::items::{new_raw_item, next_item_id};
use crate::state::passive::spec_and_tree;
use crate::{AppError, AppState, GameBundle};

/// Maximum number of search results.
const MAX_RESULTS: usize = 50;

/// The `PoE` 1 build, bundle, spec, and tree of the active build.
struct FinderContext<'a> {
    doc: &'a BuildDocument,
    bundle: &'a GameBundle,
    spec: &'a TreeSpec,
    tree: &'a PassiveTreeData,
}

impl AppState {
    fn finder_context(&self) -> Result<FinderContext<'_>, AppError> {
        let doc = self.active_build_ref()?;
        if doc.game != Game::Poe1 {
            return Err(AppError::InvalidInput(
                "the timeless jewel finder needs a Path of Exile 1 build".to_owned(),
            ));
        }
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let (spec, tree) = spec_and_tree(doc, bundle)?;
        Ok(FinderContext {
            doc,
            bundle,
            spec,
            tree,
        })
    }

    /// Returns the timeless jewel types, the jewel sockets of the active tree, and the
    /// searchable Legion passives of `jewel_type`.
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build is imported, its game data is not loaded, it has no
    /// passive spec, or `jewel_type` is not 1 to 11.
    pub fn timeless_finder_catalog(
        &self,
        jewel_type: u8,
    ) -> Result<TimelessFinderCatalog, AppError> {
        let context = self.finder_context()?;
        let selected = jewel_kind(jewel_type)?;
        let data = &context.bundle.data;
        Ok(TimelessFinderCatalog {
            jewel_types: timeless_jewel_kinds()
                .iter()
                .map(|kind| jewel_type_option(kind, data))
                .collect(),
            sockets: socket_options(&context),
            ascendancy_notables: ascendancy_notables(&context),
            searchable_mods: searchable_mods(selected, data),
        })
    }

    /// Adds the unique timeless jewel of `request` to the item list and puts it into the socket
    /// when the active spec allocates the socket. With `replace_existing`, a jewel of the same
    /// unique in the socket changes in place. The change is one undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build is imported, its game data is not loaded, it has no
    /// passive spec, the jewel type, conqueror, or seed is not valid, or the node is not a jewel
    /// socket of the tree.
    pub fn apply_timeless_seed(
        &mut self,
        request: &ApplyTimelessSeedRequest,
    ) -> Result<TimelessSeedApplied, AppError> {
        let context = self.finder_context()?;
        let kind = jewel_kind(request.jewel_type)?;
        validate_socket(context.tree, request.socket_node_id)?;
        validate_conqueror(kind, &request.conqueror)?;
        let (min, max, step) = kind.item_seed_range();
        if !(min..=max).contains(&request.seed) || !(request.seed - min).is_multiple_of(step) {
            return Err(AppError::InvalidInput(format!(
                "{} seeds are {min} to {max} in steps of {step}",
                kind.name
            )));
        }
        let text = kind.item_text(request.seed, &request.conqueror);
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
            let socket = request.socket_node_id;
            let socketed = spec.nodes.contains(&socket);
            let replaced = spec.sockets.get(&socket).copied().filter(|id| {
                request.replace_existing
                    && doc
                        .items
                        .iter()
                        .any(|item| item.id == *id && item_name(&item.text) == Some(kind.item_name))
            });
            let item_id = replaced.unwrap_or_else(|| next_item_id(doc));
            let item = new_raw_item(item_id, &text);
            match doc.items.iter_mut().find(|item| item.id == item_id) {
                Some(existing) => *existing = item,
                None => doc.items.push(item),
            }
            if socketed {
                let spec = active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))?;
                spec.sockets.retain(|_, held| *held != item_id);
                spec.sockets.insert(socket, item_id);
            }
            Ok(TimelessSeedApplied { item_id, socketed })
        })
    }
}

fn jewel_kind(jewel_type: u8) -> Result<&'static TimelessJewelKind, AppError> {
    timeless_jewel_kind(jewel_type).ok_or_else(|| {
        AppError::InvalidInput(format!("timeless jewel type {jewel_type} is not 1 to 11"))
    })
}

/// The Legion passives that a search can look for. A total filter comes first and replaces the
/// additions to its stat (`ignoredMods`).
fn searchable_mods(kind: &TimelessJewelKind, data: &GameDataBundle) -> Vec<TimelessModOption> {
    let total = total_stat(kind.id);
    let mods = kind
        .searchable_mods(&data.legion)
        .into_iter()
        .filter(|found| total.is_none_or(|total| !total.has_member(&found.def.id)))
        .map(|found| TimelessModOption {
            id: found.def.id.clone(),
            name: found.def.name.clone(),
            stat_lines: found.def.stat_lines.clone(),
            is_replacement: found.replaces,
        });
    total
        .map(TotalStat::option)
        .into_iter()
        .chain(mods)
        .collect()
}

fn validate_socket(tree: &PassiveTreeData, socket: u32) -> Result<(), AppError> {
    match tree.node(socket) {
        Some(node)
            if node.kind == NodeKind::JewelSocket
                && node.ascendancy_name.is_none()
                && !is_child_expansion_socket(socket) =>
        {
            Ok(())
        }
        Some(_) => Err(AppError::InvalidInput(format!(
            "node {socket} is not a base-tree jewel socket"
        ))),
        None => Err(not_found(format_args!("passive node {socket}"))),
    }
}

fn validate_conqueror(kind: &TimelessJewelKind, conqueror: &str) -> Result<(), AppError> {
    if kind.has_conqueror(conqueror) {
        Ok(())
    } else {
        Err(AppError::InvalidInput(format!(
            "{conqueror:?} is not a conqueror of {}",
            kind.name
        )))
    }
}

/// Name line of an item: the first line after the `Rarity:` line.
fn item_name(text: &str) -> Option<&str> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.find(|line| line.starts_with("Rarity:"))?;
    lines.next()
}

fn jewel_type_option(kind: &TimelessJewelKind, data: &GameDataBundle) -> TimelessJewelTypeOption {
    let lut_available = data.timeless.has_table(kind.id);
    let (seed_min, seed_max, seed_step) = kind.item_seed_range();
    TimelessJewelTypeOption {
        id: kind.id,
        name: kind.name.to_owned(),
        item_name: kind.item_name.to_owned(),
        seed_min,
        seed_max,
        seed_step,
        conquerors: kind
            .conquerors(&data.legion)
            .into_iter()
            .map(|conqueror| TimelessConquerorOption {
                variant_text: match &conqueror.keystone {
                    Some(keystone) => format!("{} ({keystone})", conqueror.name),
                    None => conqueror.name.clone(),
                },
                name: conqueror.name,
                keystone: conqueror.keystone,
                lut_available,
            })
            .collect(),
    }
}

/// Upstream area name for the three fixed base-tree sockets, otherwise the nearest keystone in
/// Large radius (`TreeTab.lua:1325-1345`).
fn socket_area_name<'a>(
    geometry: &TreeGeometry,
    socket_id: u32,
    radius: &[&'a TreeNode],
) -> Option<&'a str> {
    let fixed = match socket_id {
        26725 => Some("Marauder"),
        54127 => Some("Duelist"),
        7960 => Some("Templar/Witch"),
        _ => None,
    };
    fixed.or_else(|| {
        radius
            .iter()
            .filter(|node| node.kind == NodeKind::Keystone)
            .filter_map(|node| Some((geometry.distance_squared(socket_id, node.id)?, node)))
            .min_by(|(da, a), (db, b)| da.total_cmp(db).then_with(|| a.id.cmp(&b.id)))
            .map(|(_, node)| node.name.as_str())
    })
}

/// Base-tree jewel sockets outside ascendancies and cluster subgraphs, in node id order.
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

/// Allocated notables of the active ascendancy (`setAllocatedNodes` of Reclaimed Malevolence).
fn ascendancy_notables(context: &FinderContext<'_>) -> Vec<TimelessNodeOption> {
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

fn socket_options(context: &FinderContext<'_>) -> Vec<TimelessSocketOption> {
    let tree = context.tree;
    let geometry = TreeGeometry::new(tree);
    let allocated = |id: u32| context.spec.nodes.contains(&id);
    let mut sockets: Vec<_> = tree
        .nodes
        .iter()
        .filter(|node| {
            node.kind == NodeKind::JewelSocket
                && node.ascendancy_name.is_none()
                && !is_child_expansion_socket(node.id)
        })
        .map(|socket| {
            let radius: Vec<_> = timeless_radius_nodes_with(&geometry, tree, socket.id)
                .into_iter()
                .filter_map(|id| tree.node(id))
                .collect();
            let notables: Vec<u32> = radius
                .iter()
                .filter(|node| node.kind == NodeKind::Notable)
                .map(|node| node.id)
                .collect();
            let area = socket_area_name(&geometry, socket.id, &radius);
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
