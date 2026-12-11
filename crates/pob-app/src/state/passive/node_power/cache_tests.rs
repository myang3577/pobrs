use pob_core::Game;

use super::super::PassiveAttribute;
use super::super::tests::TestResult;
use super::NodePowerCache;
use super::tests::{POE1_XML, poe1_bundle, poe1_state};
use super::types::{NodePowerCacheKey, PowerSlots};
use crate::state::EVAL_CACHE_CAPACITY;
use crate::{AppError, AppState, NodePowerResult, PowerStat, SetKind};

#[test]
fn power_cache_serves_every_stat_after_one_computation() -> TestResult {
    let mut state = poe1_state()?;
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, None);

    let life = state.compute_node_power(PowerStat::Life, 0)?;

    let snapshot = state.node_power_snapshot()?;
    for stat in PowerStat::ALL {
        assert_eq!(
            state.cached_node_power(stat, 0)?,
            Some(snapshot.compute(stat, 0)?),
            "{stat:?}"
        );
    }
    assert_eq!(state.compute_node_power(PowerStat::Life, 0)?, life);
    assert!(state.cached_node_power(PowerStat::Life, 1).is_err());
    Ok(())
}

/// Edit of a test build.
type BuildChange = fn(&mut AppState) -> Result<(), AppError>;

fn is_cached(state: &mut AppState) -> Result<bool, AppError> {
    Ok(state.cached_node_power(PowerStat::Life, 0)?.is_some())
}

/// Fills the cache, runs `change`, and returns whether the cache still has the result.
fn cached_after(state: &mut AppState, change: BuildChange) -> Result<bool, AppError> {
    state.compute_node_power(PowerStat::Life, 0)?;
    change(state)?;
    is_cached(state)
}

#[test]
fn every_build_change_invalidates_the_power_cache() -> TestResult {
    let mut state = poe1_state()?;
    let changes: [BuildChange; 9] = [
        |s| s.toggle_passive_node(2, 0).map(drop),
        |s| s.set_config_bool("conditionFullLife".to_owned(), true),
        |s| s.add_skill_group(None, None),
        |s| s.create_set(SetKind::TreeSpec, None, true).map(drop),
        |s| s.undo(),
        |s| s.redo(),
        |s| {
            poe1_bundle()
                .map(|bundle| s.load_bundle(bundle))
                .map_err(|e| AppError::InvalidInput(e.to_string()))
        },
        |s| s.new_build(Game::Poe1),
        |s| s.import_build(POE1_XML).map(drop),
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
    state.compute_node_power(PowerStat::Life, 0)?;

    assert!(state.toggle_passive_node(99, 0).is_err());
    state.set_config_bool("conditionFullLife".to_owned(), true)?;
    state.switch_game(Game::Poe2);
    state.switch_game(Game::Poe1);
    state.mark_saved("saved");
    let snapshot = state.save_snapshot()?;
    assert!(state.mark_saved_snapshot("saved", &snapshot));
    state.forget_saved(crate::SavedKind::Build, "saved");

    assert!(is_cached(&mut state)?);
    Ok(())
}

#[test]
fn stale_power_batches_are_not_cached() -> TestResult {
    let mut state = poe1_state()?;
    let old_batch = state
        .node_power_snapshot()?
        .compute_batch(PowerStat::Life, 0)?;
    state.toggle_passive_node(2, 0)?;

    state.store_node_power(&old_batch);
    assert!(!is_cached(&mut state)?);

    let fresh = state.compute_node_power(PowerStat::Life, 0)?;
    assert_ne!(old_batch.result(PowerStat::Life), Some(&fresh));
    state.store_node_power(&old_batch);
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, Some(fresh));
    assert_eq!(
        state
            .node_power_cache
            .get(&old_batch.key, PowerStat::Life.index()),
        None
    );
    Ok(())
}

/// Cache key that no real build state has.
fn cache_key(revision: u64) -> NodePowerCacheKey {
    NodePowerCacheKey {
        build_generation: u64::MAX,
        revision,
        tree_version: "test".to_owned(),
        weapon_set: 0,
        attribute: PassiveAttribute::Strength,
    }
}

fn slots_with(stat: PowerStat) -> PowerSlots {
    let mut slots = PowerSlots::default();
    slots[stat.index()] = Some(NodePowerResult {
        stat,
        baseline_value: 0.0,
        entries: Vec::new(),
        max_abs_delta: 0.0,
    });
    slots
}

