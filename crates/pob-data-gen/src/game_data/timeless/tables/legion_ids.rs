//! Checks that the game tables match the Legion passives of the game data bundle.
//!
//! A table names an alternate passive by its row. The app reads the row as
//! `legion.additions[id]` or `legion.nodes[id - TIMELESS_ADDITIONS]`, and `legion` comes from
//! upstream's `LegionPassives.lua`. If a client patch adds or moves rows before upstream's data
//! follows, the tables would point to the wrong passives.

use super::alternates::AlternateTables;
use crate::game_data::{LegionData, LegionNodeDef, TIMELESS_ADDITIONS};

/// The number of mismatched rows that the error names.
const SHOWN_MISMATCHES: usize = 5;

/// Fails if the number of additions is not [`TIMELESS_ADDITIONS`], or the row ids of the two game
/// tables differ from the ids of `legion.additions` and `legion.nodes`. The error names the
/// mismatches of both tables.
pub(super) fn check_legion_ids(
    tables: &AlternateTables,
    legion: &LegionData,
) -> Result<(), String> {
    let additions = tables.additions.len();
    if u32::try_from(additions).ok() != Some(TIMELESS_ADDITIONS) {
        return Err(format!(
            "AlternatePassiveAdditions has {additions} rows, but the app reads \
             {TIMELESS_ADDITIONS} (TIMELESS_ADDITIONS)"
        ));
    }
    let additions = check_ids(
        "AlternatePassiveAdditions",
        &tables
            .additions
            .iter()
            .map(|addition| addition.id.as_str())
            .collect::<Vec<_>>(),
        "legion.additions",
        &legion.additions,
    );
    let passives = check_ids(
        "AlternatePassiveSkills",
        &tables
            .passives
            .iter()
            .map(|passive| passive.id.as_str())
            .collect::<Vec<_>>(),
        "legion.nodes",
        &legion.nodes,
    );
    match (additions, passives) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(err), Ok(())) | (Ok(()), Err(err)) => Err(err),
        (Err(additions), Err(passives)) => Err(format!("{additions}\n{passives}")),
    }
}

fn check_ids(table: &str, ids: &[&str], data: &str, defs: &[LegionNodeDef]) -> Result<(), String> {
    if ids.len() != defs.len() {
        return Err(format!(
            "{table} has {} rows, but {data} of the game data has {}",
            ids.len(),
            defs.len()
        ));
    }
    let mismatches: Vec<String> = ids
        .iter()
        .zip(defs)
        .enumerate()
        .filter(|(_, (id, def))| **id != def.id)
        .map(|(row, (id, def))| format!("row {row} is {id}, not {}", def.id))
        .collect();
    if mismatches.is_empty() {
        return Ok(());
    }
    let shown = mismatches[..mismatches.len().min(SHOWN_MISMATCHES)].join("; ");
    Err(format!(
        "{} rows of {table} differ from {data} of the game data: {shown}",
        mismatches.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::check_legion_ids;
    use crate::game_data::timeless_tables::{
        AlternateAddition, AlternatePassive, AlternateTables, StatRange,
    };
    use crate::game_data::{LegionData, LegionNodeDef, TIMELESS_ADDITIONS};

    fn def(id: &str) -> LegionNodeDef {
        LegionNodeDef {
            id: id.to_owned(),
            name: id.to_owned(),
            stat_lines: Vec::new(),
            sorted_stats: Vec::new(),
            stats: Vec::new(),
        }
    }

    /// Game tables with [`TIMELESS_ADDITIONS`] additions and two passives, and the Legion data
    /// that matches them.
    fn matching() -> (AlternateTables, LegionData) {
        let additions: Vec<AlternateAddition> = (0..TIMELESS_ADDITIONS)
            .map(|index| AlternateAddition {
                index,
                id: format!("addition_{index}"),
                jewel_type: 1,
                passive_kinds: vec![1],
                stat_count: 1,
                stats: [StatRange::default(); 2],
                spawn_weight: 1,
            })
            .collect();
        let passives: Vec<AlternatePassive> = (0..2)
            .map(|index| AlternatePassive {
                index,
                id: format!("passive_{index}"),
                jewel_type: 1,
                passive_kinds: vec![3],
                stat_count: 1,
                stats: [StatRange::default(); 4],
                spawn_weight: 1,
                additions: [0, 0],
            })
            .collect();
        let legion = LegionData {
            nodes: passives.iter().map(|passive| def(&passive.id)).collect(),
            additions: additions.iter().map(|addition| def(&addition.id)).collect(),
            abyss_notable_names: std::collections::BTreeMap::new(),
        };
        (
            AlternateTables {
                passives,
                additions,
            },
            legion,
        )
    }

    #[test]
    fn matching_game_tables_pass() {
        let (tables, legion) = matching();
        assert_eq!(check_legion_ids(&tables, &legion), Ok(()));
    }

    #[test]
    fn a_new_addition_row_fails() {
        let (mut tables, mut legion) = matching();
        let mut extra = tables.additions[0].clone();
        extra.id = "addition_new".to_owned();
        tables.additions.push(extra);
        legion.additions.push(def("addition_new"));
        assert!(
            check_legion_ids(&tables, &legion)
                .is_err_and(|err| err.contains("338 rows") && err.contains("TIMELESS_ADDITIONS"))
        );
    }

    #[test]
    fn moved_passive_rows_fail() {
        let (mut tables, legion) = matching();
        tables.passives.swap(0, 1);
        assert!(check_legion_ids(&tables, &legion).is_err_and(|err| {
            err.contains("2 rows of AlternatePassiveSkills")
                && err.contains("row 0 is passive_1, not passive_0")
        }));
    }

    #[test]
    fn a_renamed_addition_or_a_missing_passive_fails() {
        let (mut tables, legion) = matching();
        tables.additions[5].id = "addition_renamed".to_owned();
        assert!(
            check_legion_ids(&tables, &legion)
                .is_err_and(|err| err.contains("row 5 is addition_renamed, not addition_5"))
        );
        tables.passives.pop();
        assert!(
            check_legion_ids(&tables, &legion)
                .is_err_and(|err| err.contains("addition_renamed") && err.contains("legion.nodes"))
        );
        let (mut tables, legion) = matching();
        tables.passives.pop();
        assert!(
            check_legion_ids(&tables, &legion)
                .is_err_and(|err| err.contains("1 rows, but legion.nodes of the game data has 2"))
        );
    }
}
