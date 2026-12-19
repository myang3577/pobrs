use serde_json::json;

use super::super::tests::{TestResult, asc_node, test_node};
use super::tests::{assert_close, entry, entry_ids, life, poe2_state_with};
use crate::CancelToken;

#[test]
fn main_paths_start_from_weapon_set_nodes_that_stay_in_their_set() -> TestResult {
    // 1 (start) - 2 (Set 2, +10 life) - 3 - 4 (+30 life notable).
    let tree = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Set Node", "normal", &[3], &["+10 to maximum Life"]),
        test_node(3, "Path", "normal", &[4], &["+10 to maximum Mana"]),
        test_node(4, "Notable", "notable", &[], &["+30 to maximum Life"]),
    ];
    let state = poe2_state_with(&tree, "1,2", "<WeaponSet2 nodes=\"2\"/>")?;
    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;
    let notable = entry(&result, 4)?;
    assert_eq!(notable.points, Some(2));
    // The path joins the main tree, and the Set 2 node does not: its life stays out.
    assert_close(notable.per_point, notable.power / 2.0);
    Ok(())
}

#[test]
fn a_path_from_the_main_tree_wins_over_one_of_the_same_length_from_a_weapon_set() -> TestResult {
    // 1 (start) - 2 (Set 1) - 3 - 6 (notable), and 1 - 4 (main) - 5 (+10 life) - 6.
    let tree = [
        test_node(1, "Start", "class_start", &[2, 4], &[]),
        test_node(2, "Set Node", "normal", &[3], &["+10 to maximum Mana"]),
        test_node(3, "Set Path", "normal", &[6], &["+10 to maximum Mana"]),
        test_node(4, "Main Node", "normal", &[5], &["+10 to maximum Mana"]),
        test_node(5, "Main Path", "normal", &[6], &["+10 to maximum Life"]),
        test_node(6, "Notable", "notable", &[], &["+30 to maximum Life"]),
    ];
    let state = poe2_state_with(&tree, "1,2,4", "<WeaponSet1 nodes=\"2\"/>")?;
    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;
    let notable = entry(&result, 6)?;
    assert_eq!(notable.points, Some(2));
    // The path takes the life node of the main route. The Set 1 route gives only the notable.
    assert!(notable.per_point > notable.power / 2.0 + 1.0, "{notable:?}");
    Ok(())
}

/// `PoE` 2 tree: 1 (start) - 2 (+10 life, locked by the Oracle node 9) - 3 (+30 life notable),
/// and the Oracle start 8 - 9.
fn locked_tree() -> [serde_json::Value; 5] {
    let mut locked = test_node(2, "Locked", "normal", &[3], &["+10 to maximum Life"]);
    locked["unlock_nodes"] = json!([9]);
    [
        test_node(1, "Start", "class_start", &[2], &[]),
        locked,
        test_node(3, "Notable", "notable", &[], &["+30 to maximum Life"]),
        asc_node(8, "Oracle", "ascendancy_start", "Oracle", &[9]),
        asc_node(9, "Oracle Unlock", "notable", "Oracle", &[]),
    ]
}

#[test]
fn a_node_behind_a_locked_ascendancy_node_gets_no_power_and_no_path() -> TestResult {
    let state = poe2_state_with(&locked_tree(), "1", "")?;
    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;
    // The locked node is hidden, and no path goes through it to the notable.
    assert_eq!(entry_ids(&result), vec![3]);
    assert_eq!(entry(&result, 3)?.points, None);

    let state = poe2_state_with(&locked_tree(), "1,8,9", "")?;
    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;
    assert_eq!(entry(&result, 2)?.points, Some(1));
    assert_eq!(entry(&result, 3)?.points, Some(2));
    Ok(())
}
