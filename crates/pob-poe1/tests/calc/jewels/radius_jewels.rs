//! Radius jewel effects on passive nodes (`CalcSetup.lua` `buildModListForNode`).

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build};
use serde_json::{Value, json};
use std::fmt::Write;

use crate::{Gear, Spec, TestResult, build_xml, data};

/// Node id, kind, position (each node has its own group), and stat lines.
type NodeDef = (u32, &'static str, (f64, f64), &'static [&'static str]);

/// Socket 10 sits at the origin of the radius. 960 is the small and 1800 the large radius.
/// Sockets 19 and 20 are extra sockets. Nodes 15 to 18 are not allocated unless a test asks.
const NODES: [NodeDef; 18] = [
    (1, "class_start", (-9000.0, 0.0), &[]),
    (10, "jewel_socket", (0.0, 0.0), &[]),
    (11, "normal", (500.0, 0.0), &["+10 to Strength"]),
    (12, "normal", (1500.0, 0.0), &["+20 to Strength"]),
    (13, "normal", (0.0, 800.0), &["+10 to Dexterity"]),
    (14, "normal", (0.0, 3000.0), &["+40 to Strength"]),
    (15, "notable", (0.0, -500.0), &["+7 to Strength"]),
    (16, "normal", (-500.0, 0.0), &["+4 to Dexterity"]),
    (
        17,
        "normal",
        (500.0, 500.0),
        &["15% increased maximum Life"],
    ),
    (18, "normal", (500.0, -500.0), &["+20% to Fire Resistance"]),
    (19, "jewel_socket", (300.0, 0.0), &[]),
    (20, "jewel_socket", (0.0, 0.0), &[]),
    // A medium expansion socket of a large cluster jewel socket (upstream builds no radius).
    (6910, "jewel_socket", (0.0, 0.0), &[]),
    (21, "keystone", (0.0, 600.0), &["+1 to Strength"]),
    (22, "normal", (0.0, -1400.0), &["+10 to Strength"]),
    (23, "normal", (-1400.0, 0.0), &["+100 to Ward"]),
    (24, "normal", (300.0, 300.0), &["+1% to Cold Resistance"]),
    (
        25,
        "notable",
        (-9000.0, 500.0),
        &[
            "Non-Unique Jewels cause Small and Notable Passive Skills in a Large Radius to\nalso grant +4 to Strength",
        ],
    ),
];

/// Ascendancy notable that Forbidden Flesh and Forbidden Flame allocate together.
const NGAMAHU: u32 = 25;

/// Node 22 belongs to an ascendancy.
pub(super) const ASCENDANCY_NODE: u32 = 22;

pub(super) fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let node = |&(id, kind, (x, y), stats): &NodeDef| -> TestNode<'_> {
        TestNode {
            id,
            kind,
            name: if id == NGAMAHU {
                "Ngamahu, Flame's Advance".to_owned()
            } else {
                format!("Node {id}")
            },
            ascendancy: (id == ASCENDANCY_NODE || id == NGAMAHU).then_some("Chieftain"),
            position: (x, y),
            stats,
        }
    };
    marauder_tree(&NODES.iter().map(node).collect::<Vec<_>>())
}

/// A node of a test tree. Each node has its own group.
pub(super) struct TestNode<'a> {
    pub(super) id: u32,
    pub(super) kind: &'a str,
    pub(super) name: String,
    pub(super) ascendancy: Option<&'a str>,
    pub(super) position: (f64, f64),
    pub(super) stats: &'a [&'a str],
}

/// A `PoE` 1 tree of the Marauder class, whose start is node 1, with `nodes`.
pub(super) fn marauder_tree(nodes: &[TestNode<'_>]) -> Result<PassiveTreeData, serde_json::Error> {
    let node = |node: &TestNode<'_>| -> Value {
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": node.id, "name": node.name, "kind": node.kind,
            "ascendancy_name": node.ascendancy, "class_start_index": null, "group_id": node.id,
            "orbit": 0, "orbit_index": 0, "out_edges": [], "in_edges": [], "stats": node.stats,
            "grant_passive_points": 0
        })
    };
    let group = |node: &TestNode<'_>| {
        let (x, y) = node.position;
        json!({"id": node.id, "x": x, "y": y, "orbits": [0], "nodes": [node.id]})
    };
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [{"id": 1, "name": "Marauder", "base_str": 32, "base_dex": 14, "base_int": 14,
                     "start_node": 1, "ascendancies": []}],
        "groups": nodes.iter().map(group).collect::<Vec<_>>(),
        "nodes": nodes.iter().map(node).collect::<Vec<_>>(),
    }))
}

/// One test scenario: jewel lines in socket 10, plus extra sockets, nodes, and XML.
pub(super) struct Scenario<'a> {
    pub(super) radius: &'a str,
    pub(super) lines: &'a str,
    /// Extra jewel header line, for example `Limited to: 1`.
    pub(super) header: &'a str,
    /// Sockets that hold a copy of the jewel, in addition to socket 10.
    pub(super) copies: &'a [u32],
    pub(super) nodes: &'a [u32],
    /// Extra elements inside `<Spec>`.
    pub(super) spec_xml: &'a str,
    pub(super) config: &'a [&'a str],
    /// Adds the attack skill group.
    pub(super) skill: bool,
    /// Extra socket groups.
    pub(super) groups: &'a str,
}

fn slot_name(socket: u32) -> &'static str {
    match socket {
        19 => "Jewel 19",
        20 => "Jewel 20",
        6910 => "Jewel 6910",
        _ => "Jewel 10",
    }
}

