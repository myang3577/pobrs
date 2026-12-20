//! Names of the currency base items, with the rules of upstream `Export/Scripts/miscdata.lua`
//! that write `Data/CurrencyNames.lua`. The currency exchange names items by base item ID.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};

use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_key, col_str};

/// The name of each currency base item, by base item ID.
pub(super) fn extract(install: &OpenInstall) -> Result<BTreeMap<String, String>, String> {
    let bases = read_table(install, "BaseItemTypes")?;
    let classes = read_table(install, "ItemClasses")?;
    let mut names = BTreeMap::new();
    let mut add = |base: DatRow<'_>| -> Result<(), String> {
        let name = col_str(base, "Name")?;
        // `PoE` 1 lists only the items of the exchange, and leaves out the unfinished ones.
        let listed = !name.is_empty() && (install.game == Game::Poe2 || !name.contains("DNT"));
        if listed && is_stackable_currency(base, &classes)? {
            names.insert(col_str(base, "Id")?, name);
        }
        Ok(())
    };
    match install.game {
        Game::Poe1 => {
            for row in read_table(install, "CurrencyExchange")?.rows() {
                let base = col_key(row, "BaseItemType")?
                    .and_then(|key| bases.row(key))
                    .ok_or_else(|| {
                        format!("CurrencyExchange row {} has no base item", row.index())
                    })?;
                add(base)?;
            }
        }
        Game::Poe2 => bases.rows().try_for_each(add)?,
    }
    Ok(names)
}

fn is_stackable_currency(base: DatRow<'_>, classes: &DatTable) -> Result<bool, String> {
    let Some(class) = col_key(base, "ItemClass")?.and_then(|key| classes.row(key)) else {
        return Ok(false);
    };
    Ok(col_str(class, "Id")? == "StackableCurrency")
}
