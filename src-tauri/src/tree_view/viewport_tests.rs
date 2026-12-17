use pob_core::Game;
use pob_data_gen::default_tree_version;

use super::tree_viewport_data;
use crate::tests::DesktopFixture;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn tree_viewport_data_requires_loaded_bundle() -> TestResult {
    let fixture = DesktopFixture::new("viewport")?;
    let state = crate::tests::workbench(&fixture);
    assert!(tree_viewport_data(&state, Game::Poe1)?.is_none());

    let data_dir = fixture.write_game_data(Game::Poe1, "data")?;
    state.load_game_data(Game::Poe1, &data_dir)?;
    assert!(tree_viewport_data(&state, Game::Poe2)?.is_none());
    assert!(tree_viewport_data(&state, Game::Poe1)?.is_some());
    Ok(())
}

#[test]
fn tree_viewport_data_positions_nodes_and_skips_proxy_nodes() -> TestResult {
    let fixture = DesktopFixture::new("viewport")?;
    let state = crate::tests::workbench(&fixture);
    let data_dir = fixture.write_game_data(Game::Poe1, "data")?;
    state.load_game_data(Game::Poe1, &data_dir)?;
    let graph = tree_viewport_data(&state, Game::Poe1)?.ok_or("missing tree graph")?;

    assert_eq!(graph.version, default_tree_version(Game::Poe1));
    let ids: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
    assert_eq!(ids, vec![1, 2]);
    assert_eq!(graph.edges, vec![[1, 2]]);
    // Orbit 0 sits on the group centre. Orbit 1 index 0 is straight up (smaller y).
    assert_eq!((graph.nodes[0].x, graph.nodes[0].y), (100.0, 200.0));
    assert!((graph.nodes[1].x - 100.0).abs() < 1e-9);
    assert!((graph.nodes[1].y - 118.0).abs() < 1e-9);
    assert_eq!(graph.nodes[1].stats, vec!["+10 to Strength".to_owned()]);
    Ok(())
}

#[test]
fn tree_viewport_includes_mastery_effects() -> TestResult {
    let tree = pob_fixtures::desktop_mastery_tree()?;
    let bundle = crate::tests::test_bundle_internal(tree.game)?;
    let graph = super::tree_graph_view(&tree, &bundle);
    let mastery_node = graph
        .nodes
        .iter()
        .find(|n| n.id == 4)
        .ok_or("missing mastery node")?;
    assert_eq!(mastery_node.mastery_effects.len(), 2);
    assert_eq!(mastery_node.mastery_effects[0].id, 101);

    Ok(())
}
