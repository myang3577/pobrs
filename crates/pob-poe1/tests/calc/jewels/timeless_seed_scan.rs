//! Timeless jewel seed scan and catalog (`FindTimelessJewel` in `TreeTab.lua`), with tiny lookup
//! tables written to a temporary directory.

use std::collections::HashSet;

use pob_core::build_xml::TreeSpec;
use pob_data_gen::game_data::{
    GameDataBundle, LegionData, TimelessNodeChange, TimelessSmallPassives,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeAscendancy};
use pob_poe1::calc::{
    TimelessScanError, TimelessSeedScan, timeless_jewel_kind, timeless_jewel_kinds,
};

use super::radius_jewels::{Scenario, tree};
use super::timeless_jewels::{legion_node, timeless_data, vaal_data, write_table};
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

fn with_node(
    mut tree: PassiveTreeData,
    id: u32,
    name: &str,
    kind: NodeKind,
    ascendancy: Option<&str>,
    template: u32,
) -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut node = tree.node(template).ok_or("missing template node")?.clone();
    node.id = id;
    name.clone_into(&mut node.name);
    node.kind = kind;
    node.ascendancy_name = ascendancy.map(str::to_owned);
    node.stats.clear();
    node.out_edges.clear();
    node.in_edges.clear();
    tree.nodes.push(node);
    Ok(serde_json::from_value(serde_json::to_value(&tree)?)?)
}

#[test]
fn lethal_pride_scan_reads_each_seed_of_the_notable() -> TestResult {
    let bundle = timeless_data("scan-lethal")?;
    // Seed 10007 adds `add_1`. Every other seed substitutes the notable.
    let mut table = vec![0; LETHAL_PRIDE_SEEDS];
    table[7] = 1;
    write_table(&bundle, "LethalPride", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 2, 10, None)?;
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
fn a_scan_of_some_passives_skips_the_others() -> TestResult {
    let bundle = timeless_data("scan-allocated")?;
    write_table(&bundle, "LethalPride", &vec![0; LETHAL_PRIDE_SEEDS])?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(
        &bundle,
        &tree,
        &spec(&[1, 10]),
        2,
        10,
        Some(&HashSet::from([1, 10])),
    )?;
    assert_eq!(scan.candidate_count(), 0);
    assert_eq!(scan.seed_nodes(10005), []);
    let scan = TimelessSeedScan::new(
        &bundle,
        &tree,
        &spec(&[1, 10, 15]),
        2,
        10,
        Some(&HashSet::from([1, 10, 15])),
    )?;
    assert_eq!(scan.candidate_count(), 1);
    Ok(())
}

/// Upstream counts the small passives of the radius for `Total Strength` (`targetSmallNodes`):
/// attribute passives apart from the others, without notables, keystones, and sockets.
#[test]
fn lethal_pride_scan_counts_the_small_passives_of_the_radius() -> TestResult {
    let bundle = timeless_data("scan-smalls")?;
    write_table(&bundle, "LethalPride", &vec![0; LETHAL_PRIDE_SEEDS])?;
    let mut vanity = vec![0; 7901];
    vanity[5] = 2;
    vanity.extend([0, 15]);
    write_table(&bundle, "GloriousVanity", &vanity)?;
    let tree = with_node(tree()?, 30, "Strength", NodeKind::Normal, None, 11)?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 2, 10, None)?;
    assert_eq!(
        scan.small_passives(),
        TimelessSmallPassives {
            attribute: 1,
            other: 8
        }
    );
    let only = HashSet::from([1, 10, 11, 15, 30]);
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 2, 10, Some(&only))?;
    assert_eq!(
        scan.small_passives(),
        TimelessSmallPassives {
            attribute: 1,
            other: 1
        }
    );
    // Glorious Vanity changes each small passive by its seed.
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 1, 10, None)?;
    assert_eq!(scan.small_passives(), TimelessSmallPassives::default());
    Ok(())
}

#[test]
fn glorious_vanity_scan_rolls_the_substitute() -> TestResult {
    let bundle = timeless_data("scan-vanity")?;
    // Sizes of the seeds of notable 15, then its data. Seed 105 has local id 0 and roll 15.
    let mut table = vec![0; 7901];
    table[5] = 2;
    table.extend([0, 15]);
    write_table(&bundle, "GloriousVanity", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 1, 10, None)?;
    assert_eq!(scan.seed_nodes(104), []);
    assert_eq!(scan.seed_nodes(105)[0].mods[0].def.id, "substitute");
    assert_eq!(scan.seed_nodes(105)[0].mods[0].rolls, [Some(15.0), None]);
    let change = scan.node_change(105, 15).ok_or("no change")?;
    assert_eq!(change.name, "Conquered substitute");
    assert_eq!(change.stat_lines, ["+15 to Intelligence"]);
    assert!(change.replaced);
    Ok(())
}

