//! Passive tree annotations: anointed nodes, jewel radii, and timeless jewel changes.

use pob_core::tree_annotations::{
    AnointedNode, ClassStartPath, JewelRadiusHighlight, PassiveTreeAnnotations, RadiusAttributes,
    TimelessNodeAnnotation,
};
use pob_poe1::calc::passive_tree_annotations;

use crate::{Gear, Spec, TestResult, build_xml, data};

use super::radius_jewels::{Scenario, tree};
use super::timeless_jewels::{LETHAL_PRIDE, timeless_data};

#[test]
fn anointed_amulet_names_the_node_and_the_item() -> TestResult {
    let gear = [Gear {
        slot: "Amulet",
        text: "Rarity: RARE\nTest Choker\nGold Amulet\nAllocates Node 15".to_owned(),
    }];
    let spec = Spec {
        nodes: &[1],
        gear: &gear,
        ..Spec::default()
    };
    let annotations =
        passive_tree_annotations(&build_xml(&spec)?, &tree()?, &data()?, crate::parser())?;
    let expected = AnointedNode {
        node_id: 15,
        name: "Node 15".to_owned(),
        source: "Test Choker".to_owned(),
    };
    assert_eq!(annotations.anointed_nodes, [expected]);
    assert_eq!(annotations.jewel_radii, []);
    Ok(())
}

/// The attributes that the jewel in socket 10 with `lines` counts, with nodes 11, 13, and 16 in
/// its small radius allocated.
fn radius_attributes(lines: &str) -> Result<Vec<RadiusAttributes>, Box<dyn std::error::Error>> {
    let doc = Scenario {
        radius: "Small",
        lines,
        nodes: &[1, 10, 11, 13, 16],
        ..Scenario::default()
    }
    .doc()?;
    Ok(passive_tree_annotations(&doc, &tree()?, &data()?, crate::parser())?.radius_attributes)
}

#[test]
fn a_radius_jewel_counts_the_attributes_in_its_radius() -> TestResult {
    let tally = RadiusAttributes {
        socket_id: 10,
        values: [Some(10.0), Some(14.0), Some(0.0)],
    };
    // A jewel without a radius function counts all attributes of the allocated nodes.
    assert_eq!(radius_attributes("+5 to maximum Life")?, [tally]);
    let per_stat = RadiusAttributes {
        socket_id: 10,
        values: [None, Some(14.0), None],
    };
    assert_eq!(
        radius_attributes("1% increased Evasion Rating per 3 Dexterity Allocated in Radius")?,
        [per_stat]
    );
    // A conversion jewel counts no attribute.
    assert_eq!(
        radius_attributes("Strength from Passives in Radius is Transformed to Dexterity")?,
        []
    );
    Ok(())
}

/// Radius highlight of the jewel in socket 10.
fn highlight(
    radius: &str,
    lines: &str,
) -> Result<JewelRadiusHighlight, Box<dyn std::error::Error>> {
    let doc = Scenario {
        radius,
        lines,
        ..Scenario::default()
    }
    .doc()?;
    let annotations = passive_tree_annotations(&doc, &tree()?, &data()?, crate::parser())?;
    match annotations.jewel_radii.as_slice() {
        [one] => Ok(one.clone()),
        other => Err(format!("expected one jewel radius, got {other:?}").into()),
    }
}

#[test]
fn small_radius_jewel_lists_the_nodes_in_range() -> TestResult {
    // Like Intuitive Leap: the jewel has no radius modifiers but still shows its radius.
    let jewel = highlight(
        "Small",
        "Passives in Radius can be Allocated without being connected to your tree",
    )?;
    assert_eq!(jewel.socket_id, 10);
    assert_eq!(jewel.item_name, "Test Jewel");
    assert_eq!((jewel.inner_radius, jewel.outer_radius), (0.0, 960.0));
    // Masteries and the socket itself are left out. Sockets 20 and 6910 share its position.
    assert_eq!(
        jewel.affected_nodes,
        [11, 13, 15, 16, 17, 18, 19, 20, 21, 24, 6910]
    );
    Ok(())
}

