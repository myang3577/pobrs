//! Passive tree annotations: anointed nodes, jewel radii, and timeless jewel changes.

use pob_core::tree_annotations::{AnointedNode, JewelRadiusHighlight, TimelessNodeAnnotation};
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
    let annotations = passive_tree_annotations(&build_xml(&spec)?, &tree()?, &data()?);
    let expected = AnointedNode {
        node_id: 15,
        name: "Node 15".to_owned(),
        source: "Test Choker".to_owned(),
    };
    assert_eq!(annotations.anointed_nodes, [expected]);
    assert_eq!(annotations.jewel_radii, []);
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
    let annotations = passive_tree_annotations(&doc, &tree()?, &data()?);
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
    let annotations = passive_tree_annotations(&doc, &tree()?, &timeless_data(None)?);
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
