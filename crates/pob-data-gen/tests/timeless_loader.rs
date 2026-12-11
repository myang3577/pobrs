//! Tests for the Legion tables of a game data bundle and the timeless jewel lookup tables.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pob_data_gen::game_data::GameDataBundle;

const BUNDLE: &str = r#"{
  "minions": {}, "uniques": [], "item_affixes": [],
  "game": "poe1", "upstream_commit": "test", "bases": [], "gems": [], "skills": [],
  "legion": {
    "abyss_notable_names": {},
    "nodes": [{"id": "karui_keystone_1", "name": "Strength of Blood", "stat_lines": ["a"],
               "sorted_stats": [], "stats": []}],
    "additions": []
  },
  "timeless_index": {
    "size": 2, "size_notable": 1,
    "nodes": [{"id": 6, "index": 0, "size": 2}, {"id": 529, "index": 1, "size": 3}],
    "local_to_global": [[[0, 337]], [[0, 337]]]
  }
}"#;

fn temp_dir(name: &str) -> Result<PathBuf, std::io::Error> {
    let dir = std::env::temp_dir().join(format!("pobrs-timeless-loader-{name}"));
    fs::create_dir_all(dir.join("timeless"))?;
    Ok(dir)
}

#[test]
fn poe1_bundle_needs_its_timeless_tables() -> Result<(), Box<dyn std::error::Error>> {
    let (_, dir) = load("required")?;
    let bundle = dir.with_file_name("game-data-poe1.json");
    fs::remove_file(dir.join("LethalPride.bin"))?;
    fs::remove_file(dir.join("AbyssZorath.bin"))?;
    let err = GameDataBundle::from_path(&bundle).err().unwrap_or_default();
    assert!(err.contains("missing timeless jewel tables"), "{err}");
    assert!(err.ends_with(": LethalPride, AbyssZorath"), "{err}");

    pob_fixtures::write_timeless_tables(dir.parent().ok_or("no parent")?)?;
    fs::write(&bundle, BUNDLE.replace("timeless_index", "unknown"))?;
    let err = GameDataBundle::from_path(&bundle).err().unwrap_or_default();
    assert!(err.contains("no timeless_index"), "{err}");

    // `PoE` 2 has no lookup tables.
    fs::write(&bundle, BUNDLE.replace("poe1", "poe2"))?;
    fs::remove_dir_all(&dir)?;
    assert!(GameDataBundle::from_path(&bundle).is_ok());
    Ok(())
}

fn compress(bytes: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    encoder.finish()
}

fn load(name: &str) -> Result<(GameDataBundle, PathBuf), Box<dyn std::error::Error>> {
    let dir = temp_dir(name)?;
    fs::write(dir.join("game-data-poe1.json"), BUNDLE)?;
    pob_fixtures::write_timeless_tables(&dir)?;
    let bundle = GameDataBundle::from_path(&dir.join("game-data-poe1.json"))?;
    Ok((bundle, dir.join("timeless")))
}

#[test]
fn reads_legion_tables_and_global_ids() -> Result<(), Box<dyn std::error::Error>> {
    let (bundle, _) = load("tables")?;
    assert_eq!(
        bundle
            .legion
            .node_by_id("karui_keystone_1")
            .map(|n| n.name.as_str()),
        Some("Strength of Blood")
    );
    assert_eq!(bundle.timeless_index.global_id(2, 0), 337);
    assert_eq!(bundle.timeless_index.global_id(2, 5), 5);
    // An empty table finds nothing.
    assert_eq!(bundle.timeless_lookup(2, 10000, 6), [] as [u32; 0]);
    Ok(())
}

#[test]
fn reads_compressed_and_split_tables() -> Result<(), Box<dyn std::error::Error>> {
    let (bundle, dir) = load("compressed")?;
    // Lethal Pride: one byte per seed (10000 to 18000) for each indexed passive.
    let mut table = vec![9; 8001];
    table[7] = 0;
    let zipped = compress(&table)?;
    let (first, second) = zipped.split_at(zipped.len() / 2);
    fs::write(dir.join("LethalPride.zip.part0"), first)?;
    fs::write(dir.join("LethalPride.zip.part1"), second)?;
    // The first passive has local id 0, which maps to 337.
    assert_eq!(bundle.timeless_lookup(2, 10007, 6), vec![337]);
    assert_eq!(bundle.timeless_lookup(2, 10008, 6), vec![9]);
    // Seeds out of range and unknown passives find nothing.
    assert_eq!(bundle.timeless_lookup(2, 9999, 6), [] as [u32; 0]);
    assert_eq!(bundle.timeless_lookup(2, 10007, 1), [] as [u32; 0]);
    Ok(())
}

#[test]
fn reads_glorious_vanity_entries_of_variable_length() -> Result<(), Box<dyn std::error::Error>> {
    let (bundle, dir) = load("vanity")?;
    // 7901 seeds for each of the two passives, then the data of passive 0 and passive 1.
    let mut table = vec![0; 2 * 7901];
    table[1] = 2; // Passive 0, seed 101.
    table[7901] = 3; // Passive 1, seed 100.
    table.extend([0, 20, 0, 5, 6]);
    fs::write(dir.join("GloriousVanity.zip"), compress(&table)?)?;
    assert_eq!(bundle.timeless_lookup(1, 101, 6), vec![337, 20]);
    assert_eq!(bundle.timeless_lookup(1, 100, 529), vec![337, 5, 6]);
    assert_eq!(bundle.timeless_lookup(1, 102, 6), [] as [u32; 0]);
    Ok(())
}

#[test]
fn checked_offsets_return_empty_on_overflowing_index() -> Result<(), Box<dyn std::error::Error>> {
    use pob_data_gen::game_data::{TimelessIndex, TimelessNodeIndex};
    let (mut bundle, dir) = load("overflow")?;
    fs::write(dir.join("GloriousVanity.bin"), vec![0; 7901])?;
    bundle.timeless_index = TimelessIndex {
        size: u32::MAX,
        size_notable: u32::MAX,
        nodes: vec![
            TimelessNodeIndex {
                id: 5,
                index: 0,
                size: u32::MAX,
            },
            TimelessNodeIndex {
                id: 6,
                index: u32::MAX,
                size: u32::MAX,
            },
        ],
        local_to_global: Vec::new(),
    };
    assert_eq!(bundle.timeless_lookup(1, 100, 6), [] as [u32; 0]);
    assert_eq!(bundle.timeless_node_lookups(1, 6), [] as [Vec<u32>; 0]);
    assert_eq!(bundle.timeless_lookup(1, 100, 5), [] as [u32; 0]);
    Ok(())
}
