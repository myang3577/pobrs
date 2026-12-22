//! The texts of the reminder IDs that the extracted variants refer to (`Data/ReminderText`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use crate::extract::tables::{col_str, read_table};
use crate::stat_descriptions::{ReminderText, StatDescriptionScope};

/// The column of the Ruthless text. `PoE` 2 has no Ruthless mode.
const fn ruthless_column(game: Game) -> Option<&'static str> {
    match game {
        Game::Poe1 => Some("Text2"),
        Game::Poe2 => None,
    }
}

/// The reminder texts of the IDs that `scopes` refer to.
///
/// # Errors
///
/// Returns an error if the table does not read or has no row for an ID.
pub(super) fn reminder_texts<'a>(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    scopes: impl IntoIterator<Item = &'a StatDescriptionScope>,
) -> Result<BTreeMap<String, ReminderText>, String> {
    let mut wanted: BTreeSet<&str> = scopes
        .into_iter()
        .flat_map(|scope| &scope.descriptions)
        .flat_map(|description| &description.variants)
        .flat_map(|variant| &variant.reminder_ids)
        .map(String::as_str)
        .collect();
    if wanted.is_empty() {
        return Ok(BTreeMap::new());
    }
    let table = read_table(files, schema, game, "ReminderText")?;
    let mut texts = BTreeMap::new();
    for row in table.rows() {
        let id = col_str(row, "Id")?;
        if !wanted.remove(id.as_str()) {
            continue;
        }
        let ruthless_text = match ruthless_column(game) {
            Some(column) => Some(col_str(row, column)?).filter(|text| !text.is_empty()),
            None => None,
        };
        texts.insert(
            id,
            ReminderText {
                text: line_breaks(&col_str(row, "Text")?),
                ruthless_text: ruthless_text.as_deref().map(line_breaks),
            },
        );
    }
    match wanted.first() {
        Some(missing) => Err(format!("ReminderText has no row {missing}")),
        None => Ok(texts),
    }
}

/// `text` with `\n` line breaks.
fn line_breaks(text: &str) -> String {
    text.replace("\r\n", "\n")
}
