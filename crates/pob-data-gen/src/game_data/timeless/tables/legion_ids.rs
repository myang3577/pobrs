//! Checks that the game tables match the committed Legion passives
//! (`data-src/poe1/timeless/legion.json`).
//!
//! A table names an alternate passive by its row. The app reads the row as
//! `legion.additions[id]` or `legion.nodes[id - TIMELESS_ADDITIONS]`, and the bundle takes
//! `legion` from `legion.json`. If a client patch adds or moves rows before `legion.json`
//! follows, the tables would point to the wrong passives. The check compares the ids after the
//! renames of upstream's export (`fix_dat_errors`), as `legion.json` holds those.

use super::alternates::AlternateTables;
use crate::extract::fix_dat_errors;
use crate::game_data::{LegionNodeDef, LegionSource, TIMELESS_ADDITIONS};

/// The number of mismatched rows that a message names.
const SHOWN_MISMATCHES: usize = 5;

/// The mismatches between the game tables and the committed Legion passives, one message per
/// game table: the number of additions is not [`TIMELESS_ADDITIONS`], or the row ids of a game
/// table differ from the ids of `legion.additions` or `legion.nodes`. Empty if they match.
pub(super) fn legion_id_mismatches(tables: &AlternateTables, legion: &LegionSource) -> Vec<String> {
    let additions = tables.additions.len();
    if u32::try_from(additions).ok() != Some(TIMELESS_ADDITIONS) {
        return vec![format!(
            "AlternatePassiveAdditions has {additions} rows, but the app reads \
             {TIMELESS_ADDITIONS} (TIMELESS_ADDITIONS)"
        )];
    }
    let additions = table_mismatches(
        "AlternatePassiveAdditions",
        &tables
            .additions
            .iter()
            .map(|addition| fix_dat_errors(&addition.id, None))
            .collect::<Vec<_>>(),
        "legion.additions",
        &legion.additions,
    );
    let passives = table_mismatches(
        "AlternatePassiveSkills",
        &tables
            .passives
            .iter()
            .map(|passive| fix_dat_errors(&passive.id, Some(&passive.name)))
            .collect::<Vec<_>>(),
        "legion.nodes",
        &legion.nodes,
    );
    additions.into_iter().chain(passives).collect()
}

fn table_mismatches(
    table: &str,
    ids: &[String],
    data: &str,
    defs: &[LegionNodeDef],
) -> Option<String> {
    if ids.len() != defs.len() {
        return Some(format!(
            "{table} has {} rows, but {data} of legion.json has {}",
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
        return None;
    }
    let shown = mismatches[..mismatches.len().min(SHOWN_MISMATCHES)].join("; ");
    Some(format!(
        "{} rows of {table} differ from {data} of legion.json: {shown}",
        mismatches.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::legion_id_mismatches;
    use crate::game_data::timeless_tables::{
        AlternateAddition, AlternatePassive, AlternateTables, StatRange,
    };
    use crate::game_data::{LegionNodeDef, LegionSource, NotableConquest, TIMELESS_ADDITIONS};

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
    fn matching() -> (AlternateTables, LegionSource) {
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
                name: format!("Passive {index}"),
                jewel_type: 1,
                passive_kinds: vec![3],
                stat_count: 1,
                stats: [StatRange::default(); 4],
                spawn_weight: 1,
                additions: [0, 0],
            })
            .collect();
        let legion = LegionSource {
            nodes: passives.iter().map(|passive| def(&passive.id)).collect(),
            additions: additions.iter().map(|addition| def(&addition.id)).collect(),
            conquest: NotableConquest::default(),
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
        assert_eq!(legion_id_mismatches(&tables, &legion), Vec::<String>::new());
    }

    #[test]
    fn upstream_renames_of_game_ids_pass() {
        let (mut tables, mut legion) = matching();
        tables.additions[3].id = "karui_notable_add_faster_burn".to_owned();
        legion.additions[3] = def("karui_notable_add_faster_ignite");
        for (row, (id, name, upstream_id)) in [
            (
                "templar_notable_minimum_frenzy_charge",
                "Powerful Faith",
                "templar_notable_minimum_power_charge",
            ),
            (
                "templar_notable_minimum_power_charge",
                "Frenzied Faith",
                "templar_notable_minimum_frenzy_charge",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            tables.passives[row].id = id.to_owned();
            tables.passives[row].name = name.to_owned();
            legion.nodes[row] = def(upstream_id);
        }
        assert_eq!(legion_id_mismatches(&tables, &legion), Vec::<String>::new());
    }

    #[test]
    fn a_new_addition_row_is_a_mismatch() {
        let (mut tables, mut legion) = matching();
        let mut extra = tables.additions[0].clone();
        extra.id = "addition_new".to_owned();
        tables.additions.push(extra);
        legion.additions.push(def("addition_new"));
        let mismatches = legion_id_mismatches(&tables, &legion);
        assert_eq!(mismatches.len(), 1);
        assert!(mismatches[0].contains("338 rows") && mismatches[0].contains("TIMELESS_ADDITIONS"));
    }

    #[test]
    fn moved_passive_rows_are_one_mismatch() {
        let (mut tables, legion) = matching();
        tables.passives.swap(0, 1);
        let mismatches = legion_id_mismatches(&tables, &legion);
        assert_eq!(mismatches.len(), 1);
        assert!(
            mismatches[0].contains("2 rows of AlternatePassiveSkills")
                && mismatches[0].contains("row 0 is passive_1, not passive_0")
        );
    }

    #[test]
    fn a_renamed_addition_and_a_missing_passive_are_a_mismatch_each() {
        let (mut tables, legion) = matching();
        tables.additions[5].id = "addition_renamed".to_owned();
        assert_eq!(
            legion_id_mismatches(&tables, &legion),
            [
                "1 rows of AlternatePassiveAdditions differ from legion.additions of legion.json: \
              row 5 is addition_renamed, not addition_5"
            ]
        );
        tables.passives.pop();
        let mismatches = legion_id_mismatches(&tables, &legion);
        assert_eq!(mismatches.len(), 2);
        assert!(
            mismatches[1].contains("1 rows, but legion.nodes of legion.json has 2"),
            "{mismatches:?}"
        );
    }
}
