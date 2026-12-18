use std::collections::HashMap;

use pob_core::Game;
use pob_core::tree_annotations::TimelessNodeAnnotation;

use super::{PreviewPassives, has_allocated_tree, preview_passives};
use crate::BuildView;
use crate::tests::loaded_state;
use crate::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use crate::views::tree::overrides::NodeOverrideView;
use crate::views::tree::tree_node_views;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A build of the test state and a node of its tree, whose fields the test nodes take.
struct Fixture {
    build: BuildView,
    template: TreeNodeView,
}

impl Fixture {
    fn new(allocated: &[u32]) -> Result<Self, Box<dyn std::error::Error>> {
        let state = loaded_state()?;
        let template = state
            .with_game_tree(Game::Poe1, |bundle, tree| {
                let first = tree.nodes.iter().map(|node| (node.id, (0.0, 0.0))).take(1);
                tree_node_views(tree, bundle, first)
                    .nodes
                    .into_iter()
                    .next()
            })?
            .flatten()
            .ok_or("the test tree has a node")?;
        let mut build = state.build_view()?.ok_or("no build view")?;
        build.allocated_nodes = allocated.to_vec();
        build.cluster_graph.nodes.clear();
        build.node_overrides.clear();
        build.tree_annotations.timeless_nodes.clear();
        Ok(Self { build, template })
    }

    fn node(&self, id: u32, kind: TreeNodeKind, name: &str) -> TreeNodeView {
        TreeNodeView {
            id,
            name: name.to_owned(),
            kind,
            ascendancy: false,
            ascendancy_name: None,
            choice: None,
            ..self.template.clone()
        }
    }

    fn ascendancy_notable(&self, id: u32, name: &str) -> TreeNodeView {
        TreeNodeView {
            ascendancy: true,
            ascendancy_name: Some("Juggernaut".to_owned()),
            ..self.node(id, TreeNodeKind::Notable, name)
        }
    }

    /// The passive tree of the tests, by node ID.
    fn tree(&self) -> HashMap<u32, TreeNodeView> {
        [
            self.node(1, TreeNodeKind::Start, "Marauder"),
            self.node(2, TreeNodeKind::Normal, "Strength"),
            self.node(3, TreeNodeKind::Keystone, "Resolute Technique"),
            self.node(4, TreeNodeKind::Keystone, "Mind Over Matter"),
            self.node(5, TreeNodeKind::Notable, "Born to Fight"),
            self.node(6, TreeNodeKind::Notable, "Cruel Preparation"),
            self.ascendancy_notable(7, "Unstoppable"),
            self.ascendancy_notable(8, "Unbreakable"),
            self.node(9, TreeNodeKind::Mastery, "Life Mastery"),
            self.node(10, TreeNodeKind::Socket, "Jewel Socket"),
            self.node(11, TreeNodeKind::Keystone, "Unallocated Keystone"),
        ]
        .into_iter()
        .map(|node| (node.id, node))
        .collect()
    }
}

fn node_override(node_id: u32, name: &str) -> NodeOverrideView {
    NodeOverrideView {
        node_id,
        name: name.to_owned(),
        icon: None,
        active_effect_image: None,
        stats: Vec::new(),
        variant_effect_id: None,
    }
}

fn timeless(node_id: u32, original: &str, shown: &str, replaced: bool) -> TimelessNodeAnnotation {
    TimelessNodeAnnotation {
        node_id,
        original_name: original.to_owned(),
        display_name: shown.to_owned(),
        stats: Vec::new(),
        replaced,
        jewel_name: "Glorious Vanity".to_owned(),
    }
}

fn names(passives: &[super::PreviewPassive<'_>]) -> Vec<String> {
    passives
        .iter()
        .map(|passive| passive.name.to_owned())
        .collect()
}

#[test]
fn shows_the_tree_only_with_more_than_one_unique_allocated_node() -> TestResult {
    assert!(!has_allocated_tree(&Fixture::new(&[])?.build));
    assert!(!has_allocated_tree(&Fixture::new(&[1])?.build));
    assert!(!has_allocated_tree(&Fixture::new(&[1, 1])?.build));
    assert!(has_allocated_tree(&Fixture::new(&[1, 2])?.build));
    Ok(())
}

#[test]
fn lists_keystones_and_notables_with_timeless_cluster_and_override_names() -> TestResult {
    let mut fixture = Fixture::new(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 1001, 1002])?;
    let tree = fixture.tree();
    fixture.build.cluster_graph.nodes = vec![
        fixture.node(1001, TreeNodeKind::Notable, "Feed the Fury"),
        fixture.node(1002, TreeNodeKind::Keystone, "Hollow Palm Technique"),
        fixture.node(1003, TreeNodeKind::Notable, "Unallocated Cluster Notable"),
    ];
    fixture.build.node_overrides = vec![node_override(3, "Blood Magic")];
    fixture.build.tree_annotations.timeless_nodes = vec![
        timeless(4, "Mind Over Matter", "Corrupted Soul", true),
        timeless(6, "Cruel Preparation", "Ritual of Might", true),
    ];

    let passives = preview_passives(&fixture.build, |id| tree.get(&id));
    assert_eq!(
        names(&passives.keystones),
        ["Blood Magic", "Corrupted Soul", "Hollow Palm Technique"]
    );
    assert_eq!(
        names(&passives.ascendancy_notables),
        ["Unbreakable", "Unstoppable"]
    );
    assert_eq!(
        names(&passives.notables),
        ["Born to Fight", "Feed the Fury", "Ritual of Might"]
    );
    Ok(())
}

#[test]
fn keeps_the_tattoo_name_of_a_node_that_an_additive_timeless_jewel_changes() -> TestResult {
    let mut fixture = Fixture::new(&[1, 5])?;
    let tree = fixture.tree();
    fixture.build.node_overrides = vec![node_override(5, "Honoured Tattoo of the Oak")];
    fixture.build.tree_annotations.timeless_nodes =
        vec![timeless(5, "Born to Fight", "Born to Fight", false)];

    let passives = preview_passives(&fixture.build, |id| tree.get(&id));
    assert_eq!(names(&passives.notables), ["Honoured Tattoo of the Oak"]);
    Ok(())
}

#[test]
fn has_no_lists_when_only_small_passives_are_allocated() -> TestResult {
    let fixture = Fixture::new(&[1, 2, 9, 10])?;
    let tree = fixture.tree();
    assert_eq!(
        preview_passives(&fixture.build, |id| tree.get(&id)),
        PreviewPassives::default()
    );
    Ok(())
}