#[test]
fn scan_rejects_unknown_types_sockets_and_missing_tables() -> TestResult {
    let bundle = timeless_data("scan-missing")?;
    let tree = with_node(
        tree()?,
        99,
        "Charm Socket",
        NodeKind::JewelSocket,
        Some("Primalist"),
        10,
    )?;
    assert!(tree.node(99).is_some());
    let spec = spec(&[1, 10]);
    let error = |jewel_type, socket| {
        TimelessSeedScan::new(&bundle, &tree, &spec, jewel_type, socket, None).err()
    };
    assert_eq!(error(12, 10), Some(TimelessScanError::UnknownJewelType(12)));
    assert_eq!(error(2, 15), Some(TimelessScanError::NotASocket(15)));
    // Child cluster expansion sockets and ascendancy Charm sockets are rejected.
    assert_eq!(error(2, 6910), Some(TimelessScanError::NotASocket(6910)));
    assert_eq!(error(2, 99), Some(TimelessScanError::NotASocket(99)));
    let dir = bundle.timeless.dir().ok_or("no timeless directory")?;
    std::fs::remove_file(dir.join("BrutalRestraint.zip"))?;
    for (jewel_type, file) in [(3, "BrutalRestraint.zip"), (7, "AbyssTecrod.zip")] {
        let err = error(jewel_type, 10);
        assert!(
            matches!(&err, Some(TimelessScanError::Table(message)) if message.contains(file)),
            "{err:?}"
        );
    }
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
    let bundle = timeless_data("scan-text")?;
    let mut table = vec![0; LETHAL_PRIDE_SEEDS];
    table[5] = 1;
    write_table(&bundle, "LethalPride", &table)?;
    let kind = timeless_jewel_kind(2).ok_or("no Lethal Pride")?;
    let line = kind.seed_line(10005, "kaom");
    assert_eq!(line, "Commanded leadership over 10005 warriors under Kaom");
    assert_eq!(
        kind.seed_line(10005, "KAOM"),
        "Commanded leadership over 10005 warriors under Kaom"
    );
    let out = Scenario {
        lines: &line,
        nodes,
        ..Scenario::default()
    }
    .run_with(&bundle)?;
    assert_eq!(out.stat("Int") - base.stat("Int"), 9.0);
    let text = kind.item_text(10005, "KAOM");
    assert!(text.starts_with("Rarity: UNIQUE\nLethal Pride\nTimeless Jewel\n"));
    assert!(text.contains("\nRadius: Large\n"));
    assert!(text.contains("Commanded leadership over 10005 warriors under Kaom\n"));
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
            legion_node("abyss_murderous_keystone", &[], None),
            legion_node("abyss_searching_keystone", &[], None),
            legion_node("abyss_hypnotic_keystone", &[], None),
            legion_node("abyss_ghastly_keystone", &[], None),
        ],
        additions: vec![
            legion_node("karui_notable_a", &["+3 to Strength"], None),
            legion_node("karui_small_strength", &["+4 to Strength"], None),
        ],
        ..LegionData::default()
    };
    let tables = serde_json::json!({"game": "poe1", "upstream_commit": "t"});
    let Ok(mut data) =
        serde_json::from_value::<GameDataBundle>(pob_fixtures::complete_game_data(tables))
    else {
        return;
    };
    data.legion = legion.clone();
    let Some(glorious_vanity) = timeless_jewel_kind(1) else {
        return;
    };
    let vaal_names: Vec<_> = glorious_vanity
        .conquerors(&data)
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(vaal_names, ["Doryani", "Xibaqua", "Mazcotl"]);
    // Legacy conquerors and aliases stay recognized for item parsing.
    assert!(glorious_vanity.has_conqueror("Ahuana") && glorious_vanity.has_conqueror("Zerphi"));
    let Some(lethal_pride) = timeless_jewel_kind(2) else {
        return;
    };
    let conquerors = lethal_pride.conquerors(&data);
    let names: Vec<_> = conquerors.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Kaom", "Rakiata", "Akoya"]);
    assert_eq!(
        conquerors[0].keystone.as_deref(),
        Some("Conquered karui_keystone_1")
    );
    assert!(lethal_pride.has_conqueror(" AKOYA ") && lethal_pride.has_conqueror("Kiloava"));
    assert!(!lethal_pride.has_conqueror("Doryani"));
    let mods: Vec<_> = lethal_pride
        .searchable_mods(&legion)
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces))
        .collect();
    assert_eq!(mods, [("karui_notable_a", true), ("karui_notable_b", true)]);
    // Abyssal types 7-10 resolve keystones without a `_1` suffix; Zorath has none.
    for (id, expected) in [
        (7, Some("Conquered abyss_murderous_keystone")),
        (8, Some("Conquered abyss_searching_keystone")),
        (9, Some("Conquered abyss_hypnotic_keystone")),
        (10, Some("Conquered abyss_ghastly_keystone")),
        (11, None),
    ] {
        let Some(kind) = timeless_jewel_kind(id) else {
            return;
        };
        assert_eq!(kind.conquerors(&data)[0].keystone.as_deref(), expected);
    }
}

