use pob_core::Game;
use serde_json::json;

use super::tests::{TestResult, asc_node, test_class, test_data, test_node};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState, GameData};

/// Graph layout for `PoE` 2 weapon-set tests:
///   1 (start) -- 2 (normal) -- 3 (normal) -- 4 (normal)
///                 |               |           |
///                 |               +-- 12 (keystone)
///                 +-- 5 (normal) -- 6 (normal)+
///   1 -- 7 (keystone), 1 -- 8 (`jewel_socket`), 10 (`asc_start`) -- 11 (ascendancy)
fn poe2_data() -> Result<GameData, Box<dyn std::error::Error>> {
    test_data(
        Game::Poe2,
        "test",
        &[test_class(1, "Sorceress", 1, &["Stormweaver"])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2, 7, 8], &[]),
            test_node(2, "Hub", "normal", &[3, 5], &["+5 to Intelligence"]),
            test_node(3, "Top A", "normal", &[4, 12], &["+5 to Intelligence"]),
            test_node(4, "Top B", "normal", &[6], &["+5 to Intelligence"]),
            test_node(5, "Bot A", "normal", &[6], &["+5 to Intelligence"]),
            test_node(6, "Bot B", "normal", &[], &["+5 to Intelligence"]),
            test_node(7, "Keystone", "keystone", &[], &[]),
            test_node(8, "Socket", "jewel_socket", &[], &[]),
            asc_node(10, "Stormweaver", "ascendancy_start", "Stormweaver", &[11]),
            asc_node(11, "Storm", "notable", "Stormweaver", &[]),
            test_node(12, "Remote Keystone", "keystone", &[], &[]),
        ],
    )
}

fn poe2_state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    poe2_state_with_sets(nodes, "")
}

/// Imports `nodes` with `weapon_sets` (`<WeaponSet1 nodes="3"/>`).
fn poe2_state_with_sets(
    nodes: &str,
    weapon_sets: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(poe2_data()?);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\" \
         ascendClassName=\"Stormweaver\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" ascendClassId=\"1\" nodes=\"{nodes}\">\
         {weapon_sets}</Spec></Tree></PathOfBuilding2>"
    ))?;
    Ok(state)
}

