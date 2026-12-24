use pob_core::Game;

use super::super::tests::TestResult;
use super::tests::{life, poe1_data, poe1_state, poe1_xml};
use crate::{BuildError, BuildState, CancelToken, NodePowerRequest, PowerMetric, SetKind};

#[test]
fn power_cache_serves_the_same_request() -> TestResult {
    let mut state = poe1_state()?;
    assert_eq!(state.cached_node_power(&life(None))?, None);

    let result = state.compute_node_power(&life(None))?;

    assert_eq!(state.cached_node_power(&life(None))?, Some(result.clone()));
    assert_eq!(state.compute_node_power(&life(None))?, result);
    // The stat and the depth are part of the key.
    assert_eq!(state.cached_node_power(&life(Some(5)))?, None);
    let es = NodePowerRequest {
        metric: PowerMetric::Stat("EnergyShield".to_owned()),
        ..life(None)
    };
    assert_eq!(state.cached_node_power(&es)?, None);
    let set1 = NodePowerRequest {
        weapon_set: 1,
        ..life(None)
    };
    assert_eq!(state.cached_node_power(&set1)?, None);
    Ok(())
}

/// Edit of a test build.
type BuildChange = fn(&mut BuildState) -> Result<(), BuildError>;

fn is_cached(state: &mut BuildState) -> Result<bool, BuildError> {
    Ok(state.cached_node_power(&life(None))?.is_some())
}

/// Fills the cache, runs `change`, and returns whether the cache still has the result.
fn cached_after(state: &mut BuildState, change: BuildChange) -> Result<bool, BuildError> {
    state.compute_node_power(&life(None))?;
    change(state)?;
    is_cached(state)
}

#[test]
fn every_build_change_invalidates_the_power_cache() -> TestResult {
    let mut state = poe1_state()?;
    let changes: [BuildChange; 10] = [
        |s| s.toggle_passive_node(2, 0).map(drop),
        |s| s.set_config_bool("conditionFullLife".to_owned(), true),
        |s| s.add_skill_group(None, None),
        |s| s.create_set(SetKind::TreeSpec, None, true).map(drop),
        |s| s.undo(),
        |s| s.redo(),
        |s| {
            poe1_data()
                .map(|game_data| s.load_game_data(game_data))
                .map_err(|e| BuildError::InvalidInput(e.to_string()))
        },
        |s| {
            s.switch_game(Game::Poe2);
            s.switch_game(Game::Poe1);
            Ok(())
        },
        |s| s.new_build(Game::Poe1),
        |s| s.import_build(&poe1_xml("1")).map(drop),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        assert!(!cached_after(&mut state, change)?, "change {index}");
    }
    Ok(())
}

#[test]
fn unchanged_builds_keep_the_power_cache() -> TestResult {
    let mut state = poe1_state()?;
    state.set_config_bool("conditionFullLife".to_owned(), true)?;
    state.compute_node_power(&life(None))?;

    assert!(state.toggle_passive_node(99, 0).is_err());
    state.set_config_bool("conditionFullLife".to_owned(), true)?;
    state.mark_saved("saved");
    let snapshot = state.save_snapshot(Game::Poe1)?;
    assert!(state.mark_saved_snapshot("saved", &snapshot));
    state.forget_saved(crate::SavedKind::Build, "saved");

    assert!(is_cached(&mut state)?);
    Ok(())
}

#[test]
fn results_of_an_older_build_state_are_not_cached() -> TestResult {
    let mut state = poe1_state()?;
    let snapshot = state.node_power_snapshot()?;
    let old = snapshot.compute(&life(None), &CancelToken::new())?;
    state.toggle_passive_node(2, 0)?;

    state.store_node_power(&snapshot, &old)?;
    assert!(!is_cached(&mut state)?);

    let fresh = state.compute_node_power(&life(None))?;
    assert_ne!(old, fresh);
    state.store_node_power(&snapshot, &old)?;
    assert_eq!(state.cached_node_power(&life(None))?, Some(fresh));
    Ok(())
}

#[test]
fn results_for_replaced_game_data_are_not_cached() -> TestResult {
    let mut state = poe1_state()?;
    let snapshot = state.node_power_snapshot()?;
    state.load_game_data(poe1_data()?);

    // The result was in flight while the game data changed.
    let old = snapshot.compute(&life(None), &CancelToken::new())?;
    state.store_node_power(&snapshot, &old)?;
    assert!(!is_cached(&mut state)?);
    Ok(())
}