impl Default for Scenario<'_> {
    fn default() -> Self {
        Self {
            radius: "Large",
            lines: "",
            header: "",
            copies: &[],
            nodes: &[1, 10, 11, 12, 13, 14],
            spec_xml: "",
            config: &[],
            skill: false,
            groups: "",
        }
    }
}

impl Scenario<'_> {
    /// Calculates the build and returns it.
    pub(super) fn run(&self) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
        self.run_with(&data()?)
    }

    /// Calculates the build with the given game data.
    pub(super) fn run_with(
        &self,
        data: &GameDataBundle,
    ) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
        Ok(calculate_build(
            &self.doc()?,
            &tree()?,
            data,
            &crate::constants()?,
            crate::parser(),
        )?)
    }

    /// Returns the build document of the scenario.
    pub(super) fn doc(&self) -> Result<BuildDocument, Box<dyn std::error::Error>> {
        let text = format!(
            "Rarity: RARE\nTest Jewel\nCobalt Jewel\nRadius: {}\n{}\nImplicits: 0\n{}",
            self.radius, self.header, self.lines
        );
        let sockets: Vec<u32> = std::iter::once(10)
            .chain(self.copies.iter().copied())
            .collect();
        let gear: Vec<Gear> = if self.lines.is_empty() {
            Vec::new()
        } else {
            sockets
                .iter()
                .map(|socket| Gear {
                    slot: slot_name(*socket),
                    text: text.clone(),
                })
                .collect()
        };
        let mut socket_xml = String::new();
        for (i, node) in sockets.iter().enumerate() {
            write!(
                socket_xml,
                "<Socket nodeId=\"{node}\" itemId=\"{}\"/>",
                i + 1
            )?;
        }
        let tree_xml = format!("<Sockets>{socket_xml}</Sockets>{}", self.spec_xml);
        let spec = Spec {
            nodes: self.nodes,
            gear: gear.as_slice(),
            tree_xml: &tree_xml,
            config: self.config,
            skill: self.skill,
            groups: self.groups,
            ..Spec::default()
        };
        build_xml(&spec)
    }

    /// Returns `(Str, Dex)`.
    fn attributes(&self) -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let out = self.run()?;
        Ok((out.stat("Str"), out.stat("Dex")))
    }
}

/// Returns `(Str, Dex)` with an optional jewel line and radius in the socket.
fn attributes(radius: &str, line: Option<&str>) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    Scenario {
        radius,
        lines: line.unwrap_or_default(),
        ..Scenario::default()
    }
    .attributes()
}

#[test]
fn also_grant_applies_to_allocated_nodes_in_the_radius_only() -> TestResult {
    let (str_base, dex_base) = attributes("Large", None)?;
    let line = "Passive Skills in Radius also grant +2 to all Attributes";
    // Nodes 11, 12, and 13 are inside 1800. Node 14 is outside.
    let (strength, dexterity) = attributes("Large", Some(line))?;
    assert_eq!((strength - str_base, dexterity - dex_base), (6.0, 6.0));
    // Only nodes 11 and 13 are inside 960.
    let (strength, dexterity) = attributes("Small", Some(line))?;
    assert_eq!((strength - str_base, dexterity - dex_base), (4.0, 4.0));
    Ok(())
}

#[test]
fn attribute_transform_moves_node_attributes() -> TestResult {
    let (str_base, dex_base) = attributes("Small", None)?;
    let line = "Dexterity from Passives in Radius is Transformed to Strength";
    let (strength, dexterity) = attributes("Small", Some(line))?;
    assert_eq!(strength - str_base, 10.0);
    assert_eq!(dexterity - dex_base, -10.0);
    Ok(())
}

#[test]
fn per_stat_jewel_counts_allocated_nodes_in_the_radius() -> TestResult {
    let (str_base, _) = attributes("Large", None)?;
    let line = "-1 Strength per 1 Strength on Allocated Passives in Radius";
    let (strength, _) = attributes("Large", Some(line))?;
    // Nodes 11 and 12 add 30 Strength. Node 14 is outside.
    assert_eq!(strength - str_base, -30.0);
    Ok(())
}

#[test]
fn threshold_jewel_needs_the_attribute_in_the_radius() -> TestResult {
    let mut bundle = data()?;
    for skill in &mut bundle.skills {
        if skill.id == "TestStrike" {
            "Heavy Strike".clone_into(&mut skill.name);
        }
    }
    let chance = |radius| -> Result<f64, Box<dyn std::error::Error>> {
        let scenario = Scenario {
            radius,
            lines: "With at least 40 Strength in Radius, Heavy Strike has a\n\
                    20% chance to deal Double Damage",
            skill: true,
            ..Scenario::default()
        };
        Ok(scenario
            .run_with(&bundle)?
            .stat("MainHand.DoubleDamageChance"))
    };
    // The allocated and the other nodes in the large radius have 48 Strength.
    assert_eq!(chance("Large")?, 20.0);
    assert_eq!(chance("Small")?, 0.0);
    Ok(())
}

#[test]
fn dexterity_of_passives_in_the_radius_can_add_melee_damage() -> TestResult {
    let damage = |lines| -> Result<f64, Box<dyn std::error::Error>> {
        let scenario = Scenario {
            lines,
            skill: true,
            config: &[
                r#"<Input name="customMods" string="Adds 1000 to 1000 Physical Damage to Attacks"/>"#,
            ],
            ..Scenario::default()
        };
        Ok(scenario.run()?.stat("AverageHit"))
    };
    let line = "Dexterity and Intelligence from passives in Radius count towards Strength Melee \
                Damage bonus";
    assert!(damage(line)? > damage("+1% to Fire Resistance")?);
    Ok(())
}
