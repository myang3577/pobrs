//! The choices of the user on nodes: variants and node overrides.

use pob_core::Game;
use pob_data_gen::tree::VariantRequirement;

use super::{ids, pairs};
use crate::layout::{GraphNode, GraphVariant, NodeStyle, NodeTextOverride, TreeGraph};
use crate::scene::NodeSet;
use crate::test_support::{graph, node};

/// A notable of the variant node 10 that needs `effect_id`.
fn variant(id: u32, effect_id: Option<u32>) -> GraphNode {
    GraphNode {
        variant_requirement: Some(VariantRequirement {
            node_id: 10,
            effect_id,
        }),
        ..node(id, NodeStyle::Notable, f64::from(id), 0.0)
    }
}

/// Start 1 - variant node 10 - 11 (needs 101), 12 (needs 102), and the preview 14.
fn variant_graph() -> TreeGraph {
    graph(
        Game::Poe2,
        vec![
            node(1, NodeStyle::Start, 1.0, 0.0),
            node(10, NodeStyle::Notable, 10.0, 0.0),
            variant(11, Some(101)),
            variant(12, Some(102)),
            variant(14, None),
        ],
        &[(1, 10), (10, 11), (10, 12), (10, 14)],
    )
}

fn choice(node_id: u32) -> NodeTextOverride {
    NodeTextOverride {
        node_id,
        name: "Chosen".to_owned(),
        icon: None,
        active_effect_image: None,
        stats: vec!["+5 to Strength".to_owned()],
        variant_effect_id: None,
    }
}

fn chose(effect: u32) -> Vec<NodeTextOverride> {
    vec![NodeTextOverride {
        variant_effect_id: Some(effect),
        ..choice(10)
    }]
}

fn shown(allocated: &[u32], choices: &[NodeTextOverride]) -> Vec<u32> {
    let allocated: NodeSet = allocated.iter().copied().collect();
    ids(&variant_graph().with_choices(&allocated, choices))
}

#[test]
fn shows_the_previews_while_the_variant_node_has_no_variant() {
    assert_eq!(shown(&[1], &[]), [1, 10, 14]);
    assert_eq!(shown(&[1, 10], &[]), [1, 10, 14]);
    // A variant counts only while its node is allocated.
    assert_eq!(shown(&[1], &chose(102)), [1, 10, 14]);
}

#[test]
fn shows_the_nodes_of_the_chosen_variant_and_their_edges() {
    assert_eq!(shown(&[1, 10], &chose(102)), [1, 10, 12]);
    assert_eq!(shown(&[1, 10], &chose(101)), [1, 10, 11]);
    let allocated: NodeSet = [1, 10].into_iter().collect();
    let chosen = variant_graph().with_choices(&allocated, &chose(102));
    assert_eq!(pairs(&chosen), [(1, 10), (10, 12)]);
    assert_eq!(chosen.neighbors(10).collect::<Vec<_>>(), [1, 12]);
}

#[test]
fn shows_the_text_and_the_art_of_a_choice() -> Result<(), Box<dyn std::error::Error>> {
    let mut base = node(2, NodeStyle::Notable, 0.0, 0.0);
    base.icon = Some("own.png".to_owned());
    base.active_effect_image = Some("own_effect.png".to_owned());
    let mut kept = base.clone();
    kept.id = 3;
    let tree = graph(Game::Poe2, vec![base, kept], &[(2, 3)]);
    let choices = [
        NodeTextOverride {
            icon: Some("chosen.png".to_owned()),
            ..choice(2)
        },
        NodeTextOverride {
            active_effect_image: Some("chosen_effect.png".to_owned()),
            ..choice(3)
        },
    ];
    let chosen = tree.with_choices(&NodeSet::default(), &choices);

    let icon_node = chosen.node(2).ok_or("no node 2")?;
    assert_eq!(icon_node.name, "Chosen");
    assert_eq!(icon_node.stats, ["+5 to Strength"]);
    for icon in [
        &icon_node.icon,
        &icon_node.active_icon,
        &icon_node.inactive_icon,
    ] {
        assert_eq!(icon.as_deref(), Some("chosen.png"));
    }
    assert_eq!(
        icon_node.active_effect_image.as_deref(),
        Some("own_effect.png")
    );

    let effect_node = chosen.node(3).ok_or("no node 3")?;
    assert_eq!(effect_node.icon.as_deref(), Some("own.png"));
    assert_eq!(effect_node.active_icon, None);
    assert_eq!(
        effect_node.active_effect_image.as_deref(),
        Some("chosen_effect.png")
    );
    assert_eq!(pairs(&chosen), [(2, 3)]);
    Ok(())
}

#[test]
fn a_chosen_variant_replaces_the_variants_of_the_node() {
    let variants = vec![
        GraphVariant {
            effect_id: 100,
            name: "Brinerot".to_owned(),
            stats: vec!["+20 to Dexterity".to_owned()],
        },
        GraphVariant {
            effect_id: 101,
            name: "Redblade".to_owned(),
            stats: vec!["+20 to Strength".to_owned()],
        },
    ];
    let mut base = variant_graph();
    for node in &mut base.nodes {
        if node.id == 10 {
            node.variants.clone_from(&variants);
        }
    }
    let node_10 = |graph: &TreeGraph| graph.nodes.iter().find(|node| node.id == 10).cloned();
    let allocated: NodeSet = [10].into_iter().collect();
    let without = base.with_choices(&allocated, &[]);
    assert_eq!(node_10(&without).map(|node| node.variants), Some(variants));
    assert_eq!(node_10(&without).and_then(|node| node.variant_index), None);
    let chosen = base.with_choices(&allocated, &chose(101));
    assert_eq!(node_10(&chosen).map(|node| node.variants), Some(Vec::new()));
    assert_eq!(
        node_10(&chosen).and_then(|node| node.variant_index),
        Some(2)
    );
}
