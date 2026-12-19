use pob_core::Game;
use pob_data_gen::tree::NodeKind;
use serde_json::{Value, json};

use super::super::tests::{TestResult, test_class, test_data, test_node};
use super::tests::{entry_ids, life, poe1_xml};
use crate::{BuildState, CancelToken, PowerMetric};

/// A node without a group: the template of a cluster jewel node.
fn template(id: u32, name: &str, kind: &str, stats: &[&str]) -> Value {
    let mut node = test_node(id, name, kind, &[], stats);
    node["group_id"] = Value::Null;
    node
}

/// `PoE` 1 tree: 1 (start) - 2 (+10 life), and the cluster templates 20 and 21 (the same
/// notable), 22 (a keystone), and 23 (a small passive).
fn cluster_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let game_data = test_data(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2], &[]),
            test_node(2, "Path", "normal", &[], &["+10 to maximum Life"]),
            template(20, "Fettle", "notable", &["+40 to maximum Life"]),
            template(21, "Fettle", "notable", &["+40 to maximum Life"]),
            template(22, "Cluster Keystone", "keystone", &["+50 to maximum Life"]),
            template(23, "Life", "normal", &["+5 to maximum Life"]),
        ],
    )?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(&poe1_xml("1"))?;
    Ok(state)
}

#[test]
fn cluster_notables_are_cluster_rows_at_every_depth() -> TestResult {
    let snapshot = cluster_state()?.node_power_snapshot()?;
    for max_depth in [None, Some(1)] {
        let result = snapshot.compute(&life(max_depth), &CancelToken::new())?;
        // The templates are not tree nodes of the report.
        assert_eq!(entry_ids(&result), vec![2]);
        let rows: Vec<(u32, &str, NodeKind, &str)> = result
            .clusters
            .iter()
            .map(|row| {
                (
                    row.node_id,
                    row.name.as_str(),
                    row.kind,
                    row.power_text.as_str(),
                )
            })
            .collect();
        // One row for each name.
        assert_eq!(
            rows,
            vec![
                (20, "Fettle", NodeKind::Notable, "40"),
                (22, "Cluster Keystone", NodeKind::Keystone, "50"),
            ]
        );
    }
    Ok(())
}

#[test]
fn offense_defense_has_no_cluster_rows() -> TestResult {
    let snapshot = cluster_state()?.node_power_snapshot()?;
    let request = crate::NodePowerRequest {
        metric: PowerMetric::OffenseDefense,
        ..life(None)
    };
    assert_eq!(
        snapshot.compute(&request, &CancelToken::new())?.clusters,
        []
    );
    Ok(())
}