/// Whether the cache has the result of `stat` for the key of `revision`.
fn has(cache: &mut NodePowerCache, revision: u64, stat: PowerStat) -> bool {
    cache.get(&cache_key(revision), stat.index()).is_some()
}

/// Full cache of `Life` buckets with revisions `0..capacity`, oldest first, and the capacity.
fn full_cache() -> Result<(NodePowerCache, u64), std::num::TryFromIntError> {
    let capacity = u64::try_from(EVAL_CACHE_CAPACITY)?;
    let mut cache = NodePowerCache::new();
    for revision in 0..capacity {
        cache.put(cache_key(revision), &slots_with(PowerStat::Life));
    }
    Ok((cache, capacity))
}

#[test]
fn power_cache_keeps_the_most_recently_used_buckets() -> TestResult {
    let (mut cache, capacity) = full_cache()?;
    // Reading bucket 0 makes bucket 1 the least recently used.
    assert!(has(&mut cache, 0, PowerStat::Life));
    cache.put(cache_key(capacity), &slots_with(PowerStat::Life));

    assert!(!has(&mut cache, 1, PowerStat::Life));
    for revision in (0..=capacity).filter(|&revision| revision != 1) {
        assert!(has(&mut cache, revision, PowerStat::Life));
    }

    // A second store of a key adds its stats to the bucket.
    assert!(!has(&mut cache, 0, PowerStat::Dps));
    cache.put(cache_key(0), &slots_with(PowerStat::Dps));
    assert!(has(&mut cache, 0, PowerStat::Dps));
    assert!(has(&mut cache, 0, PowerStat::Life));
    Ok(())
}

#[test]
fn power_batches_of_a_replaced_bundle_are_not_cached() -> TestResult {
    let mut state = poe1_state()?;
    let snapshot = state.node_power_snapshot()?;
    state.load_bundle(poe1_bundle()?);

    // The batch was in flight while the bundle changed.
    let old_batch = snapshot.compute_batch(PowerStat::Life, 0)?;
    state.store_node_power(&old_batch);
    assert!(!is_cached(&mut state)?);

    let fresh = state.compute_node_power(PowerStat::Life, 0)?;
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, Some(fresh));
    Ok(())
}

#[test]
fn finite_baseline_adds_every_stat_to_a_missing_baseline_bucket() -> TestResult {
    let mut state = poe1_state()?;
    // The test build has no skill, so it has no `TotalDPS`.
    let dps = state.compute_node_power(PowerStat::Dps, 0)?;
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, None);
    // Older buckets make the build bucket the least recently used.
    let others = u64::try_from(EVAL_CACHE_CAPACITY - 1)?;
    for revision in 0..others {
        state
            .node_power_cache
            .put(cache_key(revision), &slots_with(PowerStat::Life));
    }

    let life = state.compute_node_power(PowerStat::Life, 0)?;
    // The merge made the build bucket the most recently used, so a new bucket evicts another.
    state
        .node_power_cache
        .put(cache_key(others), &slots_with(PowerStat::Life));

    assert!(!has(&mut state.node_power_cache, 0, PowerStat::Life));
    assert_eq!(state.cached_node_power(PowerStat::Dps, 0)?, Some(dps));
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, Some(life));
    let snapshot = state.node_power_snapshot()?;
    for stat in [PowerStat::Es, PowerStat::Ehp] {
        assert_eq!(
            state.cached_node_power(stat, 0)?,
            Some(snapshot.compute(stat, 0)?),
            "{stat:?}"
        );
    }
    Ok(())
}

#[test]
fn merging_into_the_least_recently_used_bucket_makes_it_the_most_recent() -> TestResult {
    let (mut cache, capacity) = full_cache()?;

    // Bucket 0 is the least recently used. The merge keeps every bucket.
    cache.put(cache_key(0), &slots_with(PowerStat::Dps));
    // So the new bucket evicts bucket 1, not bucket 0.
    cache.put(cache_key(capacity), &slots_with(PowerStat::Life));

    assert!(!has(&mut cache, 1, PowerStat::Life));
    assert!(has(&mut cache, 0, PowerStat::Dps));
    for revision in (0..=capacity).filter(|&revision| revision != 1) {
        assert!(has(&mut cache, revision, PowerStat::Life));
    }
    Ok(())
}
