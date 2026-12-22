//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua:1458-1660`).

use pob_core::tree_annotations::{NodeGrantedSkill, ThresholdAttribute, ThresholdSocket};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{node_granted_skills, passive_tree_annotations, unsupported_stat_lines};

use crate::{TestResult, data};

use super::radius_jewels::{Scenario, TestNode, marauder_tree};
use super::timeless_jewels::timeless_data;

/// Node id, kind, name, position, and stat lines.
type NodeDef = (
    u32,
    &'static str,
    &'static str,
    (f64, f64),
    &'static [&'static str],
);

/// Socket 10 at the origin and socket 30 far away. The medium radius is 1440. Nodes named after
/// an attribute are attribute passives that Militant Faith replaces.
fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let nodes: [NodeDef; 9] = [
        (1, "class_start", "Marauder", (-9000.0, 0.0), &[]),
        (10, "jewel_socket", "Socket", (0.0, 0.0), &[]),
        (11, "normal", "Strength", (500.0, 0.0), &["+30 to Strength"]),
        (
            12,
            "normal",
            "Strength",
            (-500.0, 0.0),
            &["+30 to Strength"],
        ),
        (13, "normal", "Node 13", (0.0, 500.0), &["+30 to Dexterity"]),
        (
            14,
            "normal",
            "Node 14",
            (0.0, -700.0),
            &["+50 to Intelligence while you have no Frenzy Charges"],
        ),
        (
            15,
            "normal",
            "Node 15",
            (1500.0, 0.0),
            &["+40 to Intelligence"],
        ),
        (30, "jewel_socket", "Socket", (9000.0, 0.0), &[]),
        (
            31,
            "notable",
            "Node 31",
            (9500.0, 0.0),
            &["+40 to Intelligence"],
        ),
    ];
    let nodes = nodes.map(|(id, kind, name, position, stats)| TestNode {
        id,
        kind,
        name: name.to_owned(),
        ascendancy: None,
        position,
        stats,
    });
    marauder_tree(&nodes)
}

/// The threshold sockets of the build with the jewel `lines` (none when empty) in socket 10.
fn threshold_sockets(
    radius: &str,
    lines: &str,
    data: &GameDataBundle,
) -> Result<Vec<ThresholdSocket>, Box<dyn std::error::Error>> {
    let doc = Scenario {
        radius,
        lines,
        nodes: &[1, 10],
        ..Scenario::default()
    }
    .doc()?;
    Ok(passive_tree_annotations(&doc, &tree()?, data, crate::parser())?.threshold_sockets)
}

fn socket(socket_id: u32, attributes: &[ThresholdAttribute]) -> ThresholdSocket {
    ThresholdSocket {
        socket_id,
        attributes: attributes.to_vec(),
    }
}

#[test]
fn a_socket_supports_the_threshold_jewels_of_40_attributes_in_its_medium_radius() -> TestResult {
    // Socket 10: Strength 30 + 30, Dexterity 30. The conditional line does not count, and node
    // 15 is outside the medium radius.
    assert_eq!(
        threshold_sockets("Large", "", &data()?)?,
        [
            socket(10, &[ThresholdAttribute::Strength]),
            socket(30, &[ThresholdAttribute::Intelligence])
        ]
    );
    Ok(())
}

#[test]
fn militant_faith_replaces_the_attributes_that_a_socket_counts() -> TestResult {
    // Militant Faith makes the unallocated Strength passives Devotion passives, so socket 10
    // supports no threshold jewel (`pobbin_2vz5a2ZMyfcl`, socket 26196).
    let line = "Carved to glorify 2000 new faithful converted by high templar Venarius";
    assert_eq!(
        threshold_sockets("Large", line, &*timeless_data("threshold-faith")?)?,
        [socket(30, &[ThresholdAttribute::Intelligence])]
    );
    Ok(())
}

#[test]
fn a_conversion_jewel_changes_the_attributes_that_a_socket_counts() -> TestResult {
    // The jewel converts the Strength of the nodes in its radius, allocated or not.
    let line = "Strength from Passives in Radius is Transformed to Dexterity";
    assert_eq!(
        threshold_sockets("Small", line, &data()?)?,
        [
            socket(10, &[ThresholdAttribute::Dexterity]),
            socket(30, &[ThresholdAttribute::Intelligence])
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
    assert_eq!(unsupported_stat_lines(&stats, crate::parser()), [1, 4]);
    assert_eq!(
        unsupported_stat_lines(&stats[..1], crate::parser()),
        Vec::<usize>::new()
    );
}

#[test]
fn a_node_that_grants_a_skill_names_the_skill_and_its_level() -> TestResult {
    let stats = ["Grants Level 20 TestStrike Skill".to_owned()];
    assert_eq!(
        node_granted_skills(&data()?, &stats, crate::parser()),
        [NodeGrantedSkill {
            skill_id: "TestStrike".to_owned(),
            level: 20
        }]
    );
    assert_eq!(
        node_granted_skills(&data()?, &["+10 to Strength".to_owned()], crate::parser()),
        []
    );
    Ok(())
}
