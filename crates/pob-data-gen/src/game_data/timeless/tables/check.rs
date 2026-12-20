//! Generates the timeless jewel tables into a scratch folder and compares them with the committed
//! tables. It is a report: a mismatch between the game tables and the committed Legion passives is
//! a part of it, and the comparison continues. It changes no committed file.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;

use super::alternates::AlternateTables;
use super::compare::{TimelessComparison, TimelessTableSet, compare_timeless_tables};
use super::export::{ExportInputs, TimelessExportConfig, TimelessExportSummary, write_tables};

/// Configuration of the timeless jewel table check.
#[derive(Debug, Clone)]
pub struct TimelessCheckConfig {
    /// The GGG passive tree export (`data.json`) of the target tree.
    pub tree_json: PathBuf,
    /// The committed Legion passives (`data-src/poe1/timeless/legion.json`).
    pub legion: PathBuf,
    /// The committed tables and bundle. The check only reads them.
    pub committed: TimelessTableSet,
    /// An empty folder for the generated tables and a copy of the committed bundle.
    pub scratch_dir: PathBuf,
}

/// The report of the check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimelessCheck {
    /// The mismatches between the game tables and the committed Legion passives, one message per
    /// game table. `export-timeless` fails on each of them.
    pub legion_id_mismatches: Vec<String>,
    /// The summary of the export into the scratch folder.
    pub export: TimelessExportSummary,
    /// The differences between the committed and the generated tables.
    pub comparison: TimelessComparison,
}

/// Generates the tables of `tables` into the scratch folder, then compares them with the
/// committed tables.
///
/// # Errors
///
/// Returns an error if an input does not read, or writing to the scratch folder fails. A
/// mismatch with `legion` is not an error.
pub fn check_timeless_tables(
    tables: &AlternateTables,
    config: &TimelessCheckConfig,
) -> Result<TimelessCheck, String> {
    let committed_data = &config.committed.game_data;
    let bundle_name = committed_data
        .file_name()
        .ok_or_else(|| format!("{} has no file name", committed_data.display()))?;
    let generated = TimelessTableSet {
        tables: config.scratch_dir.join("timeless"),
        game_data: config.scratch_dir.join(bundle_name),
    };
    // The export replaces the `timeless_index` of its bundle, so it writes a copy.
    fs::copy(committed_data, &generated.game_data).map_err(|err| {
        format!(
            "failed to copy {} to {}: {err}",
            committed_data.display(),
            generated.game_data.display()
        )
    })?;
    let export_config = TimelessExportConfig {
        tree_json: config.tree_json.clone(),
        game_data: generated.game_data.clone(),
        legion: config.legion.clone(),
        out_dir: generated.tables.clone(),
        index_out: None,
    };
    let inputs = ExportInputs::read(&export_config)?;
    let legion_id_mismatches = inputs.legion_id_mismatches(tables);
    let export = write_tables(tables, &export_config, &inputs)?;
    let comparison = compare_timeless_tables(&config.committed, &generated)?;
    Ok(TimelessCheck {
        legion_id_mismatches,
        export,
        comparison,
    })
}
