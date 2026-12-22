//! The ring layouts, small passive names, and notable order of cluster jewels come from the game
//! data (`PassiveTreeExpansionJewels`, `PassiveTreeExpansionSkills`, and
//! `PassiveTreeExpansionSpecialSkills`).

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{ClusterSubgraphs, cluster_subgraphs};
use pob_poe1::mod_parser::ModParser;

use super::layout::{LARGE_ENTRANCE, OUTER, cluster_build, cluster_tree};
use crate::TestResult;

/// The subgraphs of the large cluster jewel of `cluster_build` with the shipped game data that
/// `change` edits.
fn subgraphs(
    change: impl FnOnce(&mut GameDataBundle),
) -> Result<ClusterSubgraphs, Box<dyn std::error::Error>> {
    let (shipped, trees) = pob_fixtures::shipped_parser_inputs(Game::Poe1);
    let mut data = shipped.clone();
    change(&mut data);
    let parser = ModParser::new(&data, trees);
    Ok(cluster_subgraphs(
        &cluster_build(&[OUTER])?,
        &cluster_tree()?,
        &parser,
    ))
}

fn large(data: &mut GameDataBundle) -> Option<&mut pob_data_gen::game_data::ClusterJewelDef> {
    data.cluster_jewels
        .iter_mut()
        .find(|jewel| jewel.base_name == "Large Cluster Jewel")
}

fn node_id(graph: &ClusterSubgraphs, name: &str) -> Option<u32> {
    graph
        .nodes
        .iter()
        .find(|node| node.name == name)
        .map(|node| node.id)
}

#[test]
fn the_ring_positions_come_from_the_game_data() -> TestResult {
    let shipped = subgraphs(|_| {})?;
    assert!(shipped.nodes.iter().any(|node| node.id == LARGE_ENTRANCE));
    let moved = subgraphs(|data| {
        if let Some(large) = large(data) {
            large.small_indices = vec![1, 3, 5, 7, 9, 11, 0, 2, 4, 6, 8, 10];
        }
    })?;
    let smalls: Vec<u32> = moved
        .nodes
        .iter()
        .filter(|node| node.name == "Bow Damage")
        .map(|node| node.id - LARGE_ENTRANCE)
        .collect();
    assert_eq!(smalls, [1, 3, 5, 7]);
    Ok(())
}

#[test]
fn the_small_passive_name_comes_from_the_game_data() -> TestResult {
    let graph = subgraphs(|data| {
        let skills = large(data).map(|large| large.skills.iter_mut());
        for skill in skills.into_iter().flatten() {
            if skill.name == "Bow Damage" {
                skill.name = "Archery".to_owned();
            }
        }
    })?;
    assert!(node_id(&graph, "Archery").is_some());
    assert!(node_id(&graph, "Bow Damage").is_none());
    Ok(())
}

#[test]
fn the_notable_order_comes_from_the_game_data() -> TestResult {
    let shipped = subgraphs(|_| {})?;
    let swapped = subgraphs(|data| {
        let order = &mut data.cluster_special_skills.notable_sort_order;
        let deep_cuts = order.get("Deep Cuts").copied();
        let smite = order.get("Smite the Weak").copied();
        if let (Some(deep_cuts), Some(smite)) = (deep_cuts, smite) {
            order.insert("Deep Cuts".to_owned(), smite);
            order.insert("Smite the Weak".to_owned(), deep_cuts);
        }
    })?;
    assert_eq!(
        node_id(&swapped, "Deep Cuts"),
        node_id(&shipped, "Smite the Weak")
    );
    assert_eq!(
        node_id(&swapped, "Smite the Weak"),
        node_id(&shipped, "Deep Cuts")
    );
    assert_ne!(
        node_id(&shipped, "Deep Cuts"),
        node_id(&shipped, "Smite the Weak")
    );
    Ok(())
}
