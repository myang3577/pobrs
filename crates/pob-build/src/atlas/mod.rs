//! Path of Exile atlas passive tree document model, validation, share-link conversion, and
//! planner rules.

pub mod planner;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use pob_core::Game;
use pob_core::tree_url::{DecodedAtlasUrl, TreeUrlError, decode_atlas_url, encode_atlas_url};
use pob_data_gen::tree::AtlasVariant as DataAtlasVariant;
use serde::{Deserialize, Serialize};

/// Maximum number of loadouts in one [`AtlasTree`] document.
pub const MAX_LOADOUTS: usize = 3;

/// Atlas passive tree ruleset variant.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum AtlasVariant {
    /// Standard and current-league atlas passive tree.
    #[default]
    Standard,
    /// Ruthless atlas passive tree.
    Ruthless,
}

impl AtlasVariant {
    /// Returns the canonical lowercase identifier for the variant.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Ruthless => "ruthless",
        }
    }

    /// Returns the human-readable display name for the variant.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Ruthless => "Ruthless",
        }
    }
}

impl fmt::Display for AtlasVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error returned when parsing an unknown [`AtlasVariant`] identifier.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown atlas variant '{0}': expected 'standard' or 'ruthless'")]
pub struct ParseAtlasVariantError(String);

impl FromStr for AtlasVariant {
    type Err = ParseAtlasVariantError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "standard" => Ok(Self::Standard),
            "ruthless" => Ok(Self::Ruthless),
            other => Err(ParseAtlasVariantError(other.to_owned())),
        }
    }
}

impl From<AtlasVariant> for DataAtlasVariant {
    fn from(variant: AtlasVariant) -> Self {
        match variant {
            AtlasVariant::Standard => Self::Standard,
            AtlasVariant::Ruthless => Self::Ruthless,
        }
    }
}

impl From<DataAtlasVariant> for AtlasVariant {
    fn from(variant: DataAtlasVariant) -> Self {
        match variant {
            DataAtlasVariant::Standard => Self::Standard,
            DataAtlasVariant::Ruthless => Self::Ruthless,
        }
    }
}

/// Errors returned when validating, serializing, converting, or editing an [`AtlasTree`].
#[derive(Debug, thiserror::Error)]
pub enum AtlasError {
    /// The atlas document targets a game not yet supported.
    #[error("atlas passive trees are not supported for {}", .0.display_name())]
    UnsupportedGame(Game),
    /// The atlas document has an empty tree version string.
    #[error("atlas tree version is empty")]
    EmptyTreeVersion,
    /// The atlas document contains no loadouts.
    #[error("atlas tree must contain at least one loadout")]
    NoLoadouts,
    /// The atlas document contains more than [`MAX_LOADOUTS`] loadouts.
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
    /// JSON serialization or deserialization failed.
    #[error("invalid atlas JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Atlas share-link encoding or decoding failed.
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

/// One loadout within an [`AtlasTree`] document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasLoadout {
    /// User-visible loadout label.
    pub name: String,
    /// Allocated atlas passive node IDs, stored in deterministic ascending order.
    #[serde(default)]
    pub nodes: BTreeSet<u32>,
    /// Selected choice effects keyed by allocated node ID (`node_id -> effect_id`).
    #[serde(default)]
    pub choices: BTreeMap<u32, u32>,
}

impl AtlasLoadout {
    /// Creates an empty loadout with the given `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            nodes: BTreeSet::new(),
            choices: BTreeMap::new(),
        }
    }

    /// Validates that every choice entry references an allocated node in `self.nodes`.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::ChoiceNodeNotAllocated`] if any key in `self.choices` is not in
    /// `self.nodes`.
    pub fn validate(&self, loadout_index: usize) -> Result<(), AtlasError> {
        for (&node, &effect) in &self.choices {
            if !self.nodes.contains(&node) {
                return Err(AtlasError::ChoiceNodeNotAllocated {
                    loadout: loadout_index,
                    node,
                    effect,
                });
            }
        }
        Ok(())
    }

    /// Builds a validated loadout from a decoded atlas skill tree link.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::ChoiceNodeNotAllocated`] if the decoded link selects a choice on a
    /// node that is not in its allocated node list.
    pub fn from_decoded_url(
        name: impl Into<String>,
        decoded: &DecodedAtlasUrl,
    ) -> Result<Self, AtlasError> {
        let loadout = Self {
            name: name.into(),
            nodes: decoded.nodes.iter().copied().collect(),
            choices: decoded.choices.iter().copied().collect(),
        };
        loadout.validate(0)?;
        Ok(loadout)
    }

    /// Converts this loadout into a [`DecodedAtlasUrl`] payload ready for link encoding.
    #[must_use]
    pub fn to_decoded_url(&self) -> DecodedAtlasUrl {
        DecodedAtlasUrl {
            nodes: self.nodes.iter().copied().collect(),
            choices: self
                .choices
                .iter()
                .map(|(&node, &effect)| (node, effect))
                .collect(),
        }
    }

    /// Decodes an official or regional atlas URL (or bare code) into a validated loadout.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::TreeUrl`] if the link cannot be decoded, or
    /// [`AtlasError::ChoiceNodeNotAllocated`] if a choice references an unallocated node.
    pub fn decode_url(name: impl Into<String>, url: &str) -> Result<Self, AtlasError> {
        let decoded = decode_atlas_url(url)?;
        Self::from_decoded_url(name, &decoded)
    }

    /// Validates and encodes this loadout into an official atlas skill tree URL.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::ChoiceNodeNotAllocated`] if a choice references an unallocated node,
    /// or [`AtlasError::TreeUrl`] if encoding fails.
    pub fn encode_url(&self) -> Result<String, AtlasError> {
        self.validate(0)?;
        Ok(encode_atlas_url(&self.to_decoded_url())?)
    }
}