#[test]
fn conqueror_keystones_come_from_the_client_tables() -> TestResult {
    let tables = serde_json::json!({"game": "poe1", "upstream_commit": "t"});
    let mut data: GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    data.legion.nodes = vec![
        legion_node("vaal_keystone_1", &["+1 to Strength"], None),
        legion_node("vaal_keystone_3", &["+3 to Strength"], None),
    ];
    let glorious_vanity = timeless_jewel_kind(1).ok_or("no Glorious Vanity")?;
    let doryani = |data: &GameDataBundle| glorious_vanity.conquerors(data)[0].keystone.clone();
    assert_eq!(doryani(&data).as_deref(), Some("Conquered vaal_keystone_3"));
    // Doryani gives the keystone of `ConquerorIndex` 3 of `Vaal`.
    let vaal = data
        .timeless_jewel_types
        .iter_mut()
        .find(|kind| kind.id == "Vaal")
        .ok_or("no Vaal jewel type")?;
    for keystone in &mut vaal.keystones {
        if keystone.conqueror_index == 3 {
            "vaal_keystone_1".clone_into(&mut keystone.passive);
        }
    }
    assert_eq!(doryani(&data).as_deref(), Some("Conquered vaal_keystone_1"));
    Ok(())
}

#[test]
fn glorious_vanity_scans_small_passives_and_combination_entries() -> TestResult {
    let mut bundle = vaal_data("scan-vanity-combos")?;
    bundle.timeless_index.nodes[0].size = 14;
    // Seed 105: 6-byte Might of the Vaal on notable 15 + 2-byte small passive 13.
    // Seed 106: 8-byte Legacy of the Vaal on notable 15.
    let mut table = vec![0; 2 * 7901];
    table[5] = 6;
    table[6] = 8;
    table[7901 + 5] = 2;
    table.extend([1, 1, 2, 12, 14, 16]);
    table.extend([22, 22, 1, 22, 10, 11, 12, 13]);
    table.extend([0, 17]);
    write_table(&bundle, "GloriousVanity", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 1, 10, None)?;
    let seed_105 = scan.seed_nodes(105);
    let ids_13: Vec<_> = seed_105
        .iter()
        .find(|node| node.node_id == 13)
        .ok_or("small passive 13 expected")?
        .mods
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces))
        .collect();
    assert_eq!(ids_13, [("substitute", true)]);
    let change_13 = scan.node_change(105, 13).ok_or("no change 13")?;
    assert_eq!(change_13.stat_lines, ["+17 to Intelligence"]);
    let ids_15: Vec<_> = seed_105
        .iter()
        .find(|node| node.node_id == 15)
        .ok_or("notable 15 expected")?
        .mods
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces, m.rolls))
        .collect();
    // The repeated addition 1 weighs the sum of its values in the tree search.
    assert_eq!(
        ids_15,
        [
            ("vaal_notable_random_offense", true, [None, None]),
            ("add_1", false, [Some(26.0), None]),
            ("add_2", false, [Some(16.0), None]),
        ]
    );
    let change_15 = scan.node_change(105, 15).ok_or("no change 15")?;
    assert_eq!(
        change_15.stat_lines,
        ["+3 to Strength", "+26 to Intelligence", "+16 to Strength"]
    );
    let seed_106 = scan.seed_nodes(106);
    let ids_106: Vec<_> = seed_106[0]
        .mods
        .iter()
        .map(|m| (m.def.id.as_str(), m.replaces))
        .collect();
    assert_eq!(
        ids_106,
        [
            ("vaal_notable_random_defence", true),
            ("add_1", false),
            ("add_22", false),
        ]
    );
    Ok(())
}

#[test]
fn elegant_hubris_scans_in_steps_of_twenty() -> TestResult {
    let mut bundle = timeless_data("scan-hubris")?;
    bundle.timeless_index.local_to_global[4] = vec![[7, 338]];
    let mut table = vec![0; 7901];
    table[1] = 7;
    write_table(&bundle, "ElegantHubris", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10]), 5, 10, None)?;
    assert_eq!(scan.seed_range(), (2000, 160_000, 20));
    assert_eq!(scan.seeds().len(), 7901);
    assert_eq!(scan.seed_nodes(2020)[0].mods[0].def.id, "karui_keystone_1");
    assert_eq!(scan.seed_nodes(2005), []);
    assert_eq!(scan.node_change(2005, 15), None);
    Ok(())
}

