//! Path of Exile atlas passive tree document model, validation, share-link/share-code conversion,
//! and planner rules.

mod error;
pub mod planner;

pub use error::AtlasError;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use pob_core::Game;
use pob_core::tree_url::{
    DecodedAtlasCode, DecodedAtlasMaster, DecodedAtlasUrl, MAX_ATLAS_MASTER_POINTS, TreeUrlError,
    decode_atlas_code, decode_atlas_url, encode_atlas_code, encode_atlas_url,
};
use pob_data_gen::tree::AtlasVariant as DataAtlasVariant;
use serde::{Deserialize, Serialize};

/// Maximum number of loadouts in one [`AtlasTree`] document.
pub const MAX_LOADOUTS: usize = 3;

/// Maximum number of Atlas Master keystones a single `PoE 2` [`AtlasLoadout`] may select.
pub const MAX_MASTER_POINTS: usize = MAX_ATLAS_MASTER_POINTS;

/// Atlas passive tree ruleset variant.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum AtlasVariant {
    /// Standard and current-league atlas passive tree.
    #[default]
    Standard,
    /// Ruthless atlas passive tree (`PoE 1` only).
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

/// Selected Atlas Master and Master keystones for a `PoE 2` [`AtlasLoadout`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasMasterPicks {
    /// Master ID from `AtlasClassPassiveClasses` (for example `"Doryani"`).
    pub master: String,
    /// Selected keystone IDs from `AtlasClassPassives`, stored in deterministic ascending order.
    #[serde(default)]
    pub keystones: BTreeSet<String>,
}

impl AtlasMasterPicks {
    /// Creates a Master selection with no allocated keystones.
    #[must_use]
    pub fn new(master: impl Into<String>) -> Self {
        Self {
            master: master.into(),
            keystones: BTreeSet::new(),
        }
    }

    /// Validates that `master` and each keystone ID are non-empty and at most
    /// [`MAX_MASTER_POINTS`] keystones are selected.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError`] if `master` or any keystone ID is empty, or if more than
    /// [`MAX_MASTER_POINTS`] keystones are selected.
    pub fn validate(&self, loadout_index: usize) -> Result<(), AtlasError> {
        if self.master.trim().is_empty() {
            return Err(AtlasError::EmptyMasterId {
                loadout: loadout_index,
            });
        }
        if self.keystones.len() > MAX_MASTER_POINTS {
            return Err(AtlasError::TooManyMasterKeystones {
                loadout: loadout_index,
                count: self.keystones.len(),
                max: MAX_MASTER_POINTS,
            });
        }
        if self.keystones.iter().any(|id| id.trim().is_empty()) {
            return Err(AtlasError::EmptyMasterKeystoneId {
                loadout: loadout_index,
            });
        }
        Ok(())
    }
}

impl From<&AtlasMasterPicks> for DecodedAtlasMaster {
    fn from(picks: &AtlasMasterPicks) -> Self {
        Self {
            master: picks.master.clone(),
            keystones: picks.keystones.iter().cloned().collect(),
        }
    }
}

