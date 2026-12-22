//! Tests for the export and the check of the timeless jewel tables: the export fails on a
//! mismatch between the game tables and the committed `legion.json`, and the check reports it and
//! still compares the tables.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use pob_data_gen::game_data::timeless_tables::{
    AlternateAddition, AlternateTables, Generator, StatRange, TimelessCheckConfig,
    TimelessExportConfig, TimelessTableSet, check_timeless_tables, export_timeless_tables,
};
use pob_data_gen::game_data::{TIMELESS_ADDITIONS, TimelessIndex};
use pob_fixtures::DesktopFixture;

use super::tables::{TREE, tables};

type TestError = Box<dyn std::error::Error>;
type TestResult = Result<(), TestError>;

/// The game tables of [`tables`] with [`TIMELESS_ADDITIONS`] additions. The added rows have no
/// jewel type, so no table uses them.
fn game_tables() -> AlternateTables {
    let mut tables = tables();
    while u32::try_from(tables.additions.len()).unwrap_or(u32::MAX) < TIMELESS_ADDITIONS {
        let index = u32::try_from(tables.additions.len()).unwrap_or_default();
        tables.additions.push(AlternateAddition {
            index,
            id: format!("addition_{index}"),
            jewel_type: 0,
            passive_kinds: vec![1],
            stat_count: 1,
            stats: [StatRange::default(); 2],
            spawn_weight: 1,
        });
    }
    tables
}

fn legion_def(id: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id, "name": id, "stat_lines": [], "sorted_stats": [], "stats": []
    })
}

/// A `legion.json` with the ids of `tables`.
fn write_legion(path: &Path, tables: &AlternateTables) -> TestResult {
    let nodes: Vec<_> = tables
        .passives
        .iter()
        .map(|row| legion_def(&row.id))
        .collect();
    let additions: Vec<_> = tables
        .additions
        .iter()
        .map(|row| legion_def(&row.id))
        .collect();
    let legion = serde_json::json!({ "nodes": nodes, "additions": additions });
    fs::write(path, serde_json::to_vec(&legion)?)?;
    Ok(())
}

/// Exports the tables into `<root>/timeless` with a matching `<root>/legion.json`.
fn export_set(root: &Path, tables: &AlternateTables) -> Result<TimelessTableSet, TestError> {
    fs::create_dir_all(root)?;
    let tree_json = root.join("data.json");
    fs::write(&tree_json, TREE)?;
    let set = TimelessTableSet {
        tables: root.join("timeless"),
        game_data: root.join("game-data-poe1.json"),
    };
    let bundle = serde_json::json!({ "timeless_index": TimelessIndex::default() });
    fs::write(&set.game_data, serde_json::to_vec(&bundle)?)?;
    write_legion(&root.join("legion.json"), tables)?;
    let summary = export_timeless_tables(tables, &export_config(root, &set))?;
    assert_eq!(summary.tables.len(), 11);
    let bundle: serde_json::Value = serde_json::from_slice(&fs::read(&set.game_data)?)?;
    let written_index: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("timeless_index.json"))?)?;
    assert_eq!(written_index, bundle["timeless_index"]);
    Ok(set)
}

/// Exports the tables into `<root>/timeless` with a matching `<root>/legion.json`, then swaps two
/// passives of `legion.json`.
fn committed_set(root: &Path, tables: &AlternateTables) -> Result<TimelessTableSet, TestError> {
    let set = export_set(root, tables)?;
    let legion_path = root.join("legion.json");
    let mut legion: serde_json::Value = serde_json::from_slice(&fs::read(&legion_path)?)?;
    let nodes = legion["nodes"].as_array_mut().ok_or("no legion nodes")?;
    nodes.swap(0, 1);
    fs::write(&legion_path, serde_json::to_vec(&legion)?)?;
    Ok(set)
}

fn export_config(root: &Path, set: &TimelessTableSet) -> TimelessExportConfig {
    TimelessExportConfig {
        tree_json: root.join("data.json"),
        game_data: set.game_data.clone(),
        legion: root.join("legion.json"),
        out_dir: set.tables.clone(),
        index_out: Some(root.join("timeless_index.json")),
    }
}

/// The bytes of every file of the set, by path.
fn snapshot(set: &TimelessTableSet) -> Result<Vec<(PathBuf, Vec<u8>)>, TestError> {
    let mut files = vec![(set.game_data.clone(), fs::read(&set.game_data)?)];
    for entry in fs::read_dir(&set.tables)? {
        let path = entry?.path();
        files.push((path.clone(), fs::read(path)?));
    }
    files.sort();
    Ok(files)
}

