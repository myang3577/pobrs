//! Searches by node kind, by the state of the build, and by timeless jewel changes.

use pob_core::tree_annotations::TimelessNodeAnnotation;

use super::{Build, check, named, search, three};
use crate::layout::{GraphNode, GraphVariant, MasteryEffect, NodeStyle};

fn typed() -> Vec<GraphNode> {
    let mut mastery = named(7, NodeStyle::Mastery, "Life Mastery", &[]);
    mastery.mastery_effects = vec![MasteryEffect {
        id: 1,
        stats: vec!["Regenerate 2% of Life per second while moving".to_owned()],
    }];
    vec![
        named(1, NodeStyle::Normal, "Small", &[]),
        named(2, NodeStyle::Notable, "Notable", &[]),
        named(3, NodeStyle::Keystone, "Keystone", &[]),
        named(4, NodeStyle::Mastery, "Mastery", &[]),
        named(5, NodeStyle::Socket, "Socket", &[]),
        named(65_537, NodeStyle::Notable, "Cluster", &[]),
        named(6, NodeStyle::Start, "is:odd", &[]),
        mastery,
    ]
}

#[test]
fn matches_by_node_kind_unknown_flag_text_or_mastery_effect() {
    check(
        &typed(),
        &[
            ("is:small", &[1]),
            ("is:NOTABLE", &[2, 65_537]),
            ("is:keystone, is:mastery", &[3, 4, 7]),
            ("is:socket", &[5]),
            ("is:cluster", &[65_537]),
            ("is:notable -is:cluster", &[2]),
            ("is:odd", &[6]),
            ("while moving", &[7]),
        ],
    );
}

#[test]
fn matches_mounted_cluster_child_sockets_with_tree_ids_as_cluster_nodes() {
    let nodes = [
        named(10_532, NodeStyle::Socket, "Socket", &[]),
        named(5, NodeStyle::Socket, "Socket", &[]),
    ];
    let build = Build {
        cluster_sockets: [10_532].into_iter().collect(),
        ..Build::default()
    };
    assert_eq!(search(&nodes, "is:cluster is:socket", &build), [10_532]);
    assert_eq!(
        search(&nodes, "is:cluster", &Build::default()),
        Vec::<u32>::new()
    );
}

fn timeless(
    node_id: u32,
    (original_name, display_name): (&str, &str),
    stat: &str,
    replaced: bool,
) -> (u32, TimelessNodeAnnotation) {
    let annotation = TimelessNodeAnnotation {
        node_id,
        original_name: original_name.to_owned(),
        display_name: display_name.to_owned(),
        stats: vec![stat.to_owned()],
        replaced,
        jewel_name: "Lethal Pride".to_owned(),
    };
    (node_id, annotation)
}

#[test]
fn matches_by_allocation_and_timeless_jewel_changes() {
    let build = Build {
        allocated: [1, 3].into_iter().collect(),
        timeless: [
            timeless(
                3,
                ("Iron Reflexes", "Ritual of Might"),
                "+20 to Strength",
                true,
            ),
            timeless(
                1,
                ("Heart of Oak", "Heart of Oak"),
                "+5 to Dexterity",
                false,
            ),
        ]
        .into_iter()
        .collect(),
        ..Build::default()
    };
    let cases: [(&str, &[u32]); 9] = [
        ("is:allocated", &[1, 3]),
        ("is:unallocated", &[2]),
        ("!is:allocated fire", &[2]),
        ("stat:strength", &[3]),
        ("name:ritual", &[3]),
        ("name:reflexes", &[3]),
        ("evasion", &[]),
        ("stat:dexterity", &[1]),
        ("stat:dexterity stat:maximum", &[1]),
    ];
    for (query, expected) in cases {
        assert_eq!(search(&three(), query, &build), expected, "{query}");
    }
    // Without the build, no node is allocated and no jewel changes a node.
    check(&three(), &[("is:allocated", &[]), ("strength", &[])]);
}

#[test]
fn skips_the_nodes_whose_unlock_constraint_is_unmet() {
    let build = Build {
        locked: [2].into_iter().collect(),
        ..Build::default()
    };
    assert_eq!(search(&three(), "fire, heart", &build), [1]);
    assert_eq!(search(&three(), "walker", &build), Vec::<u32>::new());
}

#[test]
fn matches_the_names_and_stats_of_the_variants_of_a_variant_node() {
    let mut node = named(1, NodeStyle::Notable, "Ancestral Bond", &[]);
    node.variants = vec![
        GraphVariant {
            effect_id: 1,
            name: "Redblade".to_owned(),
            stats: vec!["+20 to Strength".to_owned()],
        },
        GraphVariant {
            effect_id: 2,
            name: "Brinerot".to_owned(),
            stats: vec!["+20 to Dexterity".to_owned()],
        },
    ];
    check(
        &[node, named(2, NodeStyle::Notable, "Other", &[])],
        &[
            ("redblade", &[1]),
            ("to dexterity", &[1]),
            ("ancestral", &[1]),
            ("other", &[2]),
        ],
    );
}
