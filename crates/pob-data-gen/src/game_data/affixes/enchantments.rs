//! `PoE` 1 enchantments exported by skill and by source (`Data/Enchantment*.lua`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One enchantment source in upstream `data.enchantmentSource` display order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnchantmentSourceDef {
    /// Source key used in upstream enchantment tables (for example `ENDGAME` or `HARVEST`).
    pub id: String,
    /// Display label shown in the Enchant Item dialog (for example `Eternal Labyrinth`).
    pub label: String,
}

/// Structured `PoE` 1 enchantments matching upstream `data.enchantmentSource` and
/// `data.enchantments`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnchantmentCatalog {
    /// Enchantment sources in upstream dropdown order.
    pub sources: Vec<EnchantmentSourceDef>,
    /// Helmet enchantments keyed by active skill name, then source ID.
    pub helmet: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Non-helmet enchantments keyed by base item type (for example `Boots`, `Flask`, `Bow`),
    /// then source ID.
    pub by_type: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}
