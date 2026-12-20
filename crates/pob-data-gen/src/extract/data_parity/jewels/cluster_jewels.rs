//! Data parity for `PoE` 1 cluster jewel definitions (`Vec<ClusterJewelDef>`).

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Serialize;

use crate::extract::data_parity::{
    DataParityReport, check_table_parity,
    compare::{
        FieldDiffs,
        keyed::{compare_keyed_rows, push_diff_eq},
    },
};
use crate::extract::pins::ExtractedTable;
use crate::game_data::ClusterJewelDef;

#[derive(PartialEq, Eq, Serialize)]
#[serde(untagged)]
enum ClusterRow {
    Jewel {
        order: usize,
        size: String,
        min_nodes: u8,
        max_nodes: u8,
        max_notables: u8,
        max_sockets: u8,
    },
    Skill {
        name: String,
        tag: String,
        stats: Vec<String>,
        enchant: Vec<String>,
    },
}

/// Compares extracted and upstream `PoE` 1 cluster jewel definitions against the ledger.
///
/// # Errors
///
/// Returns an error if reading the ledger or Git inspection fails.
pub(in crate::extract) fn check_cluster_jewels_parity(
    extracted: &[ClusterJewelDef],
    upstream: &[ClusterJewelDef],
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = index_rows(extracted);
    let up_rows = index_rows(upstream);
    let diffs = compare_keyed_rows(&ext_rows, &up_rows, diff_row);
    check_table_parity(
        Game::Poe1,
        ExtractedTable::ClusterJewels,
        [ext_rows.len(), up_rows.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn index_rows(jewels: &[ClusterJewelDef]) -> BTreeMap<String, ClusterRow> {
    let mut rows = BTreeMap::new();
    for (order, jewel) in jewels.iter().enumerate() {
        rows.insert(
            format!("poe1/cluster_jewels/{}", jewel.base_name),
            ClusterRow::Jewel {
                order,
                size: jewel.size.clone(),
                min_nodes: jewel.min_nodes,
                max_nodes: jewel.max_nodes,
                max_notables: jewel.max_notables,
                max_sockets: jewel.max_sockets,
            },
        );
        for skill in &jewel.skills {
            rows.insert(
                format!("poe1/cluster_jewels/{}/{}", jewel.base_name, skill.id),
                ClusterRow::Skill {
                    name: skill.name.clone(),
                    tag: skill.tag.clone(),
                    stats: skill.stats.clone(),
                    enchant: skill.enchant.clone(),
                },
            );
        }
    }
    rows
}

fn diff_row(ext: &ClusterRow, up: &ClusterRow) -> FieldDiffs {
    let mut diffs = FieldDiffs::new();
    match (ext, up) {
        (
            ClusterRow::Jewel {
                order: eo,
                size: es,
                min_nodes: emin,
                max_nodes: emax,
                max_notables: enot,
                max_sockets: esock,
            },
            ClusterRow::Jewel {
                order: uo,
                size: us,
                min_nodes: umin,
                max_nodes: umax,
                max_notables: unot,
                max_sockets: usock,
            },
        ) => {
            push_diff_eq(&mut diffs, "order", eo, uo);
            push_diff_eq(&mut diffs, "size", es, us);
            push_diff_eq(&mut diffs, "min_nodes", emin, umin);
            push_diff_eq(&mut diffs, "max_nodes", emax, umax);
            push_diff_eq(&mut diffs, "max_notables", enot, unot);
            push_diff_eq(&mut diffs, "max_sockets", esock, usock);
        }
        (
            ClusterRow::Skill {
                name: ext_name,
                tag: ext_tag,
                stats: ext_stats,
                enchant: ext_enchant,
            },
            ClusterRow::Skill {
                name: up_name,
                tag: up_tag,
                stats: up_stats,
                enchant: up_enchant,
            },
        ) => {
            push_diff_eq(&mut diffs, "name", ext_name, up_name);
            push_diff_eq(&mut diffs, "tag", ext_tag, up_tag);
            push_diff_eq(&mut diffs, "stats", ext_stats, up_stats);
            push_diff_eq(&mut diffs, "enchant", ext_enchant, up_enchant);
        }
        _ => push_diff_eq(&mut diffs, "row", ext, up),
    }
    diffs
}