#[test]
fn variable_ring_jewel_uses_the_ring_of_its_line() -> TestResult {
    // Like Thread of Hope: only the nodes between 1320 and 1680 are in range.
    let jewel = highlight("Variable", "Only affects Passives in Medium Ring")?;
    assert_eq!((jewel.inner_radius, jewel.outer_radius), (1320.0, 1680.0));
    assert_eq!(jewel.affected_nodes, [12, 22, 23]);
    Ok(())
}

#[test]
fn timeless_jewel_lists_replaced_and_added_stats() -> TestResult {
    let doc = Scenario {
        lines: LETHAL_PRIDE,
        nodes: &[1, 10, 11, 21],
        ..Scenario::default()
    }
    .doc()?;
    let annotations = passive_tree_annotations(
        &doc,
        &tree()?,
        &*timeless_data("annotations")?,
        crate::parser(),
    )?;
    let by_id = |id: u32| {
        annotations
            .timeless_nodes
            .iter()
            .find(|node| node.node_id == id)
            .cloned()
    };
    assert_eq!(
        by_id(21),
        Some(TimelessNodeAnnotation {
            node_id: 21,
            original_name: "Node 21".to_owned(),
            display_name: "Conquered karui_keystone_1".to_owned(),
            stats: vec!["+50 to Strength".to_owned()],
            replaced: true,
            jewel_name: "Test Jewel".to_owned(),
        })
    );
    let small = by_id(11).ok_or("node 11 is not conquered")?;
    assert_eq!(small.display_name, "Node 11");
    assert_eq!(small.stats, ["+4 to Strength"]);
    assert!(!small.replaced);
    // Ascendancy nodes and nodes outside the radius are not conquered.
    assert!(by_id(22).is_none());
    assert!(by_id(14).is_none());
    Ok(())
}

/// Anointed nodes of a build with jewels in sockets 10 and 19, each `(name, lines)`.
fn jewel_anoints(
    amulet: &str,
    jewels: [(&str, &str); 2],
) -> Result<Vec<AnointedNode>, Box<dyn std::error::Error>> {
    let jewel =
        |(name, lines): (&str, &str)| format!("Rarity: RARE\n{name}\nCobalt Jewel\n{lines}");
    let gear = [
        Gear {
            slot: "Amulet",
            text: format!("Rarity: RARE\nTest Choker\nGold Amulet\n{amulet}"),
        },
        Gear {
            slot: "Jewel 10",
            text: jewel(jewels[0]),
        },
        Gear {
            slot: "Jewel 19",
            text: jewel(jewels[1]),
        },
    ];
    let spec = Spec {
        nodes: &[1, 10, 19],
        gear: &gear,
        tree_xml: r#"<Sockets><Socket nodeId="10" itemId="2"/><Socket nodeId="19" itemId="3"/></Sockets>"#,
        ..Spec::default()
    };
    Ok(
        passive_tree_annotations(&build_xml(&spec)?, &tree()?, &data()?, crate::parser())?
            .anointed_nodes,
    )
}

const FLESH_LINE: &str =
    "Allocates Ngamahu, Flame's Advance if you have the matching modifier on Forbidden Flesh";
const FLAME_LINE: &str =
    "Allocates Ngamahu, Flame's Advance if you have the matching modifier on Forbidden Flame";

#[test]
fn forbidden_pair_of_the_class_names_both_jewels() -> TestResult {
    let flesh = format!("Requires Class Marauder\nImplicits: 0\n{FLESH_LINE}");
    let flame = format!("Requires Class Marauder\nImplicits: 0\n{FLAME_LINE}");
    // The jewel with the Flesh line comes first, whatever its socket.
    let found = jewel_anoints("", [("Flame Jewel", &flame), ("Flesh Jewel", &flesh)])?;
    let expected = AnointedNode {
        node_id: 25,
        name: "Ngamahu, Flame's Advance".to_owned(),
        source: "Flesh Jewel + Flame Jewel".to_owned(),
    };
    assert_eq!(found, [expected]);
    let witch = format!("Requires Class Witch\nImplicits: 0\n{FLAME_LINE}");
    let found = jewel_anoints("", [("Flesh Jewel", &flesh), ("Flame Jewel", &witch)])?;
    assert_eq!(found, []);
    Ok(())
}

