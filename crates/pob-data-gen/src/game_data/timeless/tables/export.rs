//! Writes the timeless jewel tables of the game tables of a local install and a passive tree
//! export into `data/timeless`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::Generator;
use super::alternates::AlternateTables;
use super::commit::{PendingFile, Staging};
use super::game_tables::read_alternate_tables;
use super::legion_ids::legion_id_mismatches;
use super::local_ids::JEWEL_TYPES;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::json_with_table;
use crate::game_data::{LegionData, TimelessIndex, TimelessLuts};

/// Configuration of the timeless jewel table export.
#[derive(Debug, Clone)]
pub struct TimelessExportConfig {
    /// The GGG passive tree export (`data.json`) of the target tree.
    pub tree_json: PathBuf,
    /// The `PoE` 1 game data bundle. The export replaces its `timeless_index`, the node index of
    /// the tables.
    pub game_data: PathBuf,
    /// Output folder (`data/timeless`).
    pub out_dir: PathBuf,
    /// Optional committed `timeless_index.json` source in `data-src/poe1/timeless/` to update
    /// alongside the bundle (`None` during `check-timeless`).
    pub index_out: Option<PathBuf>,
}

/// Summary of one table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimelessTableSummary {
    /// The file name.
    pub file: String,
    /// The uncompressed size in bytes.
    pub size: usize,
    /// The compressed size in bytes.
    pub compressed_size: usize,
    /// The time to compute the table, in milliseconds.
    pub compute_ms: u128,
}

/// Summary of a timeless jewel table export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimelessExportSummary {
    /// The number of rows of `AlternatePassiveSkills`.
    pub alternate_passive_count: usize,
    /// The number of rows of `AlternatePassiveAdditions`.
    pub alternate_addition_count: usize,
    /// The number of passives of the Legion tables.
    pub node_count: u32,
    /// Whether the node index differs from the earlier `timeless_index` of the bundle.
    pub index_changed: bool,
    /// The tables, by jewel type.
    pub tables: Vec<TimelessTableSummary>,
    /// Set when the new tables and index are in place, but the earlier tables were not removed.
    pub cleanup_warning: Option<String>,
}

/// The parts of the game data bundle that the export reads.
#[derive(Deserialize)]
struct BundleParts {
    /// The node index, which the export replaces.
    timeless_index: TimelessIndex,
    /// The Legion passives that the app reads the table ids with.
    legion: LegionData,
}

/// The inputs of an export besides the game tables.
pub(super) struct ExportInputs {
    tree_json: Vec<u8>,
    bundle: BundleParts,
}

impl ExportInputs {
    /// Reads the tree export and the bundle of `config`.
    pub(super) fn read(config: &TimelessExportConfig) -> Result<Self, String> {
        let tree_json = fs::read(&config.tree_json)
            .map_err(|err| format!("failed to read {}: {err}", config.tree_json.display()))?;
        let bundle_bytes = fs::read(&config.game_data)
            .map_err(|err| format!("failed to read {}: {err}", config.game_data.display()))?;
        let bundle = serde_json::from_slice(&bundle_bytes).map_err(|err| {
            format!(
                "no timeless_index or legion in {}: {err}",
                config.game_data.display()
            )
        })?;
        Ok(Self { tree_json, bundle })
    }

    /// The mismatches between `tables` and the `legion` passives of the bundle.
    pub(super) fn legion_id_mismatches(&self, tables: &AlternateTables) -> Vec<String> {
        legion_id_mismatches(tables, &self.bundle.legion)
    }
}

/// Reads `AlternatePassiveSkills` and `AlternatePassiveAdditions` from the `PoE` 1 install. It
/// only reads the install.
///
/// # Errors
///
/// Returns an error if the installed client build differs from the pin or a table does not read.
pub fn read_timeless_game_tables(install: &GameInstall) -> Result<AlternateTables, String> {
    read_alternate_tables(&install.open(Game::Poe1)?)
}

fn compress(table: &[u8]) -> Result<Vec<u8>, String> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(table)
        .and_then(|()| encoder.finish())
        .map_err(|err| format!("failed to compress a timeless jewel table: {err}"))
}

fn write_table(
    dir: &Path,
    jewel_type: u32,
    table: &[u8],
    started: Instant,
) -> Result<TimelessTableSummary, String> {
    let compute_ms = started.elapsed().as_millis();
    let file = u8::try_from(jewel_type)
        .ok()
        .and_then(TimelessLuts::table_file)
        .ok_or_else(|| format!("jewel type {jewel_type} has no table file"))?;
    let compressed = compress(table)?;
    let path = dir.join(&file);
    fs::write(&path, &compressed)
        .map_err(|err| format!("failed to write {}: {err}", path.display()))?;
    Ok(TimelessTableSummary {
        file,
        size: table.len(),
        compressed_size: compressed.len(),
        compute_ms,
    })
}

fn write_pending_index(path: &Path, index: &TimelessIndex) -> Result<PendingFile, String> {
    let mut value = serde_json::to_value(index)
        .map_err(|err| format!("failed to encode timeless_index: {err}"))?;
    value.sort_all_objects();
    let mut text = serde_json::to_string_pretty(&value)
        .map_err(|err| format!("failed to serialize timeless_index: {err}"))?;
    text.push('\n');
    PendingFile::write(path, &text)
}

/// Computes every timeless jewel table of `tables` and writes it zlib-compressed into a staging
/// folder, then swaps it into `out_dir` together with the bundle with the new `timeless_index`.
///
/// # Errors
///
/// Returns an error if the inputs do not read, `tables` do not match the `legion` passives of the
/// bundle (the error names each mismatch), or writing fails. On an error, the earlier tables and
/// bundle stay.
pub fn export_timeless_tables(
    tables: &AlternateTables,
    config: &TimelessExportConfig,
) -> Result<TimelessExportSummary, String> {
    let inputs = ExportInputs::read(config)?;
    let mismatches = inputs.legion_id_mismatches(tables);
    if !mismatches.is_empty() {
        return Err(mismatches.join("\n"));
    }
    write_tables(tables, config, &inputs)
}

/// Computes the tables and swaps them and the bundle into place. It does not check `legion`.
pub(super) fn write_tables(
    tables: &AlternateTables,
    config: &TimelessExportConfig,
    inputs: &ExportInputs,
) -> Result<TimelessExportSummary, String> {
    let generator = Generator::new(&inputs.tree_json, tables)?;
    let staging = Staging::new(&config.out_dir)?;
    let started = Instant::now();
    let vanity = generator.glorious_vanity()?;
    let mut summaries = vec![write_table(staging.dir(), 1, &vanity.table, started)?];
    for jewel_type in JEWEL_TYPES.skip(1) {
        let started = Instant::now();
        let table = generator.table(jewel_type)?;
        summaries.push(write_table(staging.dir(), jewel_type, &table, started)?);
    }
    let index = vanity.index;
    let new_bundle = PendingFile::write(
        &config.game_data,
        &json_with_table(&config.game_data, "timeless_index", &index)?,
    )?;
    let pending_index = config
        .index_out
        .as_deref()
        .map(|path| write_pending_index(path, &index))
        .transpose()?;
    let cleanup_warning = staging.swap_in(|| new_bundle.place())?;
    if let Some(index_file) = &pending_index {
        index_file.place()?;
    }
    Ok(TimelessExportSummary {
        alternate_passive_count: tables.passives.len(),
        alternate_addition_count: tables.additions.len(),
        node_count: index.size,
        index_changed: index != inputs.bundle.timeless_index,
        tables: summaries,
        cleanup_warning,
    })
}