const MISMATCH: &str = "2 rows of AlternatePassiveSkills differ from legion.nodes of legion.json: \
                        row 0 is passive_0, not passive_1; row 1 is passive_1, not passive_0";

#[test]
fn the_export_fails_on_a_legion_id_mismatch_and_keeps_the_committed_tables() -> TestResult {
    let temp = DesktopFixture::new("timeless_export_legion_mismatch")?;
    let tables = game_tables();
    let set = committed_set(temp.root(), &tables)?;
    let before = snapshot(&set)?;
    let index_before = fs::read(temp.root().join("timeless_index.json"))?;
    let result = export_timeless_tables(&tables, &export_config(temp.root(), &set));
    assert_eq!(result.err().as_deref(), Some(MISMATCH));
    assert_eq!(snapshot(&set)?, before);
    assert_eq!(
        fs::read(temp.root().join("timeless_index.json"))?,
        index_before
    );
    Ok(())
}

#[test]
fn the_check_reports_a_legion_id_mismatch_and_compares_the_tables() -> TestResult {
    let temp = DesktopFixture::new("timeless_check_legion_mismatch")?;
    let tables = game_tables();
    let set = committed_set(&temp.root().join("data"), &tables)?;
    let before = snapshot(&set)?;
    let scratch_dir = temp.root().join("scratch");
    fs::create_dir_all(&scratch_dir)?;
    let check = check_timeless_tables(
        &tables,
        &TimelessCheckConfig {
            tree_json: temp.root().join("data").join("data.json"),
            legion: temp.root().join("data").join("legion.json"),
            committed: set.clone(),
            scratch_dir: scratch_dir.clone(),
        },
    )?;
    assert_eq!(check.legion_id_mismatches, [MISMATCH]);
    assert_eq!(check.export.tables.len(), 11);
    assert!(check.comparison.identical, "{:?}", check.comparison);
    assert_eq!(snapshot(&set)?, before);
    assert!(
        scratch_dir
            .join("timeless")
            .join("GloriousVanity.zip")
            .is_file()
    );
    Ok(())
}

fn inflate_zlib(compressed: &[u8]) -> Result<Vec<u8>, TestError> {
    let mut out = Vec::new();
    ZlibDecoder::new(compressed).read_to_end(&mut out)?;
    Ok(out)
}

#[test]
fn the_export_keeps_unchanged_table_bytes_and_rewrites_changed_tables() -> TestResult {
    let temp = DesktopFixture::new("timeless_export_preserve_unchanged")?;
    let mut tables = game_tables();
    let set = export_set(temp.root(), &tables)?;

    // Re-compress an unchanged table at another zlib level.
    let pride_path = set.tables.join("LethalPride.zip");
    let original_pride = fs::read(&pride_path)?;
    let raw_pride = inflate_zlib(&original_pride)?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&raw_pride)?;
    let fast_pride = encoder.finish()?;
    assert_ne!(fast_pride, original_pride);
    fs::write(&pride_path, &fast_pride)?;

    // Mutate Brutal Restraint (jewel type 3) addition weights so its generated table changes.
    let brutal_path = set.tables.join("BrutalRestraint.zip");
    let old_brutal = fs::read(&brutal_path)?;
    let old_brutal_raw = inflate_zlib(&old_brutal)?;
    for addition in &mut tables.additions {
        if addition.jewel_type == 3 {
            addition.spawn_weight = if addition.spawn_weight == 30 { 90 } else { 10 };
        }
    }

    let summary = export_timeless_tables(&tables, &export_config(temp.root(), &set))?;

    assert_eq!(fs::read(&pride_path)?, fast_pride);
    let pride_summary = summary
        .tables
        .iter()
        .find(|entry| entry.file == "LethalPride.zip")
        .ok_or("missing LethalPride.zip summary")?;
    assert_eq!(pride_summary.compressed_size, fast_pride.len());

    let new_brutal = fs::read(&brutal_path)?;
    assert_ne!(new_brutal, old_brutal);
    let new_brutal_raw = inflate_zlib(&new_brutal)?;
    assert_ne!(new_brutal_raw, old_brutal_raw);
    let expected_brutal = Generator::new(TREE.as_bytes(), &tables)?.table(3)?;
    assert_eq!(new_brutal_raw, expected_brutal);
    Ok(())
}