#[test]
fn weapon_set_validation_rejects_invalid_numbers_and_poe1() -> TestResult {
    let mut poe2 = poe2_state("1,2")?;
    assert!(matches!(
        poe2.toggle_passive_node(3, 4),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        poe2.allocate_passive_nodes(&[3], 4),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        poe2.preview_node_toggle(3, 4),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        poe2.preview_nodes_allocation(&[3], 4),
        Err(BuildError::InvalidInput(_))
    ));

    let mut poe1 = BuildState::new();
    poe1.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    assert!(matches!(
        poe1.toggle_passive_node(2, 1),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        poe1.allocate_passive_nodes(&[2], 2),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn set1_and_set2_allocation_excludes_keystone_socket_and_ascendancy() -> TestResult {
    let mut state = poe2_state("1,2,10")?;
    state.allocate_passive_nodes(&[3, 4], 1)?;
    state.allocate_passive_nodes(&[5, 6], 2)?;
    state.toggle_passive_node(7, 1)?;
    state.toggle_passive_node(8, 2)?;
    state.toggle_passive_node(11, 1)?;

    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("missing spec")?;
    assert_eq!(spec.weapon_sets.get(&1), Some(&vec![3, 4]));
    assert_eq!(spec.weapon_sets.get(&2), Some(&vec![5, 6]));
    assert!(spec.nodes.contains(&7));
    assert!(spec.nodes.contains(&8));
    assert!(spec.nodes.contains(&11));
    Ok(())
}

#[test]
fn set3_allocation_pruning_and_promotion_work_independently() -> TestResult {
    let mut state = poe2_state("1,2")?;
    state.allocate_passive_nodes(&[3, 4], 3)?;
    state.allocate_passive_nodes(&[5, 6], 2)?;
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(spec.weapon_sets.get(&3), Some(&vec![3, 4]));
    assert_eq!(spec.weapon_sets.get(&2), Some(&vec![5, 6]));

    // Removing 3(set3) prunes 4(set3) without crossing into 6(set2).
    assert!(!state.toggle_passive_node(3, 0)?);
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(!spec.weapon_sets.contains_key(&3));
    assert_eq!(spec.weapon_sets.get(&2), Some(&vec![5, 6]));

    // Undo restores set 3, then Main allocation promotes set 3 back to main.
    state.undo()?;
    let mut promote = poe2_state("1,2")?;
    promote.allocate_passive_nodes(&[3, 4], 3)?;
    promote.toggle_passive_node(6, 0)?;
    let spec = active_spec(promote.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(spec.nodes.contains(&6));
    assert!(spec.weapon_sets.is_empty());
    Ok(())
}

#[test]
fn main_allocation_promotes_weapon_set_branch_back_to_main() -> TestResult {
    let mut state = poe2_state("1,2")?;
    state.allocate_passive_nodes(&[3, 4], 1)?;
    assert_eq!(
        active_spec(state.active_build().ok_or("missing")?)
            .ok_or("spec")?
            .weapon_sets
            .get(&1),
        Some(&vec![3, 4])
    );

    // Allocating node 6 in Main mode bridges through Set 1 branch [3, 4] and promotes them.
    state.toggle_passive_node(6, 0)?;
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(spec.nodes.contains(&6));
    assert_eq!(spec.weapon_sets.len(), 0);
    Ok(())
}

#[test]
fn unallocating_prunes_per_set_without_crossing_other_weapon_set_and_undoes() -> TestResult {
    let mut state = poe2_state("1,2")?;
    state.allocate_passive_nodes(&[3, 4], 1)?;
    state.allocate_passive_nodes(&[5, 6], 2)?;

    // Removing 3(set1) must prune 4(set1) even though 4 touches 6(set2).
    let preview = state.preview_node_toggle(3, 0)?;
    assert_eq!(preview.removed_nodes, vec![3, 4]);

    assert!(!state.toggle_passive_node(3, 0)?);
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(!spec.nodes.contains(&3));
    assert!(!spec.nodes.contains(&4));
    assert!(!spec.weapon_sets.contains_key(&1));
    assert_eq!(spec.weapon_sets.get(&2), Some(&vec![5, 6]));

    state.undo()?;
    let restored = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(restored.nodes.contains(&3));
    assert!(restored.nodes.contains(&4));
    assert_eq!(restored.weapon_sets.get(&1), Some(&vec![3, 4]));
    Ok(())
}

#[test]
fn set_mode_rejects_stays_main_node_behind_weapon_set_bridge() -> TestResult {
    let mut state = poe2_state("1,2")?;

    // Path [3, 12] in Set 1 assigns 3 to Set 1 and would leave keystone 12 without a main link.
    assert!(matches!(
        state.allocate_passive_nodes(&[3, 12], 1),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.preview_nodes_allocation(&[3, 12], 1),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(
        active_spec(state.active_build().ok_or("missing")?)
            .ok_or("spec")?
            .nodes,
        vec![1, 2]
    );

    // Even with 3 already allocated in Set 1, toggling keystone 12 in Set 1 is rejected.
    state.toggle_passive_node(3, 1)?;
    assert!(matches!(
        state.toggle_passive_node(12, 1),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(
        !active_spec(state.active_build().ok_or("missing")?)
            .ok_or("spec")?
            .nodes
            .contains(&12)
    );

    // Main mode promotes 3 to Main and allocates keystone 12 cleanly.
    state.allocate_passive_nodes(&[3, 12], 0)?;
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(spec.nodes.contains(&12));
    assert_eq!(spec.weapon_sets.len(), 0);
    Ok(())
}

/// A main node that links to the start only through a node of weapon set 1 has no path to the
/// start, so the import drops it (`CanPathThroughAllocMode`, `BuildAllDependsAndPaths`).
#[test]
fn an_import_drops_a_main_node_behind_a_weapon_set_node() -> TestResult {
    let state = poe2_state_with_sets("1,2,3,12", "<WeaponSet1 nodes=\"3\"/>")?;
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(spec.nodes, vec![1, 2, 3]);
    assert_eq!(spec.weapon_sets.get(&1), Some(&vec![3]));
    assert!(!state.is_dirty());

    let preview = state.preview_node_toggle(3, 0)?;
    assert_eq!(preview.removed_nodes, vec![3]);
    Ok(())
}

/// A main node that keeps a link to the start only through nodes of weapon set 2 goes with the
/// main node that linked it.
#[test]
fn unallocating_prunes_a_main_node_left_behind_weapon_set_nodes() -> TestResult {
    let mut state = poe2_state_with_sets("1,2,3,4,5,6", "<WeaponSet2 nodes=\"5,6\"/>")?;
    assert!(!state.toggle_passive_node(3, 0)?);
    let doc = state.active_build().ok_or("missing")?;
    let nodes = active_spec(doc).map(|spec| spec.nodes.clone());
    assert_eq!(nodes, Some(vec![1, 2, 5, 6]));
    Ok(())
}

#[test]
fn reset_tree_clears_weapon_sets_and_attribute_choices_but_keeps_starts() -> TestResult {
    let mut state = poe2_state("1,2,10,11")?;
    state.allocate_passive_nodes(&[3, 4], 1)?;
    state.allocate_passive_nodes(&[5, 6], 2)?;
    state.active_build_mut()?.specs[0].attribute_overrides.push(
        pob_core::build_xml::AttributeOverride {
            str_nodes: vec![2],
            ..pob_core::build_xml::AttributeOverride::default()
        },
    );
    let before = state.active_build_ref()?.clone();
    assert!(!before.specs[0].weapon_sets.is_empty());

    state.reset_tree()?;
    let spec = active_spec(state.active_build_ref()?).ok_or("no spec")?;
    assert_eq!(spec.nodes, [1, 10]);
    assert_eq!(spec.weapon_sets.len(), 0);
    assert_eq!(
        spec.attribute_overrides,
        [] as [pob_core::build_xml::AttributeOverride; 0]
    );
    let counts = state.allocation_counts(None)?.ok_or("no counts")?;
    assert_eq!((counts.points, counts.ascendancy), (0, 0));

    state.undo()?;
    assert_eq!(state.active_build_ref()?, &before);
    Ok(())
}

#[test]
fn only_weapon_set_nodes_require_set_mode_and_replace_same_set_siblings() -> TestResult {
    let mut parent = asc_node(
        20,
        "Manifold Master",
        "notable",
        "Master at Arms",
        &[21, 22],
    );
    parent["in_edges"] = json!([10]);
    let mut malice = asc_node(
        21,
        "Weapon Mastery: Malice",
        "notable",
        "Master at Arms",
        &[],
    );
    malice["in_edges"] = json!([20]);
    malice["only_weapon_set"] = json!(true);
    malice["free_allocate"] = json!(true);
    let mut ruin = asc_node(22, "Weapon Mastery: Ruin", "notable", "Master at Arms", &[]);
    ruin["in_edges"] = json!([20]);
    ruin["only_weapon_set"] = json!(true);
    ruin["free_allocate"] = json!(true);
    let mut quest = test_node(
        30,
        "Candlemass' Essence",
        "normal",
        &[],
        &["+20 to maximum Life"],
    );
    quest["free_allocate"] = json!(true);
    quest["quest_reward"] = json!(true);

    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[test_class(3, "Duelist", 1, &["Master at Arms"])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[], &[]),
            asc_node(
                10,
                "Master at Arms",
                "ascendancy_start",
                "Master at Arms",
                &[20],
            ),
            parent,
            malice,
            ruin,
            quest,
        ],
    )?);
    state.import_build(
        "<PathOfBuilding2><Build level=\"20\" className=\"Duelist\" ascendClassName=\"Master at Arms\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"3\" ascendClassId=\"1\" nodes=\"1,10,20,30\"/>\
         </Tree></PathOfBuilding2>",
    )?;

    // Detached quest node survives import and uses 0 passive and 0 ascendancy points.
    let spec = active_spec(state.active_build_ref()?).ok_or("spec")?;
    assert!(spec.nodes.contains(&30));
    let counts = state.allocation_counts(None)?.ok_or("no counts")?;
    assert_eq!((counts.points, counts.ascendancy), (0, 1));

    // Only-weapon-set node is rejected in main mode (0).
    assert!(matches!(
        state.toggle_passive_node(21, 0),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.allocate_passive_nodes(&[21], 0),
        Err(BuildError::InvalidInput(_))
    ));

    // Allocating in Set 1 keeps Set 1 mode (not forced to main despite ascendancy_name).
    assert!(state.toggle_passive_node(21, 1)?);
    let spec = active_spec(state.active_build_ref()?).ok_or("spec")?;
    assert_eq!(spec.weapon_sets.get(&1), Some(&vec![21]));

    // Allocating a sibling in Set 2 keeps Set 1's sibling intact.
    assert!(state.toggle_passive_node(22, 2)?);
    let spec = active_spec(state.active_build_ref()?).ok_or("spec")?;
    assert_eq!(spec.weapon_sets.get(&1), Some(&vec![21]));
    assert_eq!(spec.weapon_sets.get(&2), Some(&vec![22]));

    // Allocating sibling 22 in Set 1 replaces 21 in Set 1.
    let mut same_set = state;
    same_set.toggle_passive_node(22, 0)?; // unallocate 22 first
    assert_eq!(same_set.preview_node_toggle(22, 1)?.removed_nodes, vec![21]);
    assert!(same_set.toggle_passive_node(22, 1)?);
    let spec = active_spec(same_set.active_build_ref()?).ok_or("spec")?;
    assert!(!spec.nodes.contains(&21));
    assert_eq!(spec.weapon_sets.get(&1), Some(&vec![22]));
    Ok(())
}
