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
    let add = |base: DatRow<'_>| -> Result<(), String> {
        if is_stackable_currency(base, &classes)? {
            add_name(&mut names, install.game, base)?;
        }
        Ok(())
    };
    match install.game {
        // `PoE` 1 lists only the items of the exchange.
        Game::Poe1 => exchange_items(install, &bases, add)?,
        Game::Poe2 => bases.rows().try_for_each(add)?,
    }
    Ok(names)
}

/// The names of [`extract`] and of each other item on the currency exchange, such as a map
/// fragment, a divination card, or a gem.
pub(super) fn extract_with_exchange(
    install: &OpenInstall,
) -> Result<BTreeMap<String, String>, String> {
    let bases = read_table(install, "BaseItemTypes")?;
    let mut names = extract(install)?;
    exchange_items(install, &bases, |base| {
        add_name(&mut names, install.game, base)
    })?;
    Ok(names)
}

/// Gives each base item of the currency exchange to `add`.
fn exchange_items<'a>(
    install: &OpenInstall,
    bases: &'a DatTable,
    mut add: impl FnMut(DatRow<'a>) -> Result<(), String>,
) -> Result<(), String> {
    let column = match install.game {
        Game::Poe1 => "BaseItemType",
        Game::Poe2 => "Item",
    };
    for row in read_table(install, "CurrencyExchange")?.rows() {
        let base = col_key(row, column)?
            .and_then(|key| bases.row(key))
            .ok_or_else(|| format!("CurrencyExchange row {} has no base item", row.index()))?;
        add(base)?;
    }
    Ok(())
}

/// Adds the name of `base`. An unfinished item of `PoE` 1 has `DNT` in its name.
fn add_name(
    names: &mut BTreeMap<String, String>,
    game: Game,
    base: DatRow<'_>,
) -> Result<(), String> {
    let name = col_str(base, "Name")?;
    if !name.is_empty() && (game == Game::Poe2 || !name.contains("DNT")) {
        names.insert(col_str(base, "Id")?, name);
    }
    Ok(())
}

fn is_stackable_currency(base: DatRow<'_>, classes: &DatTable) -> Result<bool, String> {
    let Some(class) = col_key(base, "ItemClass")?.and_then(|key| classes.row(key)) else {
        return Ok(false);
    };
    Ok(col_str(class, "Id")? == "StackableCurrency")
}
