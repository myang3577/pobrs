//! Timeless jewel seed scan and catalog (`FindTimelessJewel` in `TreeTab.lua`), with tiny lookup
//! tables written to a temporary directory.

use pob_core::build_xml::TreeSpec;
use pob_data_gen::game_data::LegionData;
use pob_poe1::calc::{
    TimelessNodeChange, TimelessScanError, TimelessSeedScan, timeless_jewel_kind,
    timeless_jewel_kinds,
};

use super::radius_jewels::{Scenario, tree};
use super::timeless_jewels::{legion_node, timeless_data, write_table};
use crate::TestResult;

/// Number of seeds of Lethal Pride (10000 to 18000).
const LETHAL_PRIDE_SEEDS: usize = 8001;

fn spec(nodes: &[u32]) -> TreeSpec {
    TreeSpec {
        class_id: Some(1),
        nodes: nodes.to_vec(),
        ..TreeSpec::default()
    }
}

#[test]
fn lethal_pride_scan_reads_each_seed_of_the_notable() -> TestResult {
    let bundle = timeless_data(Some("scan-lethal"))?;
    // Seed 10007 adds `add_1`. Every other seed substitutes the notable.
    let mut table = vec![0; LETHAL_PRIDE_SEEDS];
    table[7] = 1;
    write_table(&bundle, "LethalPride", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 2, 10, false)?;
    assert_eq!(scan.seed_range(), (10000, 18000, 1));
    assert_eq!(scan.seeds().len(), LETHAL_PRIDE_SEEDS);
    assert_eq!(scan.candidate_count(), 1);
    let nodes = scan.seed_nodes(10007);
    let [node] = nodes.as_slice() else {
        return Err("one changed notable expected".into());
    };
    assert_eq!(node.node_id, 15);
    let ids: Vec<_> = node
        .mods
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces))
        .collect();
    assert_eq!(ids, [("add_1", false)]);
    assert_eq!(
        scan.node_change(10007, 15),
        Some(TimelessNodeChange {
            name: "Node 15".to_owned(),
            stat_lines: vec!["+9 to Intelligence".to_owned()],
            replaced: false,
        })
    );
    let ids: Vec<_> = scan.seed_nodes(10005)[0]
        .mods
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces))
        .collect();
    assert_eq!(ids, [("substitute", true)]);
    assert_eq!(scan.node_change(9999, 15), None);
    Ok(())
}

#[test]
fn allocated_only_scan_skips_unallocated_notables() -> TestResult {
    let bundle = timeless_data(Some("scan-allocated"))?;
    write_table(&bundle, "LethalPride", &vec![0; LETHAL_PRIDE_SEEDS])?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 2, 10, true)?;
    assert_eq!(scan.candidate_count(), 0);
    assert_eq!(scan.seed_nodes(10005), []);
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10, 15]), 2, 10, true)?;
    assert_eq!(scan.candidate_count(), 1);
    Ok(())
}

#[test]
fn glorious_vanity_scan_rolls_the_substitute() -> TestResult {
    let bundle = timeless_data(Some("scan-vanity"))?;
    // Sizes of the seeds of notable 15, then its data. Seed 105 has local id 0 and roll 15.
    let mut table = vec![0; 7901];
    table[5] = 2;
    table.extend([0, 15]);
    write_table(&bundle, "GloriousVanity", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 1, 10, false)?;
    assert_eq!(scan.seed_nodes(104), []);
    assert_eq!(scan.seed_nodes(105)[0].mods[0].def.id, "substitute");
    let change = scan.node_change(105, 15).ok_or("no change")?;
    assert_eq!(change.name, "Conquered substitute");
    assert_eq!(change.stat_lines, ["+15 to Intelligence"]);
    assert!(change.replaced);
    Ok(())
}

#[test]
fn scan_rejects_unknown_types_sockets_and_missing_tables() -> TestResult {
    let bundle = timeless_data(Some("scan-missing"))?;
    let tree = tree()?;
    let spec = spec(&[1, 10]);
    let error = |jewel_type, socket| {
        TimelessSeedScan::new(&bundle, &tree, &spec, jewel_type, socket, false).err()
    };
    assert_eq!(error(12, 10), Some(TimelessScanError::UnknownJewelType(12)));
    assert_eq!(error(2, 15), Some(TimelessScanError::NotASocket(15)));
    assert_eq!(
        error(3, 10),
        Some(TimelessScanError::MissingTable("Brutal Restraint"))
    );
    assert_eq!(
        error(7, 10),
        Some(TimelessScanError::MissingTable("Abyss Tecrod"))
    );
    Ok(())
}

#[test]
fn generated_item_text_conquers_with_the_exact_seed() -> TestResult {
    let nodes = &[1, 10, 15];
    let base = Scenario {
        nodes,
        ..Scenario::default()
    }
    .run()?;
    let bundle = timeless_data(Some("scan-text"))?;
    let mut table = vec![0; LETHAL_PRIDE_SEEDS];
    table[5] = 1;
    write_table(&bundle, "LethalPride", &table)?;
    let kind = timeless_jewel_kind(2).ok_or("no Lethal Pride")?;
    let line = kind.seed_line(10005, "kaom");
    assert_eq!(line, "Commanded leadership over 10005 warriors under Kaom");
    let out = Scenario {
        lines: &line,
        nodes,
        ..Scenario::default()
    }
    .run_with(&bundle)?;
    assert_eq!(out.stat("Int") - base.stat("Int"), 9.0);
    let text = kind.item_text(10005, "Kaom");
    assert!(text.starts_with("Rarity: UNIQUE\nLethal Pride\nTimeless Jewel\n"));
    assert!(text.contains("\nRadius: Large\n"));
    assert!(text.ends_with("Passives in radius are Conquered by the Karui\nHistoric"));
    let zorath = timeless_jewel_kind(11).ok_or("no Zorath")?;
    assert_eq!(
        zorath.seed_line(150, "Zorath"),
        "Binding 150 souls to phylacteries to sustain Zorath"
    );
    assert!(!zorath.item_text(150, "Zorath").contains("Radius"));
    Ok(())
}

#[test]
fn catalog_lists_every_type_with_conquerors_and_searchable_mods() {
    let ids: Vec<u8> = timeless_jewel_kinds().iter().map(|kind| kind.id).collect();
    assert_eq!(ids, (1..=11).collect::<Vec<u8>>());
    let legion = LegionData {
        nodes: vec![
            legion_node("karui_keystone_1", &["+50 to Strength"], None),
            legion_node("karui_notable_b", &["+1 to Strength"], None),
            legion_node("karui_notable_a", &["+2 to Strength"], None),
        ],
        additions: vec![
            legion_node("karui_notable_a", &["+3 to Strength"], None),
            legion_node("karui_small_strength", &["+4 to Strength"], None),
        ],
        ..LegionData::default()
    };
    let Some(lethal_pride) = timeless_jewel_kind(2) else {
        return;
    };
    let conquerors = lethal_pride.conquerors(&legion);
    let names: Vec<_> = conquerors.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Kaom", "Rakiata", "Kiloava", "Akoya"]);
    assert_eq!(
        conquerors[0].keystone.as_deref(),
        Some("Conquered karui_keystone_1")
    );
    assert!(lethal_pride.has_conqueror(" AKOYA ") && !lethal_pride.has_conqueror("Doryani"));
    let mods: Vec<_> = lethal_pride
        .searchable_mods(&legion)
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces))
        .collect();
    assert_eq!(mods, [("karui_notable_a", true), ("karui_notable_b", true)]);
}
