//! Crucible node modifiers and their eligibility tags from `PoE` 1.

use serde::{Deserialize, Serialize};

/// Upstream Crucible data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrucibleCatalog {
    /// Modifiers in dropdown order.
    pub mods: Vec<CrucibleMod>,
    /// Unique titles that gain the caster tag.
    pub caster_uniques: Vec<String>,
    /// Unique titles that gain the minion tag.
    pub minion_uniques: Vec<String>,
}

/// One selectable Crucible node modifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrucibleMod {
    /// Upstream modifier ID.
    pub id: String,
    /// Tier displayed by upstream.
    pub tier: u8,
    /// One-based node positions that can hold this modifier.
    pub locations: Vec<usize>,
    /// Modifier text lines.
    pub lines: Vec<String>,
    /// Tags written to the item.
    pub tags: Vec<String>,
    /// Ordered spawn weight keys and values.
    pub weights: Vec<(String, u32)>,
}
