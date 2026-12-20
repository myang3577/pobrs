//! `PoE` 1 names that value functions show for a value of 1, 2, and so on: upstream
//! `Data/StatDescriptionFormatters.lua` (`Export/statdesc.lua`) and the support names of
//! `Data/PearlSupports.lua` (`Export/Scripts/skillGemList.lua`).

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use crate::extract::descriptions::formatter_names::poe1_formatter_names;
use crate::extract::tables::{col_key, col_str, read_table};

/// The value function of the supports of Pearl of Tsoatha.
const PEARL_SUPPORTS: &str = "display_indexable_non_active_support";

/// The value names of `game`. `PoE` 2 has none.
///
/// # Errors
///
/// Returns an error if a table does not read or a row refers to a missing row.
pub(super) fn value_names(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    if game == Game::Poe2 {
        return Ok(BTreeMap::new());
    }
    let client_strings = read_table(files, schema, game, "ClientStrings")?;
    let mut names: BTreeMap<String, Vec<String>> =
        poe1_formatter_names(files, schema, Some(&client_strings))?
            .into_iter()
            .collect();
    names.insert(
        PEARL_SUPPORTS.to_owned(),
        pearl_support_names(files, schema)?,
    );
    Ok(names)
}

/// The base item name of each `IndexableNonActiveSupportGems` support, without " Support".
fn pearl_support_names(files: &GameFiles, schema: &SpecSchema) -> Result<Vec<String>, String> {
    let game = Game::Poe1;
    let supports = read_table(files, schema, game, "IndexableNonActiveSupportGems")?;
    let gems = read_table(files, schema, game, "SkillGems")?;
    let bases = read_table(files, schema, game, "BaseItemTypes")?;
    supports
        .rows()
        .map(|row| {
            let gem = col_key(row, "SupportGem")?
                .and_then(|key| gems.row(key))
                .ok_or_else(|| format!("support {} has no skill gem", row.index()))?;
            let base = col_key(gem, "BaseItemType")?
                .and_then(|key| bases.row(key))
                .ok_or_else(|| format!("skill gem {} has no base item", gem.index()))?;
            Ok(col_str(base, "Name")?.replace(" Support", ""))
        })
        .collect()
}
