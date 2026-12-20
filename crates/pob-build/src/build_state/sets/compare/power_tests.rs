//! The compare power report of upstream `CompareTab:ComparePowerBuilder`.

use super::tests::{build_xml, loaded};
use crate::build_state::passive::cluster_tests;
use crate::{
    BuildError, CancelToken, ComparePowerCategories, ComparePowerCategory, ComparePowerRow,
    ComparePowerSnapshot, WorkProgress,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL: ComparePowerCategories = ComparePowerCategories {
    tree: true,
    items: true,
    skill_gems: true,
    support_gems: true,
    config: true,
};

fn ring(name: &str, life: u32) -> String {
    format!("Rarity: UNIQUE\n{name}\nGold Ring\nImplicits: 0\n+{life} to maximum Life")
}

fn items_xml(ring_text: &str) -> String {
    format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">{ring_text}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>"
    )
}

/// A build with a ring and one passive node, compared with a build with a better ring and two
/// passive nodes.
fn ring_snapshot() -> Result<ComparePowerSnapshot, Box<dyn std::error::Error>> {
    let mut state = loaded(&build_xml(10, "1", &items_xml(&ring("Band", 20))))?;
    state.add_compared_build(
        &build_xml(10, "1,2", &items_xml(&ring("Loop", 50))),
        "Other",
    )?;
    Ok(state.compare_power_snapshot(0)?)
}

#[test]
fn a_canceled_report_stops_with_an_error() -> TestResult {
    let snapshot = ring_snapshot()?;
    let cancel = CancelToken::new();
    cancel.cancel();
    let report = snapshot.compute("Life", ALL, &cancel, &WorkProgress::new());
    assert!(matches!(report, Err(BuildError::Canceled)), "{report:?}");
    Ok(())
}

#[test]
fn the_progress_of_a_report_ends_at_100_percent() -> TestResult {
    let snapshot = ring_snapshot()?;
    let progress = WorkProgress::new();
    snapshot.compute("Life", ALL, &CancelToken::new(), &progress)?;
    assert_eq!(progress.percent(), 100);
    Ok(())
}

#[test]
fn nodes_and_items_of_the_compared_build_have_their_change() -> TestResult {
    let snapshot = ring_snapshot()?;
    let strength = snapshot.compute("Str", ALL, &CancelToken::new(), &WorkProgress::new())?;
    assert_eq!(
        strength.rows,
        [ComparePowerRow {
            category: ComparePowerCategory::Tree,
            name: "Bonus".to_owned(),
            impact: 10.0,
            percent: 50.0,
            points: Some(1),
            per_point: Some(10.0),
            node_id: Some(2),
            item_id: None,
            rarity: None,
        }]
    );
    let life = snapshot.compute("Life", ALL, &CancelToken::new(), &WorkProgress::new())?;
    let rows: Vec<_> = life
        .rows
        .iter()
        .map(|row| {
            (
                row.category,
                row.name.as_str(),
                row.impact,
                row.item_id,
                row.rarity.as_deref(),
            )
        })
        .collect();
    // 10 Strength gives 5 life.
    assert_eq!(
        rows,
        [
            (ComparePowerCategory::Tree, "Bonus", 5.0, None, None),
            (
                ComparePowerCategory::Item,
                "Loop, Gold Ring, Ring 1",
                30.0,
                Some(1),
                Some("UNIQUE")
            )
        ]
    );
    let none = ComparePowerCategories {
        tree: false,
        items: false,
        ..ALL
    };
    assert_eq!(
        snapshot
            .compute("Life", none, &CancelToken::new(), &WorkProgress::new())?
            .rows,
        []
    );
    Ok(())
}

#[test]
fn an_item_of_the_same_name_is_not_a_change() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", &items_xml(&ring("Band", 20))))?;
    state.add_compared_build(&build_xml(10, "1", &items_xml(&ring("Band", 50))), "Other")?;
    let report = state.compare_power_snapshot(0)?.compute(
        "Life",
        ALL,
        &CancelToken::new(),
        &WorkProgress::new(),
    )?;
    assert_eq!(report.rows, []);
    Ok(())
}

/// The cluster build of the passive tests with its cluster jewel, whose small passives grant
/// `grant`, and the two cluster nodes next to the socket allocated.
fn cluster_xml(name: &str, grant: &str, extra: &str, nodes: [u32; 2]) -> String {
    let [entrance, second] = nodes;
    format!(
        "<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" \
         nodes=\"1,2,2491,{entrance},{second}\">\
         <Sockets><Socket nodeId=\"2491\" itemId=\"1\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n{name}\nLarge Cluster Jewel\n\
         Implicits: 0\nAdds 8 Passive Skills\n2 Added Passive Skills are Jewel Sockets\n\
         Added Small Passive Skills grant: {grant}\n{extra}</Item><ItemSet id=\"1\"/></Items>\
         </PathOfBuilding>"
    )
}

#[test]
fn another_cluster_jewel_in_the_socket_keeps_the_subgraph_of_the_active_build() -> TestResult {
    let mut state = crate::BuildState::new();
    state.load_game_data(cluster_tests::cluster_data()?);
    state.import_build(cluster_tests::CLUSTER_XML)?;
    let (entrance, second) = cluster_tests::mounted_pair(&state)?;
    let nodes = [entrance, second];
    state.import_build(&cluster_xml("Shine", "+10 to Maximum Life", "", nodes))?;
    let other = cluster_xml("Bliss", "+10 to Strength", "+15 to maximum Life\n", nodes);
    state.add_compared_build(&other, "Other")?;
    let items = ComparePowerCategories {
        tree: false,
        skill_gems: false,
        support_gems: false,
        config: false,
        ..ALL
    };
    let report = state.compare_power_snapshot(0)?.compute(
        "Life",
        items,
        &CancelToken::new(),
        &WorkProgress::new(),
    )?;
    let rows: Vec<_> = report
        .rows
        .iter()
        .map(|row| (row.name.as_str(), row.impact))
        .collect();
    // Only the item modifier of the other jewel counts. Its small passives, which grant
    // Strength, are not in the tree of the active build.
    assert_eq!(rows, [("Bliss, Large Cluster Jewel, Socket #1", 15.0)]);
    // "Equip" shows the same change.
    let place = crate::ComparedItemPlace::Socket(2491);
    let preview = state.preview_compared_item(0, &place)?;
    let life = preview.deltas.iter().find(|delta| delta.stat == "Life");
    assert_eq!(life.map(|delta| delta.delta), Some(15.0));
    Ok(())
}
