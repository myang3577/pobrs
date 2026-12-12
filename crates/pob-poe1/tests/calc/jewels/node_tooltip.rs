//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua:1458-1660`).

use pob_core::tree_annotations::{NodeGrantedSkill, ThresholdAttribute};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{node_granted_skills, threshold_attributes, unsupported_stat_lines};
use serde_json::json;

use crate::{TestResult, data};

/// Socket 10 at the origin and socket 30 far away. 1440 is the medium radius.
fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let nodes = [
        (10, "jewel_socket", (0.0, 0.0), vec![]),
        (11, "normal", (500.0, 0.0), vec!["+30 to Strength"]),
        (
            12,
            "normal",
            (0.0, 1000.0),
            vec!["+10 to Strength and Dexterity"],
        ),
        (13, "normal", (-1000.0, 0.0), vec!["+5 to all Attributes"]),
        (14, "normal", (1500.0, 0.0), vec!["+40 to Intelligence"]),
        (
            15,
            "normal",
            (0.0, -700.0),
            vec!["+50 to Dexterity while you have no Frenzy Charges"],
        ),
        (30, "jewel_socket", (9000.0, 0.0), vec![]),
        (31, "notable", (9500.0, 0.0), vec!["+40 to Intelligence"]),
    ];
    let node = |(id, kind, _, stats): &(u32, &str, (f64, f64), Vec<&str>)| {
        json!({
            "mastery_effect_ids": [], "id": id, "name": format!("Node {id}"), "kind": kind,
            "ascendancy_name": null, "class_start_index": null, "group_id": id, "orbit": 0,
            "orbit_index": 0, "out_edges": [], "in_edges": [], "stats": stats,
            "grant_passive_points": 0
        })
    };
    let group = |(id, _, (x, y), _): &(u32, &str, (f64, f64), Vec<&str>)| json!({"id": id, "x": x, "y": y, "orbits": [0], "nodes": [id]});
    serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [], "groups": nodes.iter().map(group).collect::<Vec<_>>(),
        "nodes": nodes.iter().map(node).collect::<Vec<_>>(),
    }))
}

#[test]
fn a_socket_supports_the_threshold_jewels_of_40_attributes_in_its_medium_radius() -> TestResult {
    // Socket 10: Strength 30 + 10 + 5. Dexterity 10 + 5, and the conditional line does not
    // count. Node 14 is outside the medium radius.
    let supported = threshold_attributes(&tree()?);
    assert_eq!(
        supported.into_iter().collect::<Vec<_>>(),
        [
            (10, vec![ThresholdAttribute::Strength]),
            (30, vec![ThresholdAttribute::Intelligence])
        ]
    );
    Ok(())
}

#[test]
fn lines_that_do_not_parse_are_unsupported_unless_a_joined_line_parses() {
    let stats = [
        "+10 to Strength",
        "Gibberish that no modifier reads",
        "15% increased",
        "maximum Life",
        "+5 to Dexterity\nMore gibberish that no modifier reads",
    ]
    .map(str::to_owned);
    assert_eq!(unsupported_stat_lines(&stats), [1, 4]);
    assert_eq!(unsupported_stat_lines(&stats[..1]), Vec::<usize>::new());
}

#[test]
fn a_node_that_grants_a_skill_names_the_skill_and_its_level() -> TestResult {
    let stats = ["Grants Level 20 TestStrike Skill".to_owned()];
    assert_eq!(
        node_granted_skills(&data()?, &stats),
        [NodeGrantedSkill {
            skill_id: "TestStrike".to_owned(),
            level: 20
        }]
    );
    assert_eq!(
        node_granted_skills(&data()?, &["+10 to Strength".to_owned()]),
        []
    );
    Ok(())
}
