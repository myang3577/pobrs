//! Extracts unique item flavour text (`Data/FlavourText.lua` upstream) from game `.datc64` tables.

mod poe1;
mod poe2;
#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

pub(in crate::extract) use self::poe1::clean_and_split_flavour_text;
use crate::assets::game_files::GameInstall;
use crate::extract::tables::{col_key, col_str, open_game_install};
use crate::game_data::FlavourTextDef;

/// Opens `install`, verifies `client_build`, and extracts the unique flavour text table for `game`.
///
/// # Errors
///
/// Returns an error if opening the install or reading required `.datc64` tables fails.
pub(crate) fn extract_flavour_text(
    game: Game,
    install: &GameInstall,
) -> Result<Vec<FlavourTextDef>, String> {
    let (files, schema) = open_game_install(game, install)?;
    extract_flavour_text_from_files(&files, &schema, game)
}

/// Extracts the unique flavour text table from already-opened game files and schema.
///
/// # Errors
///
/// Returns an error if any required `.datc64` table or column cannot be read.
pub(crate) fn extract_flavour_text_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
) -> Result<Vec<FlavourTextDef>, String> {
    match game {
        Game::Poe1 => poe1::extract(files, schema),
        Game::Poe2 => poe2::extract(files, schema),
    }
}

/// Resolves `(Words.Text2, ItemVisualIdentity.Id)` for one `UniqueStashLayout` row.
pub(super) fn stash_row_name_and_visual_id(
    row: DatRow<'_>,
    words: &DatTable,
    visuals: &DatTable,
) -> Result<Option<(String, String)>, String> {
    let Some(word_row) = col_key(row, "WordsKey")?.and_then(|key| words.row(key)) else {
        return Ok(None);
    };
    let Some(visual_row) = col_key(row, "ItemVisualIdentity")?.and_then(|key| visuals.row(key))
    else {
        return Ok(None);
    };
    Ok(Some((
        col_str(word_row, "Text2")?,
        col_str(visual_row, "Id")?,
    )))
}
