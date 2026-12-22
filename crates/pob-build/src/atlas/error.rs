//! Error type for atlas passive tree document validation, codecs, and planner edits.

use pob_core::Game;
use pob_core::tree_url::TreeUrlError;

use super::AtlasVariant;

/// Errors returned when validating, serializing, converting, or editing an [`super::AtlasTree`].
#[derive(Debug, thiserror::Error)]
pub enum AtlasError {
    /// The atlas variant is not supported for the document's game (for example `PoE 2` Ruthless).
    #[error("atlas variant '{variant}' is not supported for {}", game.display_name())]
    UnsupportedVariant {
        /// Document game.
        game: Game,
        /// Rejected atlas variant.
        variant: AtlasVariant,
    },
    /// The atlas document has an empty tree version string.
    #[error("atlas tree version is empty")]
    EmptyTreeVersion,
    /// The atlas document contains no loadouts.
    #[error("atlas tree must contain at least one loadout")]
    NoLoadouts,
    /// The atlas document contains more than [`super::MAX_LOADOUTS`] loadouts.
    #[error("atlas tree has {count} loadouts, exceeding the maximum of {max}")]
    TooManyLoadouts {
        /// Actual loadout count.
        count: usize,
        /// Maximum allowed loadout count.
        max: usize,
    },
    /// `active_loadout` points outside `loadouts`.
    #[error("active loadout index {index} is out of bounds for {count} loadouts")]
    InvalidActiveLoadout {
        /// Requested active loadout index.
        index: usize,
        /// Number of loadouts in the document.
        count: usize,
    },
    /// A loadout selects a choice effect on a node that is not allocated.
    #[error("loadout {loadout} selects choice effect {effect} on unallocated node {node}")]
    ChoiceNodeNotAllocated {
        /// Zero-based loadout index.
        loadout: usize,
        /// Node ID that is missing from `nodes`.
        node: u32,
        /// Choice effect ID assigned to `node`.
        effect: u32,
    },
    /// A loadout sets an Atlas Master for a game that does not support Atlas Masters.
    #[error("loadout {loadout} sets an atlas master, which is not supported for {}", game.display_name())]
    MasterNotSupported {
        /// Zero-based loadout index.
        loadout: usize,
        /// Document game.
        game: Game,
    },
    /// A loadout's Atlas Master selection has an empty master ID.
    #[error("loadout {loadout} has an empty atlas master ID")]
    EmptyMasterId {
        /// Zero-based loadout index.
        loadout: usize,
    },
    /// A loadout's Atlas Master selection contains an empty keystone ID.
    #[error("loadout {loadout} has an empty atlas master keystone ID")]
    EmptyMasterKeystoneId {
        /// Zero-based loadout index.
        loadout: usize,
    },
    /// A loadout selects more than [`super::MAX_MASTER_POINTS`] Atlas Master keystones.
    #[error(
        "loadout {loadout} selects {count} atlas master keystones, exceeding the maximum of {max}"
    )]
    TooManyMasterKeystones {
        /// Zero-based loadout index.
        loadout: usize,
        /// Actual selected keystone count.
        count: usize,
        /// Maximum allowed keystone count.
        max: usize,
    },
    /// JSON serialization or deserialization failed.
    #[error("invalid atlas JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Atlas share-link or share-code encoding or decoding failed.
    #[error(transparent)]
    TreeUrl(#[from] TreeUrlError),
    /// A planner operation referenced a node ID not present in the atlas tree data.
    #[error("atlas node {0} does not exist in tree")]
    UnknownNode(u32),
    /// An atlas link or loadout referenced node IDs not present in the atlas tree data.
    #[error("{}", format_unknown_nodes(.0))]
    UnknownNodes(Vec<u32>),
    /// A planner operation attempted to allocate a decorative mastery marker.
    #[error("atlas node {0} is a decorative mastery and cannot be allocated")]
    DecorativeMastery(u32),
    /// A planner operation attempted to allocate a node with no valid path from the allocated set.
    #[error("atlas node {0} is not reachable from the allocated tree")]
    UnreachableNode(u32),
    /// A planner operation attempted to refund the free atlas start node.
    #[error("atlas start node {0} cannot be refunded")]
    CannotRefundStartNode(u32),
    /// A choice operation targeted a node that offers no choices.
    #[error("atlas node {0} is not a choice node")]
    NotAChoiceNode(u32),
    /// A choice operation targeted a node that is not currently allocated.
    #[error("atlas node {0} is not allocated")]
    NodeNotAllocated(u32),
    /// A choice operation specified an effect ID not offered by the choice node.
    #[error("atlas choice node {node} has no effect {effect}")]
    InvalidChoiceEffect {
        /// Choice node ID.
        node: u32,
        /// Rejected effect ID.
        effect: u32,
    },
    /// A Master operation or loadout referenced a Master ID not present in the atlas tree data.
    #[error("atlas master '{0}' does not exist in tree")]
    UnknownMaster(String),
    /// A Master operation or loadout referenced a keystone ID not offered by the selected Master.
    #[error("atlas master '{master}' has no keystone '{keystone}'")]
    UnknownMasterKeystone {
        /// Master ID.
        master: String,
        /// Rejected keystone ID.
        keystone: String,
    },
    /// A Master keystone operation ran while no Atlas Master was selected.
    #[error("no atlas master is selected")]
    NoMasterSelected,
    /// A loadout name was empty or contained only whitespace.
    #[error("atlas loadout name is empty")]
    EmptyLoadoutName,
    /// A delete operation attempted to remove the only remaining loadout.
    #[error("atlas tree must keep at least one loadout")]
    CannotDeleteLastLoadout,
    /// A loadout operation referenced an index outside `loadouts`.
    #[error("loadout index {index} is out of bounds for {count} loadouts")]
    LoadoutOutOfBounds {
        /// Requested loadout index.
        index: usize,
        /// Number of loadouts in the document.
        count: usize,
    },
}

/// Formats one or more unknown atlas node IDs for [`AtlasError::UnknownNodes`].
fn format_unknown_nodes(ids: &[u32]) -> String {
    let list = ids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    if ids.len() == 1 {
        format!("unknown atlas node ID: {list}")
    } else {
        format!("unknown atlas node IDs: {list}")
    }
}