impl From<&DecodedAtlasMaster> for AtlasMasterPicks {
    fn from(decoded: &DecodedAtlasMaster) -> Self {
        Self {
            master: decoded.master.clone(),
            keystones: decoded.keystones.iter().cloned().collect(),
        }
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
    /// Selected `PoE 2` Atlas Master and keystones. Omitted when `None` so `PoE 1` JSON stays
    /// unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<AtlasMasterPicks>,
}

impl AtlasLoadout {
    /// Creates an empty loadout with the given `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            nodes: BTreeSet::new(),
            choices: BTreeMap::new(),
            master: None,
        }
    }

    /// Validates that every choice entry references an allocated node in `self.nodes` and that
    /// any Master selection obeys document limits.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::ChoiceNodeNotAllocated`] if any key in `self.choices` is not in
    /// `self.nodes`, or a Master validation error if `self.master` is invalid.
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
        if let Some(master) = &self.master {
            master.validate(loadout_index)?;
        }
        Ok(())
    }

    /// Builds a validated loadout from a decoded `PoE 1` atlas skill tree link.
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
            master: None,
        };
        loadout.validate(0)?;
        Ok(loadout)
    }

    fn sorted_nodes_and_choices(&self) -> (Vec<u32>, Vec<(u32, u32)>) {
        (
            self.nodes.iter().copied().collect(),
            self.choices
                .iter()
                .map(|(&node, &effect)| (node, effect))
                .collect(),
        )
    }

    /// Converts this loadout into a [`DecodedAtlasUrl`] payload ready for `PoE 1` link encoding.
    #[must_use]
    pub fn to_decoded_url(&self) -> DecodedAtlasUrl {
        let (nodes, choices) = self.sorted_nodes_and_choices();
        DecodedAtlasUrl { nodes, choices }
    }

    /// Decodes an official or regional `PoE 1` atlas URL (or bare code) into a validated loadout.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::TreeUrl`] if the link cannot be decoded, or
    /// [`AtlasError::ChoiceNodeNotAllocated`] if a choice references an unallocated node.
    pub fn decode_url(name: impl Into<String>, url: &str) -> Result<Self, AtlasError> {
        let decoded = decode_atlas_url(url)?;
        Self::from_decoded_url(name, &decoded)
    }

    /// Validates and encodes this loadout into an official `PoE 1` atlas skill tree URL.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::MasterNotSupported`] if this loadout has an Atlas Master selection,
    /// [`AtlasError::ChoiceNodeNotAllocated`] if a choice references an unallocated node, or
    /// [`AtlasError::TreeUrl`] if encoding fails.
    pub fn encode_url(&self) -> Result<String, AtlasError> {
        if self.master.is_some() {
            return Err(AtlasError::MasterNotSupported {
                loadout: 0,
                game: Game::Poe1,
            });
        }
        self.validate(0)?;
        Ok(encode_atlas_url(&self.to_decoded_url())?)
    }

    /// Builds a validated loadout from a decoded `pobrs-atlas:` share code.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::TreeUrl`] if `decoded.game` is not [`Game::Poe2`], or an
    /// [`AtlasError`] validation error if choices or Master picks are invalid.
    pub fn from_decoded_code(
        name: impl Into<String>,
        decoded: &DecodedAtlasCode,
    ) -> Result<Self, AtlasError> {
        if decoded.game != Game::Poe2 {
            return Err(TreeUrlError::UnsupportedAtlasCodeGame(1).into());
        }
        let loadout = Self {
            name: name.into(),
            nodes: decoded.nodes.iter().copied().collect(),
            choices: decoded.choices.iter().copied().collect(),
            master: decoded.master.as_ref().map(AtlasMasterPicks::from),
        };
        loadout.validate(0)?;
        Ok(loadout)
    }

    /// Converts this loadout and `tree_version` into a [`DecodedAtlasCode`] ready for encoding.
    #[must_use]
    pub fn to_decoded_code(&self, game: Game, tree_version: impl Into<String>) -> DecodedAtlasCode {
        let (nodes, choices) = self.sorted_nodes_and_choices();
        DecodedAtlasCode {
            game,
            tree_version: tree_version.into(),
            nodes,
            choices,
            master: self.master.as_ref().map(DecodedAtlasMaster::from),
        }
    }

    /// Decodes a `pobrs-atlas:` share code into its `(tree_version, AtlasLoadout)`.
    ///
    /// # Errors
    ///
    /// Returns [`AtlasError::TreeUrl`] if the share code cannot be decoded, or an [`AtlasError`]
    /// validation error if choices or Master picks are invalid.
    pub fn decode_code(name: impl Into<String>, code: &str) -> Result<(String, Self), AtlasError> {
        let decoded = decode_atlas_code(code)?;
        let loadout = Self::from_decoded_code(name, &decoded)?;
        Ok((decoded.tree_version, loadout))
    }

    /// Validates and encodes this `PoE 2` loadout with `tree_version` into a `pobrs-atlas:`
    /// share code.
    ///
    /// # Errors
    ///
    /// Returns an [`AtlasError`] if loadout validation or share-code encoding fails.
    pub fn encode_code(&self, tree_version: &str) -> Result<String, AtlasError> {
        self.validate(0)?;
        Ok(encode_atlas_code(
            &self.to_decoded_code(Game::Poe2, tree_version),
        )?)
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
    /// Target game (`Game::Poe1` or `Game::Poe2`).
    pub game: Game,
    /// Passive tree version identifier, such as `"3_30"` or `"1_0"`.
    pub tree_version: String,
    /// Standard or Ruthless ruleset variant (`PoE 2` supports [`AtlasVariant::Standard`] only).
    pub variant: AtlasVariant,
    /// Zero-based index of the active loadout within `loadouts`.
    pub active_loadout: usize,
    /// Loadouts in this document (`1..=3`).
    pub loadouts: Vec<AtlasLoadout>,
}

impl AtlasTree {
    /// Creates a new atlas tree for `game` with one empty loadout (`"Loadout 1"`).
    #[must_use]
    pub fn new(game: Game, tree_version: impl Into<String>, variant: AtlasVariant) -> Self {
        Self {
            game,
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
    /// Returns [`AtlasError`] if `PoE 2` uses a non-Standard variant, `tree_version` is empty,
    /// `loadouts` is empty or has more than [`MAX_LOADOUTS`] entries, `active_loadout` is out of
    /// bounds, a `PoE 1` loadout sets a Master, or any loadout fails validation.
    pub fn validate(&self) -> Result<(), AtlasError> {
        if self.game == Game::Poe2 && self.variant != AtlasVariant::Standard {
            return Err(AtlasError::UnsupportedVariant {
                game: self.game,
                variant: self.variant,
            });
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
            if self.game == Game::Poe1 && loadout.master.is_some() {
                return Err(AtlasError::MasterNotSupported {
                    loadout: idx,
                    game: self.game,
                });
            }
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
