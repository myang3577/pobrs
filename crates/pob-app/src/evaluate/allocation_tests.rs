//! Tests for the passive point budgets of the active spec.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;

use super::{AllocationCounts, UnifiedCalcOutput, WeaponSetPointCounts};
use crate::AppState;
use crate::edit_tests::state_with;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn point_budgets_follow_upstream_build_progress() -> TestResult {
    let poe1 = state_with(
        r#"<PathOfBuilding><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2"/></Tree></PathOfBuilding>"#,
    )?;
    let mut output = UnifiedCalcOutput::poe1_stats([("ExtraPoints", 3.0)]);
    let counts = poe1.allocation_counts(Some(&output))?;
    assert_eq!((counts.max_points, counts.max_ascendancy), (125, 8));
    assert_eq!(counts.weapon_sets, None);

    let poe2 = state_with(
        r#"<PathOfBuilding2><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2,3,4,5,6"><WeaponSet1 nodes="2,3,9"/><WeaponSet2 nodes="4"/></Spec></Tree></PathOfBuilding2>"#,
    )?;
    output.game = Game::Poe2;
    output
        .stats
        .insert("PassivePointsToWeaponSetPoints".to_owned(), 2.0);
    let counts = poe2.allocation_counts(Some(&output))?;
    assert_eq!((counts.points, counts.budget_points), (6, 5));
    assert_eq!(counts.max_points, 126);
    assert_eq!(
        counts.weapon_sets,
        Some(WeaponSetPointCounts {
            set1: 2,
            set2: 1,
            max: 26,
        })
    );
    assert_eq!(poe2.allocation_counts(None)?.max_points, 123);
    assert_eq!(
        AppState::new().allocation_counts(None)?,
        AllocationCounts::default()
    );

    output
        .stats
        .insert("ExtraPoints".to_owned(), f64::from(u32::MAX));
    output.stats.insert(
        "PassivePointsToWeaponSetPoints".to_owned(),
        f64::from(u32::MAX),
    );
    let saturated = poe2.allocation_counts(Some(&output))?;
    assert_eq!(saturated.max_points, u32::MAX);
    assert_eq!(saturated.weapon_sets.map(|ws| ws.max), Some(u32::MAX));
    Ok(())
}

/// A tree node for [`counting_tree`], with the flag `flag` when it has one.
fn node(id: u32, kind: &str, ascendancy: Option<&str>, flag: Option<&str>) -> serde_json::Value {
    let mut node = serde_json::json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": format!("Node {id}"), "kind": kind,
        "ascendancy_name": ascendancy, "out_edges": [], "in_edges": [], "stats": [],
        "grant_passive_points": 0
    });
    if let Some(flag) = flag {
        node[flag] = serde_json::json!(true);
    }
    node
}

/// A tree with an ascendancy start, two ascendancy nodes, an Ascendant choice node, a node that
/// costs no point, and a bloodline node.
fn counting_tree() -> Result<PassiveTreeData, serde_json::Error> {
    let ascendant = Some("Ascendant");
    serde_json::from_value(serde_json::json!({
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "t", "groups": [],
        "classes": [], "mastery_effects": {},
        "alternate_ascendancies": [{"id": 1, "upstream_id": "Aul", "name": "Aul", "start_node": null}],
        "nodes": [
            node(1, "ascendancy_start", ascendant, None),
            node(2, "notable", ascendant, None),
            node(3, "notable", ascendant, None),
            node(4, "notable", ascendant, Some("multiple_choice_option")),
            node(5, "notable", ascendant, Some("free_allocate")),
            node(6, "notable", Some("Aul"), None),
            node(7, "normal", None, None)
        ]
    }))
}

#[test]
fn ascendancy_points_leave_out_the_nodes_that_cost_none() -> TestResult {
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2,3,4,5,6,7"/></Tree></PathOfBuilding>"#,
    )?;
    let counts = super::allocation_counts(&doc, Some(&counting_tree()?), None);
    // `PassiveSpec:CountAllocNodes`: the start, the choice node, and the free node cost no point,
    // and `PoE` 1 counts the bloodline node as an ascendancy point too.
    assert_eq!(
        (
            counts.points,
            counts.ascendancy,
            counts.secondary_ascendancy
        ),
        (1, 3, 1)
    );
    Ok(())
}