#[test]
fn abyss_tecrod_scan_reads_socket_seeds_and_respects_allocated_only() -> TestResult {
    let mut bundle = timeless_data("scan-tecrod")?;
    bundle.timeless_index.local_to_global = vec![vec![[0, 337], [2, 0], [3, 1]]; 11];
    // ABYS header: seeds 100..=101 step 1, 1 socket (10).
    // Seed 100 modifies notable 15 (+9 Int addition); seed 101 substitutes node 13 (roll 14).
    let mut table = b"ABYS".to_vec();
    table.extend([1, 7, 100, 0, 101, 0, 1, 0, 1, 0, 10, 0]);
    table.extend([1, 15, 0, 1, 2, 3, 0]);
    table.extend([1, 13, 0, 1, 1, 0, 1, 14, 0]);
    write_table(&bundle, "AbyssTecrod", &table)?;
    let tree = tree()?;
    let scan = TimelessSeedScan::new(&bundle, &tree, &spec(&[1, 10, 15]), 7, 10, None)?;
    assert_eq!(scan.seed_range(), (100, 101, 1));
    assert_eq!(scan.seed_nodes(100)[0].node_id, 15);
    assert_eq!(scan.seed_nodes(101)[0].node_id, 13);
    assert_eq!(scan.seed_nodes(101)[0].mods[0].rolls, [Some(14.0), None]);
    let change = scan.node_change(101, 13).ok_or("no change 13")?;
    assert_eq!(change.stat_lines, ["+14 to Intelligence"]);
    assert!(change.replaced);
    let alloc = TimelessSeedScan::new(
        &bundle,
        &tree,
        &spec(&[1, 10, 15]),
        7,
        10,
        Some(&HashSet::from([1, 10, 15])),
    )?;
    assert_eq!(alloc.seed_nodes(100)[0].node_id, 15);
    assert_eq!(alloc.seed_nodes(101), []);
    Ok(())
}

#[test]
fn abyss_zorath_scan_scopes_ascendancy_passives_to_active_ascendancy() -> TestResult {
    let mut bundle = timeless_data("scan-zorath")?;
    bundle.timeless_index.local_to_global = vec![vec![[3, 1]]; 11];
    let mut tree = tree()?;
    tree.classes[0].ascendancies = vec![
        TreeAscendancy {
            id: "Chieftain".to_owned(),
            name: "Chieftain".to_owned(),
            internal_id: None,
            node_ascendancy: None,
            background: None,
            flavour: None,
        },
        TreeAscendancy {
            id: "Berserker".to_owned(),
            name: "Berserker".to_owned(),
            internal_id: None,
            node_ascendancy: None,
            background: None,
            flavour: None,
        },
    ];
    for node in &mut tree.nodes {
        match node.id {
            1 => node.out_edges.push(10),
            10 => node.in_edges.push(1),
            _ => {}
        }
    }
    // Add a Berserker ascendancy notable (node 26) alongside Chieftain's node 22.
    let tree = with_node(
        tree,
        26,
        "Berserker Notable",
        NodeKind::Notable,
        Some("Berserker"),
        22,
    )?;
    assert!(tree.node(26).is_some());
    // ABYN header: seed 100..=100, 3 blocks: path node 1, Chieftain node 22, Berserker node 26.
    let mut table = b"ABYN".to_vec();
    table.extend([1, 11, 100, 0, 100, 0, 1, 0]);
    table.extend(3_u16.to_le_bytes());
    for id in [1_u16, 22, 26] {
        table.extend(id.to_le_bytes());
    }
    for _ in 0..3 {
        table.extend([1, 2, 3, 0]);
    }
    table.extend(b"ASCS");
    table.extend(2_u16.to_le_bytes());
    table.push(9);
    table.extend(b"Chieftain");
    table.extend([1, 22, 0]);
    table.push(9);
    table.extend(b"Berserker");
    table.extend([1, 26, 0]);
    write_table(&bundle, "AbyssZorath", &table)?;

    let matched_ids = |ascend_class_id: Option<u32>| -> Result<Vec<u32>, TimelessScanError> {
        let mut s = spec(&[1, 10]);
        s.ascend_class_id = ascend_class_id;
        let scan = TimelessSeedScan::new(&bundle, &tree, &s, 11, 10, None)?;
        Ok(scan
            .seed_nodes(100)
            .into_iter()
            .map(|node| node.node_id)
            .collect())
    };
    assert_eq!(matched_ids(Some(1))?, [1, 22]);
    assert_eq!(matched_ids(Some(2))?, [1, 26]);
    assert_eq!(matched_ids(None)?, [1]);
    assert_eq!(matched_ids(Some(0))?, [1]);
    Ok(())
}
