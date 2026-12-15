//! `PoE` 1 vestigial implicit modifiers (`Data/Vestigial.lua` + `Data/ModItemExclusive.lua`).

use serde::{Deserialize, Serialize};

/// One vestigial implicit modifier that can be added to a core-drop unique armour or shield.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VestigialModDef {
    /// Upstream modifier ID (for example `DivergentMaximumFrenzyChargesUniqueBootsStrDex2`).
    pub id: String,
    /// Unique item title this vestigial implicit originates from.
    pub unique_title: String,
    /// Upstream modifier group.
    pub group: String,
    /// Modifier text lines.
    pub lines: Vec<String>,
    /// Semantic modifier tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mod_tags: Vec<String>,
}
