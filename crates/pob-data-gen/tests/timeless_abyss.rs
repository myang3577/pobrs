//! Tests for the Abyss timeless jewel lookup tables (`DataAbyssJewelLookUpTableHelper.lua`), with
//! small tables written to a temporary directory.

use std::fs;
use std::path::PathBuf;

use pob_data_gen::game_data::{AbyssComponent, AbyssModifications, GameDataBundle};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Type 7 maps local id 3 to global id 400. Type 11 maps local id 1 to global id 5.
const BUNDLE: &str = r#"{
  "minions": {}, "uniques": [], "item_affixes": [],
  "game": "poe1", "upstream_commit": "test", "bases": [], "gems": [], "skills": [],
  "legion": {
    "nodes": [{"id": "abyss_murderous_keystone", "name": "Keystone", "stat_lines": [],
               "sorted_stats": [], "stats": []}],
    "additions": [
      {"id": "abyss_murderous_notable_1", "name": "Notable 1",
       "stat_lines": ["(5-10)% reduced Mana Cost of Skills"], "sorted_stats": ["mana_cost"],
       "stats": [{"key": "mana_cost", "index": 1, "min": 5, "max": 10, "fmt": "d"}]},
      {"id": "abyss_special_ascendancy_notable_2", "name": "Notable 2",
       "stat_lines": ["+5 to Strength"], "sorted_stats": ["unnamed"], "stats": []},
      {"id": "karui_notable_add_strength", "name": "Notable 3", "stat_lines": ["+2 to Strength"],
       "sorted_stats": ["mana_cost"], "stats": []}
    ],
    "abyss_notable_names": {"mana_cost": "Mana Cost"}
  },
  "timeless_index": {
    "size": 0, "size_notable": 0, "nodes": [],
    "local_to_global": [[], [], [], [], [], [], [[3, 400]], [], [], [], [[1, 5]]]
  }
}"#;

fn load(name: &str) -> Result<(GameDataBundle, PathBuf), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!("pobrs-timeless-abyss-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let bundle: GameDataBundle = serde_json::from_str(BUNDLE)?;
    Ok((bundle.with_timeless_dir(dir.clone()), dir))
}

/// Header: format, version 1, jewel type, and the seed range as two-byte values.
fn header(format: [u8; 4], jewel_type: u8, seeds: [u16; 3]) -> Vec<u8> {
    let mut bytes = format.to_vec();
    bytes.extend([1, jewel_type]);
    for value in seeds {
        bytes.extend(value.to_le_bytes());
    }
    bytes
}

fn component(kind: u8, id: u32, rolls: &[i32]) -> AbyssComponent {
    AbyssComponent {
        kind,
        id,
        rolls: rolls.to_vec(),
    }
}

/// Tecrod table with seeds 100, 102, and 104 and the sockets 26725 and 33631. Only seed 102 of
/// socket 26725 modifies a passive: node 1000 is replaced (local id 3, roll -10), then gets
/// addition 7.
fn tecrod_table() -> Vec<u8> {
    let mut table = header(*b"ABYS", 7, [100, 104, 2]);
    table.extend([2, 0]);
    table.extend(26725_u16.to_le_bytes());
    table.extend(33631_u16.to_le_bytes());
    table.push(0);
    table.push(1);
    table.extend(1000_u16.to_le_bytes());
    table.extend([2, 1, 3, 1]);
    table.extend((-10_i16).to_le_bytes());
    table.extend([2, 7, 0]);
    table.extend([0, 0, 0, 0]);
    table
}

#[test]
fn reads_the_socket_records_of_an_abyss_table() -> TestResult {
    let (bundle, dir) = load("tecrod")?;
    fs::write(dir.join("AbyssTecrod.bin"), tecrod_table())?;
    let expected =
        AbyssModifications::from([(1000, vec![component(1, 400, &[-10]), component(2, 7, &[])])]);
    assert_eq!(bundle.abyss_lookup(7, 102, 26725, &[]), expected);
    assert_eq!(bundle.timeless.seed_range(7), Some((100, 104, 2)));
    // Seeds between the steps or outside the range, other sockets, and other types read nothing.
    for (jewel_type, seed, socket) in [
        (7, 101, 26725),
        (7, 106, 26725),
        (7, 102, 33631),
        (8, 102, 26725),
    ] {
        assert_eq!(
            bundle.abyss_lookup(jewel_type, seed, socket, &[]),
            AbyssModifications::new()
        );
    }
    Ok(())
}

#[test]
fn rejects_a_table_with_the_header_of_another_jewel_type() -> TestResult {
    let (bundle, dir) = load("wrong-type")?;
    let mut table = tecrod_table();
    table[5] = 8;
    fs::write(dir.join("AbyssTecrod.bin"), &table)?;
    assert_eq!(
        bundle.abyss_lookup(7, 102, 26725, &[]),
        AbyssModifications::new()
    );
    assert_eq!(bundle.timeless.seed_range(7), None);
    Ok(())
}

#[test]
fn rejects_a_truncated_table() -> TestResult {
    let (bundle, dir) = load("truncated")?;
    let table = tecrod_table();
    fs::write(dir.join("AbyssTecrod.bin"), &table[..table.len() - 3])?;
    assert_eq!(
        bundle.abyss_lookup(7, 102, 26725, &[]),
        AbyssModifications::new()
    );
    Ok(())
}

