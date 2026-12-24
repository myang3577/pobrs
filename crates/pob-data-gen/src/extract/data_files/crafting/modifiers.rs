//! Modifier limits by rarity, and the families and added tags of modifiers.

use std::collections::{BTreeMap, BTreeSet};

use pob_game_files::{DatRow, DatTable};

use super::client::{Client, id, ids, row};
use crate::crafting::{CraftMod, ModLimits, RarityLimits};
use crate::extract::tables::{col_int, col_key, col_key_list, col_str, index_by_str};

/// Extracts the modifier limits of magic and rare items.
pub(super) fn rarity_limits(client: &Client<'_>) -> Result<RarityLimits, String> {
    // The `PoE` 2 client has no value for the last column of the layout.
    let rarities = client.table_prefix("Rarity", 7)?;
    let rows = index_by_str(&rarities, "Id")?;
    let limits = |id: &str| -> Result<ModLimits, String> {
        let key = *rows
            .get(id)
            .ok_or_else(|| format!("Rarity has no row {id}"))?;
        let rarity = row(&rarities, key, "Rarity")?;
        let count = |column| {
            let value = col_int(rarity, column)?;
            u8::try_from(value).map_err(|_| format!("{id} has {value} as {column}"))
        };
        Ok(ModLimits {
            min_mods: count("MinMods")?,
            max_mods: count("MaxMods")?,
            max_prefixes: count("MaxPrefix")?,
            max_suffixes: count("MaxSuffix")?,
        })
    };
    Ok(RarityLimits {
        magic: limits("Magic")?,
        rare: limits("Rare")?,
    })
}

/// The `Mods` rows by `Id`.
pub(super) struct Modifiers {
    mods: DatTable,
    families: DatTable,
    tags: DatTable,
    types: DatTable,
}

impl Modifiers {
    pub(super) fn load(client: &Client<'_>) -> Result<Self, String> {
        Ok(Self {
            mods: client.table("Mods")?,
            families: client.table("ModFamily")?,
            tags: client.table("Tags")?,
            types: client.table("ModType")?,
        })
    }

    /// The crafting facts of each modifier of `mod_ids`.
    pub(super) fn facts(
        &self,
        mod_ids: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, CraftMod>, String> {
        self.collect(mod_ids, |modifier| {
            let families = col_key_list(modifier, "Family")?;
            let tags = col_key_list(modifier, "Tags")?;
            Ok(CraftMod {
                families: ids(&self.families, &families, "ModFamily")?,
                adds_tags: ids(&self.tags, &tags, "Tags")?,
            })
        })
    }

    /// The level and `ModType.Id` of each modifier of `mod_ids`.
    pub(super) fn levels_and_types(
        &self,
        mod_ids: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, (i32, String)>, String> {
        self.collect(mod_ids, |modifier| {
            let kind = col_key(modifier, "Type")?
                .ok_or_else(|| format!("Mods row {} has no type", modifier.index()))?;
            let level = col_int(modifier, "Level")?;
            Ok((level, id(&self.types, kind, "ModType")?))
        })
    }

    /// Reads the row of each modifier of `mod_ids`.
    fn collect<T>(
        &self,
        mod_ids: &BTreeSet<&str>,
        read: impl Fn(DatRow<'_>) -> Result<T, String>,
    ) -> Result<BTreeMap<String, T>, String> {
        let mut values = BTreeMap::new();
        for modifier in self.mods.rows() {
            let id = col_str(modifier, "Id")?;
            if mod_ids.contains(id.as_str()) {
                values.insert(id, read(modifier)?);
            }
        }
        match mod_ids.iter().find(|id| !values.contains_key(**id)) {
            Some(id) => Err(format!("the client has no modifier {id}")),
            None => Ok(values),
        }
    }
}
