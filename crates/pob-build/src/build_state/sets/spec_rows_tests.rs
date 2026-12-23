//! Tests for the rows of the tree spec list and the spec tooltip.

use serde_json::{Value, json};

use pob_core::build_xml::TreeSpec;
use pob_data_gen::constants::GameConstants;

use super::{SpecRefund, TreeSpecRow, older_tree_version};
use crate::tests::edit::{state_with, tree_data};
use crate::{BuildError, BuildState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn node(id: u32, kind: &str, ascendancy: Option<&str>, edges: &[u32], stats: &[&str]) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": format!("Node {id}"), "kind": kind,
        "ascendancy_name": ascendancy, "out_edges": edges, "in_edges": [], "stats": stats,
        "grant_passive_points": 0
    })
}

fn tree(version: &str) -> Value {
    json!({
        "game": "poe1", "tree_version": version, "upstream_commit": "t", "groups": [],
        "mastery_effects": {},
        "classes": [
            {"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10, "base_int": 10,
             "start_node": 1, "ascendancies": [{"id": "Juggernaut", "name": "Juggernaut"}]},
            {"id": 3, "name": "Witch", "base_str": 14, "base_dex": 14, "base_int": 32,
             "start_node": 1, "ascendancies": []}
        ],
        "nodes": [
            node(1, "class_start", None, &[2, 4], &[]),
            node(2, "notable", None, &[3, 6], &["+10 to Strength"]),
            node(3, "jewel_socket", None, &[], &[]),
            node(4, "ascendancy_start", Some("Juggernaut"), &[5], &[]),
            node(5, "notable", Some("Juggernaut"), &[], &[]),
            node(6, "normal", None, &[], &["+10 to Strength"]),
        ]
    })
}

/// Level 10: upstream `data.goldRespecPrices[10]` is 8.
const SPECS_XML: &str = r#"<PathOfBuilding><Build level="10" className="Marauder" ascendClassName="Juggernaut"/>
<Tree activeSpec="1">
  <Spec title="Main" classId="1" ascendClassId="1" treeVersion="3_30" nodes="1,2,3,4,5,6"/>
  <Spec classId="1" ascendClassId="1" treeVersion="3_30" nodes="1,2"/>
  <Spec title="Witch" classId="3" ascendClassId="0" treeVersion="3_30" nodes="1"/>
  <Spec title="Old" classId="1" ascendClassId="1" treeVersion="3_29" nodes="1,2"/>
</Tree></PathOfBuilding>"#;

fn state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut game_data = tree_data(tree("3_30"))?;
    game_data
        .trees
        .insert("3_29".to_owned(), serde_json::from_value(tree("3_29"))?);
    let mut state = state_with(SPECS_XML)?;
    state.load_game_data(game_data);
    Ok(state)
}

fn row(id: u32, title: &str, class: (&str, Option<&str>), points: usize) -> TreeSpecRow {
    TreeSpecRow {
        id,
        title: title.to_owned(),
        class_name: class.0.to_owned(),
        ascendancy_name: class.1.map(str::to_owned),
        points_used: points,
        version: "3.30".to_owned(),
        version_is_latest: true,
    }
}

#[test]
fn rows_have_the_class_points_and_version_of_each_spec() -> TestResult {
    let rows = state()?.list_tree_spec_rows()?;
    let juggernaut = ("Marauder", Some("Juggernaut"));
    assert_eq!(
        rows,
        [
            // Start nodes and ascendancy nodes use no passive point.
            row(1, "Main", juggernaut, 3),
            // A spec without a title is "Default".
            row(2, "Default", juggernaut, 1),
            row(3, "Witch", ("Witch", None), 0),
            TreeSpecRow {
                version: "3.29".to_owned(),
                version_is_latest: false,
                ..row(4, "Old", juggernaut, 1)
            },
        ]
    );
    Ok(())
}

#[test]
fn only_a_spec_of_another_tree_has_an_older_version() -> TestResult {
    let game_data = tree_data(tree("3_30"))?;
    let spec = |version: Option<&str>| TreeSpec {
        tree_version: version.map(str::to_owned),
        ..TreeSpec::default()
    };
    assert_eq!(
        older_tree_version(&spec(Some("3_29")), &game_data),
        Some("3.29".to_owned())
    );
    assert_eq!(older_tree_version(&spec(Some("3_30")), &game_data), None);
    // A spec without a version uses the target tree.
    assert_eq!(older_tree_version(&spec(None), &game_data), None);
    Ok(())
}

#[test]
fn tooltip_of_the_active_spec_has_no_switch() -> TestResult {
    let tooltip = state()?.tree_spec_tooltip(1)?;
    assert_eq!(tooltip.row.points_used, 3);
    assert_eq!(tooltip.jewel_sockets, 1);
    assert_eq!(tooltip.switch, None);
    Ok(())
}

#[test]
fn switch_to_a_spec_of_the_same_class_refunds_gold() -> TestResult {
    let tooltip = state()?.tree_spec_tooltip(2)?;
    assert_eq!(tooltip.jewel_sockets, 0);
    let switch = tooltip.switch.ok_or("missing switch")?;
    // Nodes 3 and 6 and the ascendancy node 5 refund: 2 * 8 + 1 * 8 * 5 gold.
    assert_eq!(
        switch.refund,
        Some(SpecRefund {
            gold: 56,
            passive_nodes: 2,
            ascendancy_nodes: 1,
        })
    );
    // Node 6 gives Strength that the other spec does not have.
    let strength = switch.deltas.iter().find(|delta| delta.stat == "Str");
    assert!(
        strength.is_some_and(|delta| delta.after < delta.before),
        "{switch:?}"
    );
    Ok(())
}

#[test]
fn an_ascendancy_refund_costs_the_client_ascendancy_respec_cost() -> TestResult {
    let mut game_data = tree_data(tree("3_30"))?;
    let GameConstants::Poe1(constants) = &mut game_data.constants else {
        return Err("the test data is not PoE 1 data".into());
    };
    constants.game_constants.ascendancy_respec_cost = 3;
    let mut state = state_with(SPECS_XML)?;
    state.load_game_data(game_data);
    let switch = state.tree_spec_tooltip(2)?.switch.ok_or("missing switch")?;
    // 2 * 8 + 1 * 8 * 3 gold.
    assert_eq!(switch.refund.map(|refund| refund.gold), Some(40));
    let counts = state.allocation_counts(None)?.ok_or("no counts")?;
    assert_eq!(
        (counts.gold_per_node(false), counts.gold_per_node(true)),
        (8, 24)
    );
    Ok(())
}

#[test]
fn switch_to_another_class_refunds_nothing() -> TestResult {
    let switch = state()?
        .tree_spec_tooltip(3)?
        .switch
        .ok_or("missing switch")?;
    assert_eq!(switch.refund, None);
    Ok(())
}

#[test]
fn tooltip_rejects_an_unknown_spec_and_missing_data() -> TestResult {
    assert!(matches!(
        state()?.tree_spec_tooltip(5),
        Err(BuildError::NotFound(_))
    ));
    let without_data = state_with(SPECS_XML)?;
    assert!(matches!(
        without_data.list_tree_spec_rows(),
        Err(BuildError::GameDataNotLoaded(_))
    ));
    Ok(())
}