/// Zorath table with seeds 1 and 2 and the passives 50 and 60. Seed 1 adds global id 5 with roll
/// 5 to passive 50 and selects passive 60 in the only ascendancy. Seed 2 replaces passive 60.
fn zorath_table() -> Vec<u8> {
    let mut table = header(*b"ABYN", 11, [1, 2, 1]);
    table.extend(2_u16.to_le_bytes());
    table.extend(50_u16.to_le_bytes());
    table.extend(60_u16.to_le_bytes());
    table.extend([1, 2, 1, 1, 5, 0, 0]);
    table.extend([0, 1, 1, 9, 0]);
    table.extend(b"ASCS");
    table.extend(1_u16.to_le_bytes());
    table.push(9);
    table.extend(b"Ascendant");
    table.push(1);
    table.extend(60_u16.to_le_bytes());
    table.push(0);
    table
}

#[test]
fn zorath_reads_the_path_passives_and_the_ascendancy_selection() -> TestResult {
    let (bundle, dir) = load("zorath")?;
    fs::write(dir.join("AbyssZorath.zip"), zorath_table())?;
    // `.zip` files are zlib data, so a raw table only loads from `.bin`.
    assert_eq!(
        bundle.abyss_lookup(11, 1, 0, &[50]),
        AbyssModifications::new()
    );
    let (bundle, dir) = load("zorath-bin")?;
    fs::write(dir.join("AbyssZorath.bin"), zorath_table())?;
    // Passive 70 has no block and passive 60 has no change at seed 1, so only the ascendancy
    // selection keeps passive 60, without a change.
    let expected = AbyssModifications::from([(50, vec![component(2, 5, &[5])]), (60, Vec::new())]);
    assert_eq!(bundle.abyss_lookup(11, 1, 0, &[50, 60, 70]), expected);
    let expected = AbyssModifications::from([(60, vec![component(1, 9, &[])])]);
    assert_eq!(bundle.abyss_lookup(11, 2, 0, &[50, 60]), expected);
    assert_eq!(bundle.timeless.seed_range(11), Some((1, 2, 1)));
    Ok(())
}

#[test]
fn legion_seed_ranges_use_the_item_seed() {
    let luts = pob_data_gen::game_data::TimelessLuts::default();
    assert_eq!(luts.seed_range(1), Some((100, 8000, 1)));
    assert_eq!(luts.seed_range(2), Some((10000, 18000, 1)));
    assert_eq!(luts.seed_range(5), Some((2000, 160_000, 20)));
    assert_eq!(luts.seed_range(7), None);
    assert_eq!(luts.seed_range(12), None);
}

#[test]
fn abyss_components_resolve_to_legion_passives_with_rolls() -> TestResult {
    let (bundle, _) = load("resolve")?;
    let legion = &bundle.legion;
    let addition = component(2, 0, &[-7]);
    let (def, replaces) = addition.resolve(legion).ok_or("no addition")?;
    assert!(!replaces);
    let stat = def.stat("mana_cost").ok_or("no stat")?;
    assert_eq!(addition.roll(stat), Some(-7));
    // The `reduced` wording shows the stored negative roll as a positive number.
    assert_eq!(addition.display_roll(stat), Some(7));
    let (def, replaces) = component(1, 337, &[]).resolve(legion).ok_or("no node")?;
    assert!(replaces);
    assert_eq!(def.id, "abyss_murderous_keystone");
    assert_eq!(component(1, 336, &[]).resolve(legion), None);
    assert_eq!(component(3, 0, &[]).resolve(legion), None);
    Ok(())
}

#[test]
fn abyss_notables_take_the_names_of_their_first_stat() -> TestResult {
    let (bundle, _) = load("names")?;
    let names: Vec<&str> = bundle
        .legion
        .additions
        .iter()
        .map(|def| def.name.as_str())
        .collect();
    // A known stat gives the manual name, else the first stat line. Other passives keep theirs.
    assert_eq!(names, ["Mana Cost", "+5 to Strength", "Notable 3"]);
    Ok(())
}

#[test]
fn truncated_13_byte_abys_header_is_rejected() -> TestResult {
    let (bundle, dir) = load("short-abys")?;
    let mut table = header(*b"ABYS", 7, [100, 100, 1]);
    // 13 bytes total: socket_count = 0, missing byte 13 (`abyssSize`).
    table.push(0);
    fs::write(dir.join("AbyssTecrod.bin"), table)?;
    assert_eq!(bundle.timeless.seed_range(7), None);
    Ok(())
}

#[test]
fn abyss_lut_filters_zorath_ascendancy_passives() -> TestResult {
    let (bundle, dir) = load("zorath-asc-filter")?;
    fs::write(dir.join("AbyssZorath.bin"), zorath_table())?;
    let lut = bundle.abyss_lut(11).ok_or("no Zorath lut")?;
    let path_only = AbyssModifications::from([(50, vec![component(2, 5, &[5])])]);
    let with_asc = AbyssModifications::from([(50, vec![component(2, 5, &[5])]), (60, Vec::new())]);
    assert_eq!(
        lut.lookup_for_ascendancy(&bundle.timeless_index, 1, 0, &[50], Some("Ascendant")),
        with_asc
    );
    assert_eq!(
        lut.lookup_for_ascendancy(&bundle.timeless_index, 1, 0, &[50], Some("Chieftain")),
        path_only
    );
    assert_eq!(
        lut.lookup_for_ascendancy(&bundle.timeless_index, 1, 0, &[50], None),
        path_only
    );
    Ok(())
}