#[test]
fn node_that_two_items_allocate_is_listed_once() -> TestResult {
    let line = "Implicits: 0\nAllocates Node 15";
    let found = jewel_anoints(
        "Allocates Node 15",
        [("First Jewel", line), ("Second Jewel", line)],
    )?;
    let expected = AnointedNode {
        node_id: 15,
        name: "Node 15".to_owned(),
        source: "Test Choker".to_owned(),
    };
    assert_eq!(found, [expected]);
    Ok(())
}

#[test]
fn sockets_inside_cluster_jewels_have_no_highlight() -> TestResult {
    let doc = Scenario {
        radius: "Small",
        lines: "+5 to maximum Life",
        copies: &[6910],
        nodes: &[1, 10, 6910],
        ..Scenario::default()
    }
    .doc()?;
    let annotations = passive_tree_annotations(&doc, &tree()?, &data()?, crate::parser())?;
    let sockets: Vec<u32> = annotations
        .jewel_radii
        .iter()
        .map(|j| j.socket_id)
        .collect();
    assert_eq!(sockets, [10]);
    Ok(())
}

/// Annotations of a build with a timeless jewel scenario. The lookup tables are in the temporary
/// directory `name`.
fn timeless_annotations(
    name: &str,
    scenario: &Scenario<'_>,
) -> Result<PassiveTreeAnnotations, Box<dyn std::error::Error>> {
    Ok(passive_tree_annotations(
        &scenario.doc()?,
        &tree()?,
        &*timeless_data(name)?,
        crate::parser(),
    )?)
}

#[test]
fn tattooed_node_in_a_timeless_radius_gets_the_attribute_change() -> TestResult {
    let annotations = timeless_annotations(
        "tattoo",
        &Scenario {
            lines: LETHAL_PRIDE,
            nodes: &[1, 10, 11],
            spec_xml: r#"<Overrides><Override nodeId="11" dn="Tattoo">+30 to Strength</Override></Overrides>"#,
            ..Scenario::default()
        },
    )?;
    let node = annotations
        .timeless_nodes
        .iter()
        .find(|node| node.node_id == 11)
        .ok_or("node 11 is not conquered")?;
    // An untattooed small node gets +4 Strength.
    assert_eq!(node.stats, ["+2 to Strength"]);
    assert!(!node.replaced);
    Ok(())
}

#[test]
fn second_limited_timeless_jewel_is_skipped_unless_limits_are_ignored() -> TestResult {
    let sockets = |config: &[&str]| -> Result<Vec<u32>, Box<dyn std::error::Error>> {
        let annotations = timeless_annotations(
            "limit",
            &Scenario {
                lines: LETHAL_PRIDE,
                header: "Limited to: 1",
                copies: &[19],
                nodes: &[1, 10, 11, 19],
                config,
                ..Scenario::default()
            },
        )?;
        Ok(annotations
            .jewel_radii
            .iter()
            .map(|j| j.socket_id)
            .collect())
    };
    assert_eq!(sockets(&[])?, [10]);
    let ignored = [r#"<Input name="ignoreJewelLimits" boolean="true"/>"#];
    assert_eq!(sockets(&ignored)?, [10, 19]);
    Ok(())
}

#[test]
fn allocated_sockets_have_the_path_to_the_class_start() -> TestResult {
    let mut tree = tree()?;
    for (from, to) in [(1, 11), (11, 10)] {
        for node in &mut tree.nodes {
            if node.id == from {
                node.out_edges.push(to);
            } else if node.id == to {
                node.in_edges.push(from);
            }
        }
    }
    let paths = |lines| -> Result<Vec<ClassStartPath>, Box<dyn std::error::Error>> {
        let doc = Scenario {
            lines,
            nodes: &[1, 10, 11, 19],
            ..Scenario::default()
        }
        .doc()?;
        Ok(passive_tree_annotations(&doc, &tree, &data()?, crate::parser())?.class_start_paths)
    };
    // Socket 19 has no link to the start.
    let plain = ClassStartPath {
        socket_id: 10,
        distance: 1,
        scales_jewel: false,
        nodes: vec![10, 11, 1],
    };
    assert_eq!(paths("+5 to maximum Life")?, std::slice::from_ref(&plain));
    let split = "This Jewel's Socket has 25% increased effect per Allocated Passive Skill between \
                 it and your Class' starting location";
    let scaled = ClassStartPath {
        scales_jewel: true,
        ..plain
    };
    assert_eq!(paths(split)?, [scaled]);
    Ok(())
}
