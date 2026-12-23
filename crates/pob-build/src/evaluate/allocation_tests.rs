//! Tests for the passive point budgets of the active spec.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;

use super::{UnifiedCalcOutput, WeaponSetPointCounts, allocation_counts};
use crate::BuildState;
use crate::tests::edit::state_with;
use crate::tests::game_data;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn point_budgets_follow_upstream_build_progress() -> TestResult {
    let poe1 = BuildDocument::parse(
        r#"<PathOfBuilding><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2"/></Tree></PathOfBuilding>"#,
    )?;
    let mut output = UnifiedCalcOutput::poe1_stats([("ExtraPoints", 3.0)]);
    let counts = allocation_counts(
        &poe1,
        &counting_tree()?,
        &pob_fixtures::constants(Game::Poe1)?,
        Some(&output),
    );
    assert_eq!((counts.max_points, counts.max_ascendancy), (125, 8));
    assert_eq!(counts.weapon_sets, None);

    let poe2 = BuildDocument::parse(
        r#"<PathOfBuilding2><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2,3,4,5,6"><WeaponSet1 nodes="2,3,9"/><WeaponSet2 nodes="4"/></Spec></Tree></PathOfBuilding2>"#,
    )?;
    let constants = pob_fixtures::constants(Game::Poe2)?;
    output.game = Game::Poe2;
    output
        .stats
        .insert("PassivePointsToWeaponSetPoints".to_owned(), 2.0);
    let tree = normal_nodes(6)?;
    let counts = allocation_counts(&poe2, &tree, &constants, Some(&output));
    assert_eq!((counts.points, counts.budget_points), (6, 5));
    assert_eq!(counts.max_points, 126);
    assert_eq!(
        counts.weapon_sets,
        Some(WeaponSetPointCounts {
            used: [2, 1, 0],
            count: 2,
            max: 26,
        })
    );
    let uncalculated = allocation_counts(&poe2, &tree, &constants, None);
    assert_eq!(uncalculated.max_points, 123);

    output
        .stats
        .insert("ExtraPoints".to_owned(), f64::from(u32::MAX));
    output.stats.insert(
        "PassivePointsToWeaponSetPoints".to_owned(),
        f64::from(u32::MAX),
    );
    let saturated = allocation_counts(&poe2, &tree, &constants, Some(&output));
    assert_eq!(saturated.max_points, u32::MAX);
    assert_eq!(saturated.weapon_sets.map(|ws| ws.max), Some(u32::MAX));
    Ok(())
}

/// The client `base_number_of_weapon_sets` gives the weapon sets that the point counts show.
#[test]
fn weapon_set_counts_follow_the_client_base_sets() -> TestResult {
    let poe2 = BuildDocument::parse(
        r#"<PathOfBuilding2><Build level="80"/><Tree activeSpec="1"><Spec nodes="1"/></Tree></PathOfBuilding2>"#,
    )?;
    let tree = normal_nodes(1)?;
    let count = |base: u32| -> Result<Option<usize>, serde_json::Error> {
        let constants = pob_fixtures::constants_with(
            Game::Poe2,
            serde_json::json!({"character_constants": {"base_number_of_weapon_sets": base}}),
        )?;
        let counts = allocation_counts(&poe2, &tree, &constants, None);
        Ok(counts.weapon_sets.map(|sets| sets.count))
    };
    assert_eq!(count(2)?, Some(2));
    assert_eq!(count(1)?, Some(1));
    assert_eq!(count(3)?, Some(3));
    Ok(())
}

/// The tree and the constants tell which nodes cost a point, so there are no counts before the
/// game data loads.
#[test]
fn allocation_counts_need_an_open_build_and_its_game_data() -> TestResult {
    assert_eq!(BuildState::new().allocation_counts(None)?, None);
    let mut state = state_with(
        r#"<PathOfBuilding2><Build level="80"/><Tree activeSpec="1"><Spec nodes="1"/></Tree></PathOfBuilding2>"#,
    )?;
    assert_eq!(state.allocation_counts(None)?, None);
    state.load_game_data(game_data(Game::Poe2)?);
    let counts = state.allocation_counts(None)?.ok_or("no counts")?;
    assert_eq!(counts.max_points, 123);
    assert!(counts.weapon_sets.is_some());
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

/// A tree with the normal nodes 1 to `last`.
fn normal_nodes(last: u32) -> Result<PassiveTreeData, serde_json::Error> {
    let nodes: Vec<_> = (1..=last)
        .map(|id| node(id, "normal", None, None))
        .collect();
    serde_json::from_value(serde_json::json!({
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
        "classes": [], "mastery_effects": {}, "nodes": nodes
    }))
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
    let counts = allocation_counts(
        &doc,
        &counting_tree()?,
        &pob_fixtures::constants(Game::Poe1)?,
        None,
    );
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
