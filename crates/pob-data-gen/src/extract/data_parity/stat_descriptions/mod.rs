//! Compares stat description scopes and value names with their upstream exports.
//!
//! A description has no ID, so its ID is its scope and its stats. The describer uses the order
//! of the descriptions, not their positions, so each description row holds the description
//! before it: an added description changes two rows, not every later one.

use std::collections::HashMap;
use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::compare::{Rows, compare_json_rows};
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;
use crate::stat_descriptions::{StatDescriptionScope, StatDescriptionVariant, StatDescriptions};

pub(in crate::extract) fn check_stat_descriptions_parity(
    game: Game,
    extracted: &StatDescriptions,
    upstream: &StatDescriptions,
    ledger_root: &Path,
    repository: &Path,
) -> Result<DataParityReport, String> {
    let extracted = rows(game, extracted)?;
    let upstream = rows(game, upstream)?;
    let diffs = compare_json_rows(&extracted, &upstream);
    check_table_parity(
        game,
        ExtractedTable::StatDescriptions,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        Some(repository),
    )
}

fn rows(game: Game, table: &StatDescriptions) -> Result<Rows, String> {
    let prefix = format!("{game}/{}", ExtractedTable::StatDescriptions.as_str());
    let mut rows = Rows::new();
    for (name, scope) in &table.scopes {
        let scope_id = format!("{prefix}/{name}");
        rows.insert(scope_id.clone(), json!({ "parent": scope.parent }));
        for (id, row) in description_rows(scope)? {
            rows.insert(format!("{scope_id}/{id}"), row);
        }
    }
    for (name, names) in &table.value_names {
        rows.insert(
            format!("{prefix}/value_names/{name}"),
            json!({ "names": names }),
        );
    }
    Ok(rows)
}

/// The ID of each description: its stats, and `#<n>` for the n-th description of the same stats.
fn description_ids(scope: &StatDescriptionScope) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    scope
        .descriptions
        .iter()
        .map(|description| {
            let stats = description.stats.join(",");
            let count = seen.entry(stats.clone()).or_insert(0);
            *count += 1;
            match *count {
                1 => stats,
                n => format!("{stats}#{n}"),
            }
        })
        .collect()
}

fn description_rows(scope: &StatDescriptionScope) -> Result<Vec<(String, Value)>, String> {
    let ids = description_ids(scope);
    let mut indexed: Vec<Vec<&str>> = vec![Vec::new(); ids.len()];
    for (stat, &index) in &scope.stat_index {
        indexed
            .get_mut(index)
            .ok_or_else(|| format!("stat {stat} has no description {index}"))?
            .push(stat);
    }
    ids.iter()
        .zip(&scope.descriptions)
        .zip(indexed)
        .enumerate()
        .map(|(index, ((id, description), indexed))| {
            let after = index.checked_sub(1).map(|before| ids[before].as_str());
            // Upstream ignores `reminderstring`, so the reminder IDs (and the
            // `reminder_texts` that `rows` skips) are pobrs-only data.
            let variants: Vec<StatDescriptionVariant> = description
                .variants
                .iter()
                .map(|variant| StatDescriptionVariant {
                    reminder_ids: Vec::new(),
                    ..variant.clone()
                })
                .collect();
            let variants = serde_json::to_value(&variants)
                .map_err(|err| format!("failed to encode the variants of {id}: {err}"))?;
            Ok((
                id.clone(),
                json!({ "after": after, "variants": variants, "indexed": indexed }),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
