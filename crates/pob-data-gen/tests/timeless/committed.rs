//! Regression tests for the committed `PoE` 1 timeless jewel tables generated from the client
//! install and GGG's passive tree export, plus a data-change check on table lookup.

use std::fs;
use std::path::{Path, PathBuf};

use pob_data_gen::game_data::{
    LegionSource, TIMELESS_ADDITIONS, TimelessIndex, TimelessLuts, ZORATH,
};
use pob_fixtures::{DesktopFixture, write_timeless_table};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed_index() -> Result<TimelessIndex, Box<dyn std::error::Error>> {
    let bytes = fs::read(repo().join("data-src/poe1/timeless/timeless_index.json"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn committed_legion() -> Result<LegionSource, Box<dyn std::error::Error>> {
    Ok(LegionSource::from_path(
        &repo().join("data-src/poe1/timeless/legion.json"),
    )?)
}

fn resolve_replacement_id(legion: &LegionSource, global_id: u32) -> Option<&str> {
    let idx = usize::try_from(global_id.checked_sub(TIMELESS_ADDITIONS)?).ok()?;
    legion.nodes.get(idx).map(|node| node.id.as_str())
}

#[test]
fn committed_tables_match_client_rng_and_tree_walk() -> TestResult {
    let index = committed_index()?;
    let legion = committed_legion()?;
    let luts = TimelessLuts::new(repo().join("data/timeless"));

    // Glorious Vanity rejection-sampling fixes resize these five passives in timeless_index.
    for (node_id, expected_size) in [
        (29_049, 28_459),
        (31_513, 28_472),
        (45_350, 28_358),
        (49_445, 28_316),
        (54_776, 28_712),
    ] {
        let actual = index.node(node_id).map(|node| node.size);
        assert_eq!(actual, Some(expected_size), "node {node_id}");
    }

    // Elegant Hubris (seed 21900 -> effective 1095) and Heroic Tragedy (seed 1095) on Champion of
    // the Cause (33718) both hit a TinyMT32 draw above the rejection-sampling limit.
    let hubris = luts.legion_lut(5, &index)?;
    let hubris_global = index.global_id(5, u32::from(hubris.lookup(&index, 21_900, 33_718)[0]));
    assert_eq!(
        resolve_replacement_id(&legion, hubris_global),
        Some("eternal_notable_mana_regen_1")
    );
    let tragedy = luts.legion_lut(6, &index)?;
    let tragedy_global = index.global_id(6, u32::from(tragedy.lookup(&index, 1095, 33_718)[0]));
    assert_eq!(
        resolve_replacement_id(&legion, tragedy_global),
        Some("kalguur_notable_21")
    );

    // Abyss Zorath uses grantedPassivePoints == 0, so Assassin seed 6696 picks Opportunistic
    // (19083), matching the in-game 3.30 result.
    let zorath = luts.abyss_lut(ZORATH)?;
    let assassin = zorath.lookup_for_ascendancy(&index, 6696, 41_263, &[], Some("Assassin"));
    assert!(
        assassin.contains_key(&19_083),
        "expected Opportunistic (19083), got {:?}",
        assassin.keys().collect::<Vec<_>>()
    );

    // Abyss Tecrod walks the 3.30 client graph (including the 72 blight_grown_* proxy nodes
    // attached to the 6 outer Large Jewel Sockets), affecting 37 passives for socket 2491 seed 100.
    let tecrod = luts.abyss_lut(7)?;
    let affected = tecrod.lookup(&index, 100, 2491, &[]);
    assert_eq!(affected.len(), 37);
    Ok(())
}

#[test]
fn changing_table_and_index_data_changes_the_lookup_result() -> TestResult {
    let mut index = committed_index()?;
    let legion = committed_legion()?;
    let temp = DesktopFixture::new("timeless_data_change")?;

    // Copy HeroicTragedy.zip and flip the cell for passive 33718, seed 1095 via local_to_global.
    let src = repo().join("data/timeless/HeroicTragedy.zip");
    fs::copy(&src, temp.root().join("HeroicTragedy.zip"))?;
    let luts = TimelessLuts::new(temp.root().to_path_buf());
    let lut = luts.legion_lut(6, &index)?;
    let local = u32::from(lut.lookup(&index, 1095, 33_718)[0]);
    let before = resolve_replacement_id(&legion, index.global_id(6, local));
    assert_eq!(before, Some("kalguur_notable_21"));

    // Remap that local id in the index to another replacement passive and verify the lookup moves.
    let entry = index.local_to_global[5]
        .iter_mut()
        .find(|pair| pair[0] == local)
        .ok_or("missing local id in Heroic Tragedy index")?;
    let alternate_global = TIMELESS_ADDITIONS + 168;
    assert_ne!(entry[1], alternate_global);
    entry[1] = alternate_global;
    let after = resolve_replacement_id(&legion, index.global_id(6, local));
    assert_eq!(after, Some("kalguur_notable_15"));

    // Also verify mutating a written Abyss table file changes the ascendancy selection.
    let mut abyn = Vec::new();
    abyn.extend_from_slice(b"ABYN");
    abyn.extend_from_slice(&[1, ZORATH]);
    for val in [6696_u16, 6696, 1, 1, 19_083] {
        abyn.extend_from_slice(&val.to_le_bytes());
    }
    abyn.push(0);
    abyn.extend_from_slice(b"ASCS");
    abyn.extend_from_slice(&1_u16.to_le_bytes());
    abyn.push(8);
    abyn.extend_from_slice(b"Assassin");
    abyn.push(1);
    abyn.extend_from_slice(&19_083_u16.to_le_bytes());
    write_timeless_table(&temp.root().join("AbyssZorath.zip"), &abyn)?;
    let first = TimelessLuts::new(temp.root().to_path_buf())
        .abyss_lut(ZORATH)?
        .lookup_for_ascendancy(&index, 6696, 0, &[], Some("Assassin"));
    assert!(first.contains_key(&19_083));

    let last_two = abyn.len() - 2;
    abyn[last_two..].copy_from_slice(&19_598_u16.to_le_bytes());
    write_timeless_table(&temp.root().join("AbyssZorath.zip"), &abyn)?;
    let second = TimelessLuts::new(temp.root().to_path_buf())
        .abyss_lut(ZORATH)?
        .lookup_for_ascendancy(&index, 6696, 0, &[], Some("Assassin"));
    assert!(second.contains_key(&19_598) && !second.contains_key(&19_083));
    Ok(())
}
