//! Tests for the passive point budgets of the active spec.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;

use super::{AllocationCounts, PlayerProgress, UnifiedCalcOutput, WeaponSetPointCounts};
use crate::BuildState;
use crate::tests::edit::{doc, state_with};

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
    let poe2_doc = doc(&poe2)?;
    let constants = pob_fixtures::constants(Game::Poe2)?;
    output.game = Game::Poe2;
    output
        .stats
        .insert("PassivePointsToWeaponSetPoints".to_owned(), 2.0);
    let counts = super::allocation_counts(poe2_doc, None, Some(&constants), Some(&output));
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
    assert_eq!(poe2.allocation_counts(None)?.max_points, 123);
    // Without game data there are no weapon set counts.
    assert_eq!(poe2.allocation_counts(Some(&output))?.weapon_sets, None);
    assert_eq!(
        BuildState::new().allocation_counts(None)?,
        AllocationCounts::default()
    );

    output
        .stats
        .insert("ExtraPoints".to_owned(), f64::from(u32::MAX));
    output.stats.insert(
        "PassivePointsToWeaponSetPoints".to_owned(),
        f64::from(u32::MAX),
    );
    let saturated = super::allocation_counts(poe2_doc, None, Some(&constants), Some(&output));
    assert_eq!(saturated.max_points, u32::MAX);
    assert_eq!(saturated.weapon_sets.map(|ws| ws.max), Some(u32::MAX));
    Ok(())
}

/// The client `base_number_of_weapon_sets` gives the weapon sets that the point counts show.
#[test]
fn weapon_set_counts_follow_the_client_base_sets() -> TestResult {
    let state = state_with(
        r#"<PathOfBuilding2><Build level="80"/><Tree activeSpec="1"><Spec nodes="1"/></Tree></PathOfBuilding2>"#,
    )?;
    let poe2_doc = doc(&state)?;
    let count = |base: u32| -> Result<Option<usize>, serde_json::Error> {
        let constants = pob_fixtures::constants_with(
            Game::Poe2,
            serde_json::json!({"character_constants": {"base_number_of_weapon_sets": base}}),
        )?;
        let counts = super::allocation_counts(poe2_doc, None, Some(&constants), None);
        Ok(counts.weapon_sets.map(|sets| sets.count))
    };
    assert_eq!(count(2)?, Some(2));
    assert_eq!(count(1)?, Some(1));
    assert_eq!(count(3)?, Some(3));
    Ok(())
}

#[test]
fn allocation_counts_uses_total_as_points_when_tree_is_not_loaded() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="80" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,3,4,65536"/></Tree>
</PathOfBuilding>"#;
    let state = state_with(xml)?;
    assert_eq!(
        state.allocation_counts(None)?,
        AllocationCounts {
            points: 5,
            ascendancy: 0,
            secondary_ascendancy: 0,
            total: 5,
            budget_points: 5,
            max_points: 122,
            max_ascendancy: 8,
            weapon_sets: None,
            progress: PlayerProgress {
                required_level: 6,
                act: Some(1),
                quest_points: Some(0),
                extra_points: 0,
                labyrinth: None,
            },
            // Without game data there is no price.
            gold_per_point: 0,
        }
    );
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
    let counts = super::allocation_counts(&doc, Some(&counting_tree()?), None, None);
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