impl From<&AtlasLoadout> for DecodedAtlasUrl {
    fn from(loadout: &AtlasLoadout) -> Self {
        loadout.to_decoded_url()
    }
}

/// A saved Path of Exile atlas passive tree document.
///
/// The document name is its file name in the atlas store, as builds use their file name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasTree {
    /// Game variant (`Game::Poe1` only for now).
    pub game: Game,
    /// Passive tree version identifier, such as `"3_30"`.
    pub tree_version: String,
    /// Standard or Ruthless ruleset variant.
    pub variant: AtlasVariant,
    /// Zero-based index of the active loadout within `loadouts`.
    pub active_loadout: usize,
    /// Loadouts in this document (`1..=3`).
    pub loadouts: Vec<AtlasLoadout>,
}

impl AtlasTree {
    /// Creates a new Path of Exile 1 atlas tree with one empty loadout (`"Loadout 1"`).
    #[must_use]
    pub fn new(tree_version: impl Into<String>, variant: AtlasVariant) -> Self {
        Self {
            game: Game::Poe1,
            tree_version: tree_version.into(),
            variant,
            active_loadout: 0,
            loadouts: vec![AtlasLoadout::new("Loadout 1")],
        }
    }

    /// Returns the active loadout, if `active_loadout` is in bounds.
    #[must_use]
    pub fn active(&self) -> Option<&AtlasLoadout> {
        self.loadouts.get(self.active_loadout)
    }

    /// Returns a mutable reference to the active loadout, if `active_loadout` is in bounds.
    #[must_use]
    pub fn active_mut(&mut self) -> Option<&mut AtlasLoadout> {
        self.loadouts.get_mut(self.active_loadout)
    }

    /// Number of allocated passive points in the active loadout.
    #[must_use]
    pub fn allocated_points(&self) -> usize {
        self.active().map_or(0, |loadout| loadout.nodes.len())
    }

    /// Validates all document invariants.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError`] if `game` is not `Game::Poe1`, `tree_version` is empty, `loadouts`
    /// is empty or has more than [`MAX_LOADOUTS`] entries, `active_loadout` is out of bounds, or
    /// any loadout selects a choice on an unallocated node.
    pub fn validate(&self) -> Result<(), AtlasError> {
        if self.game != Game::Poe1 {
            return Err(AtlasError::UnsupportedGame(self.game));
        }
        if self.tree_version.trim().is_empty() {
            return Err(AtlasError::EmptyTreeVersion);
        }
        if self.loadouts.is_empty() {
            return Err(AtlasError::NoLoadouts);
        }
        if self.loadouts.len() > MAX_LOADOUTS {
            return Err(AtlasError::TooManyLoadouts {
                count: self.loadouts.len(),
                max: MAX_LOADOUTS,
            });
        }
        if self.active_loadout >= self.loadouts.len() {
            return Err(AtlasError::InvalidActiveLoadout {
                index: self.active_loadout,
                count: self.loadouts.len(),
            });
        }
        for (idx, loadout) in self.loadouts.iter().enumerate() {
            loadout.validate(idx)?;
        }
        Ok(())
    }

    /// Validates and serializes this document as deterministic pretty JSON.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError`] if validation or JSON serialization fails.
    pub fn to_json(&self) -> Result<String, AtlasError> {
        self.validate()?;
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserializes an atlas tree document from JSON and validates its invariants.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError`] if the JSON is malformed or fails validation.
    pub fn from_json(json: &str) -> Result<Self, AtlasError> {
        let tree: Self = serde_json::from_str(json)?;
        tree.validate()?;
        Ok(tree)
    }
}

#[cfg(test)]
mod tests;
