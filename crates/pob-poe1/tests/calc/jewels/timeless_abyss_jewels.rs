//! Abyss timeless jewel conquests (`Undying Hate`, `PassiveSpec.lua:1133-1294`), with tiny lookup
//! tables written to a temporary directory.

use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build_with_constants, passive_tree_annotations};

use crate::TestResult;

use super::radius_jewels::{Scenario, tree};
use super::timeless_jewels::{timeless_data, write_table};

const TECROD: &str = "Subjugating 100 souls in the thrall of Tecrod";
const ZORATH: &str = "Binding 100 souls to phylacteries to sustain Zorath";

/// Test data with the local ids of every jewel type: 0 is the Intelligence substitute, 1 the
/// `+50 to Strength` keystone, 2 the `+1 to Dexterity` addition, and 3 the `+9 to Intelligence`
/// addition.
fn abyss_data(dir: &str) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = timeless_data(Some(dir))?;
    bundle.timeless_index.local_to_global = vec![vec![[0, 337], [1, 338], [2, 0], [3, 1]]; 11];
    Ok(bundle)
}

/// Header with the single seed 100.
fn header(format: &[u8], jewel_type: u8) -> Vec<u8> {
    let mut bytes = format.to_vec();
    bytes.extend([1, jewel_type, 100, 0, 100, 0, 1, 0]);
    bytes
}

/// Tecrod table of socket 10. Node 13 gets an addition, then the substitute with roll 12, then
/// another addition. Node 15 gets an addition, keystone 21 the `+50 to Strength` keystone, and
/// ascendancy node 22 an addition.
fn write_tecrod(bundle: &GameDataBundle) -> TestResult {
    let mut table = header(b"ABYS", 7);
    table.extend([1, 0, 10, 0, 4]);
    table.extend([13, 0, 3, 2, 2, 0, 1, 0, 1, 12, 0, 2, 3, 0]);
    table.extend([15, 0, 1, 2, 3, 0]);
    table.extend([21, 0, 1, 1, 1, 0]);
    table.extend([22, 0, 1, 2, 2, 0]);
    write_table(bundle, "AbyssTecrod", &table)
}

fn run(
    scenario: &Scenario<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    Ok(calculate_build_with_constants(
        &scenario.doc()?,
        tree,
        data,
        None,
    )?)
}

/// Returns `(Str, Dex, Int)` of the nodes without and with the jewel line.
fn attribute_change(
    line: &'static str,
    nodes: &'static [u32],
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Result<[f64; 3], Box<dyn std::error::Error>> {
    let stats = |out: &Poe1CalcOutput| [out.stat("Str"), out.stat("Dex"), out.stat("Int")];
    let base = stats(&run(
        &Scenario {
            lines: "",
            nodes,
            ..Scenario::default()
        },
        tree,
        data,
    )?);
    let conquered = stats(&run(
        &Scenario {
            lines: line,
            nodes,
            ..Scenario::default()
        },
        tree,
        data,
    )?);
    Ok([0, 1, 2].map(|i| conquered[i] - base[i]))
}

#[test]
fn tecrod_changes_the_passives_of_its_lookup_table() -> TestResult {
    let bundle = abyss_data("tecrod")?;
    write_tecrod(&bundle)?;
    let change = attribute_change(TECROD, &[1, 10, 13, 15, 21, 22], &tree()?, &bundle)?;
    // Keystone 21: +1 becomes +50 Strength. Node 13 loses +10 Dexterity and its first addition,
    // then gets +12 and +9 Intelligence. Node 15 gets +9 Intelligence, node 22 +1 Dexterity.
    assert_eq!(change, [49.0, -9.0, 30.0]);
    Ok(())
}

#[test]
fn abyss_jewels_without_lookup_tables_change_nothing() -> TestResult {
    let bundle = abyss_data("tecrod-missing")?;
    let change = attribute_change(TECROD, &[1, 10, 13, 15, 21], &tree()?, &bundle)?;
    assert_eq!(change, [0.0; 3]);
    Ok(())
}

#[test]
fn tecrod_annotations_list_replaced_and_added_stats() -> TestResult {
    let bundle = abyss_data("tecrod-annotations")?;
    write_tecrod(&bundle)?;
    let scenario = Scenario {
        lines: TECROD,
        nodes: &[1, 10, 13, 15, 21, 22],
        ..Scenario::default()
    };
    let annotations = passive_tree_annotations(&scenario.doc()?, &tree()?, &bundle);
    let summary: Vec<(u32, &str, bool, Vec<&str>)> = annotations
        .timeless_nodes
        .iter()
        .map(|node: &TimelessNodeAnnotation| {
            let stats = node.stats.iter().map(String::as_str).collect();
            (
                node.node_id,
                node.display_name.as_str(),
                node.replaced,
                stats,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                13,
                "Conquered substitute",
                true,
                vec!["+12 to Intelligence", "+9 to Intelligence"]
            ),
            (15, "Node 15", false, vec!["+9 to Intelligence"]),
            (
                21,
                "Conquered karui_keystone_1",
                true,
                vec!["+50 to Strength"]
            ),
            (22, "Node 22", false, vec!["+1 to Dexterity"]),
        ]
    );
    assert!(
        annotations
            .timeless_nodes
            .iter()
            .all(|node| node.jewel_name == "Test Jewel")
    );
    Ok(())
}

/// Zorath table: passive 22 gets the `+9 to Intelligence` addition, and the only ascendancy
/// selects passive 22.
fn write_zorath(bundle: &GameDataBundle) -> TestResult {
    let mut table = header(b"ABYN", 11);
    table.extend([1, 0, 22, 0]);
    table.extend([1, 2, 3, 0]);
    table.extend(b"ASCS");
    table.extend([1, 0, 1, b'X', 1, 22, 0]);
    write_table(bundle, "AbyssZorath", &table)
}

#[test]
fn zorath_needs_an_allocated_path_to_the_class_start() -> TestResult {
    let bundle = abyss_data("zorath")?;
    write_zorath(&bundle)?;
    let nodes = &[1, 10, 22];
    // The test tree has no links, so the socket has no path and Zorath reads nothing.
    assert_eq!(
        attribute_change(ZORATH, nodes, &tree()?, &bundle)?,
        [0.0; 3]
    );
    let mut linked = tree()?;
    for node in &mut linked.nodes {
        match node.id {
            1 => node.out_edges.push(10),
            10 => node.in_edges.push(1),
            _ => {}
        }
    }
    // With the link, the seed selects ascendancy passive 22, which gets its addition.
    assert_eq!(
        attribute_change(ZORATH, nodes, &linked, &bundle)?,
        [0.0, 0.0, 9.0]
    );
    Ok(())
}
