//! Extracts the stat description scopes of skills and the `PoE` 1 value names (the
//! `stat_descriptions` table of the game data bundle) from the `.csd` files of the game install.

pub(super) mod cli;
mod files;
mod reminder_texts;
mod scope_file;
mod value_names;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use self::files::{scope_files, scope_name};
use self::scope_file::parse_scope_file;
use super::descriptions::csd::read_csd;
use crate::stat_descriptions::StatDescriptions;

/// Extracts the scopes `used` with their parents, the value names of `game`, and the reminder
/// texts of the scopes.
///
/// # Errors
///
/// Returns an error if a scope has no file, or a file or table does not read.
pub(in crate::extract) fn extract_stat_descriptions(
    game: Game,
    files: &GameFiles,
    schema: &SpecSchema,
    used: &BTreeSet<String>,
) -> Result<StatDescriptions, String> {
    let paths = scope_files(files, game)?;
    let mut pending: Vec<String> = used.iter().cloned().collect();
    let mut extracted = BTreeMap::new();
    while let Some(name) = pending.pop() {
        if extracted.contains_key(&name) {
            continue;
        }
        let path = paths
            .get(&name)
            .ok_or_else(|| format!("{game} has no stat description file for scope {name}"))?;
        let file = parse_scope_file(&read_csd(files, path)?, game)
            .map_err(|err| format!("{path}: {err}"))?;
        let mut scope = file.scope;
        scope.parent = file
            .parent
            .map(|parent| scope_name(game, &parent).to_owned());
        pending.extend(scope.parent.clone());
        extracted.insert(name, scope);
    }
    Ok(StatDescriptions {
        reminder_texts: reminder_texts::reminder_texts(files, schema, game, extracted.values())?,
        scopes: extracted,
        value_names: value_names::value_names(files, schema, game)?,
    })
}
