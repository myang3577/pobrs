//! Writes the timeless jewel tables of a local game install and a passive tree export into
//! `data/timeless`. It only reads the install.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::Generator;
use super::commit::{PendingFile, Staging};
use super::game_tables::read_alternate_tables;
use super::legion_ids::check_legion_ids;
use super::local_ids::JEWEL_TYPES;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::json_with_table;
use crate::game_data::{LegionData, TimelessIndex, TimelessLuts};

/// Configuration of the timeless jewel table export.
#[derive(Debug, Clone)]
pub struct TimelessExportConfig {
    /// The `PoE` 1 game install that the alternate passive tables come from.
    pub install: GameInstall,
    /// The GGG passive tree export (`data.json`) of the target tree.
    pub tree_json: PathBuf,
    /// The `PoE` 1 game data bundle. The export replaces its `timeless_index`, the node index of
    /// the tables.
    pub game_data: PathBuf,
    /// Output folder (`data/timeless`).
    pub out_dir: PathBuf,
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
    /// The build number of the game client.
    pub client_build: u32,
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

/// Computes every timeless jewel table and writes it zlib-compressed into a staging folder, then
/// swaps it into `out_dir` together with the bundle with the new `timeless_index`.
///
/// # Errors
///
/// Returns an error if the installed client build differs from the pin, the inputs do not read,
/// the game tables do not match the `legion` passives of the bundle, or writing fails. On an
/// error, the earlier tables and bundle stay.
pub fn export_timeless_tables(
    config: &TimelessExportConfig,
) -> Result<TimelessExportSummary, String> {
    let install = config.install.open(Game::Poe1)?;
    let tables = read_alternate_tables(&install)?;
    let tree_json = fs::read(&config.tree_json)
        .map_err(|err| format!("failed to read {}: {err}", config.tree_json.display()))?;
    let bundle_bytes = fs::read(&config.game_data)
        .map_err(|err| format!("failed to read {}: {err}", config.game_data.display()))?;
    let bundle: BundleParts = serde_json::from_slice(&bundle_bytes).map_err(|err| {
        format!(
            "no timeless_index or legion in {}: {err}",
            config.game_data.display()
        )
    })?;
    check_legion_ids(&tables, &bundle.legion)?;
    let generator = Generator::new(&tree_json, &tables)?;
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
    let cleanup_warning = staging.swap_in(|| new_bundle.place())?;
    Ok(TimelessExportSummary {
        client_build: config.install.client_build,
        alternate_passive_count: tables.passives.len(),
        alternate_addition_count: tables.additions.len(),
        node_count: index.size,
        index_changed: index != bundle.timeless_index,
        tables: summaries,
        cleanup_warning,
    })
}
