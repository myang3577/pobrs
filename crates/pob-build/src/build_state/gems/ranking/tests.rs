use pob_core::Game;
use serde_json::{Value, json};

use super::super::edits_tests::{active_gem, eval_stat, skill_xml, spell_skill, support_skill};
use super::MAX_GEM_WORKERS;
use crate::build_state::edit::active_skill_set_ref;
use crate::build_state::eval_cache::EVAL_CACHE_CAPACITY;
use crate::tests::game_data;
use crate::{
    BuildError, BuildState, CancelToken, GameData, GemPick, GemRankStat, GemRankingResult,
};

type Failure = Box<dyn std::error::Error>;

/// Support with `more` percent more damage for skills of type `require`.
fn more_damage_support(id: &str, require: &str, more: f64) -> Value {
    let mut skill = support_skill(id, require);
    let more_damage = json!({"name": "Damage", "mod_type": "MORE", "value": null, "flags": 0,
                             "keyword_flags": 0, "tags": []});
    let stat_set = &mut skill["stat_sets"][0];
    stat_set["stat_keys"] = json!(["support_more_damage"]);
    stat_set["levels"] = json!([{"stat_interpolation": [], "level": 1, "values": [more]}]);
    stat_set["stat_map"] = json!({"support_more_damage": {"groups": [], "mods": [more_damage]}});
    skill
}

/// Support gems of the test data: `(name, require, more damage)`.
const SUPPORTS: [(&str, &str, f64); 7] = [
    ("Controlled", "Spell", 50.0),
    ("Added Fire", "Spell", 20.0),
    ("Awakened Added Fire", "Spell", 30.0),
    ("Equal Beta", "Spell", 10.0),
    ("Equal Alpha", "Spell", 10.0),
    ("Weaken", "Spell", -10.0),
    ("Melee", "Attack", 40.0),
];

pub(super) fn ranking_data() -> Result<GameData, Failure> {
    ranking_data_with(|_, _| {})
}

/// Game data with gems and skills modified by `change`.
pub(super) fn ranking_data_with(
    change: impl FnOnce(&mut Vec<Value>, &mut Vec<Value>),
) -> Result<GameData, Failure> {
    let mut game_data = game_data(Game::Poe1)?;
    let mut gems = vec![
        active_gem("Firebolt", "Firebolt"),
        active_gem("BigBolt", "BigBolt"),
    ];
    let empty = json!([]);
    let mut skills = vec![
        spell_skill("Firebolt", 100.0, &[], &empty),
        spell_skill("BigBolt", 250.0, &[], &empty),
    ];
    for (name, require, more) in SUPPORTS {
        let id = name.replace(' ', "");
        let mut gem = active_gem(name, &id);
        gem["is_support"] = json!(true);
        gem["natural_max_level"] = json!(5);
        gems.push(gem);
        skills.push(more_damage_support(&id, require, more));
    }
    if let Some(awakened) = skills.iter_mut().find(|s| s["id"] == "AwakenedAddedFire") {
        awakened["plus_version_of"] = json!("AddedFire");
    }
    change(&mut gems, &mut skills);
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    Ok(game_data)
}

pub(super) fn gem_xml(name: &str) -> String {
    let id = name.replace(' ', "");
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{id}\" level=\"1\" quality=\"0\" enabled=\"true\" \
         count=\"1\"/>"
    )
}

/// Build with a main `Firebolt` group (and `extra` gems), then a disabled `BigBolt` group that
/// is not in the full DPS.
fn ranking_xml(extra: &[&str]) -> String {
    let first: String = ["Firebolt"]
        .iter()
        .chain(extra)
        .map(|n| gem_xml(n))
        .collect();
    let groups = format!(
        "<Skill enabled=\"true\" includeInFullDPS=\"true\">{first}</Skill>\
         <Skill enabled=\"false\" includeInFullDPS=\"false\">{}</Skill>",
        gem_xml("BigBolt")
    );
    skill_xml(&groups, true)
}

pub(super) fn ranking_state(extra: &[&str]) -> Result<BuildState, Failure> {
    let mut state = BuildState::new();
    state.load_game_data(ranking_data()?);
    state.import_build(&ranking_xml(extra))?;
    Ok(state)
}

fn names(result: &GemRankingResult) -> Vec<&str> {
    result
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

/// The gem slot after the last gem of `group`.
fn new_slot(state: &BuildState, group: usize) -> Result<usize, Failure> {
    let doc = state.active_build().ok_or("no build")?;
    let set = active_skill_set_ref(doc).ok_or("no skill set")?;
    Ok(set.groups.get(group).map_or(0, |group| group.gems.len()))
}

/// The ranking of the gem slot after the last gem of `group`.
pub(super) fn rank(
    state: &BuildState,
    group: usize,
    stat: GemRankStat,
) -> Result<GemRankingResult, Failure> {
    let slot = new_slot(state, group)?;
    Ok(state
        .gem_ranking_snapshot(group, slot)?
        .compute(stat, &CancelToken::new())?)
}

fn delta(result: &GemRankingResult, name: &str) -> Option<f64> {
    let mut entries = result.entries.iter();
    entries.find(|entry| entry.name == name)?.delta
}

fn percent(result: &GemRankingResult, name: &str) -> Option<f64> {
    let mut entries = result.entries.iter();
    entries.find(|entry| entry.name == name)?.percent
}

#[test]
fn ranks_compatible_supports_by_descending_delta_then_name() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    let doc_before = state.active_build().cloned();

    let result = rank(&state, 0, GemRankStat::CombinedDps)?;

    assert_eq!((result.group_index, result.gem_index), (0, 1));
    assert_eq!(result.stat, GemRankStat::CombinedDps);
    assert_eq!(
        names(&result),
        [
            "Controlled",
            "Awakened Added Fire",
            "Added Fire",
            "Equal Alpha",
            "Equal Beta",
            "Weaken"
        ],
        "Melee is not compatible"
    );
    let top = &result.entries[0];
    assert_eq!(top.gem_id, "Gems/Controlled");
    assert!(top.is_support);
    assert!((top.delta.ok_or("no delta")? - 50.0).abs() < 1e-9);
    assert!(result.entries[5].delta.is_some_and(|delta| delta < 0.0));

    assert_eq!(state.active_build().cloned(), doc_before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn ranked_deltas_match_adding_the_gem() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    for stat in [GemRankStat::CombinedDps, GemRankStat::FullDps] {
        let result = rank(&state, 0, stat)?;
        for entry in result.entries.iter().take(3) {
            let mut added = ranking_state(&[])?;
            added.add_gem(
                0,
                &GemPick {
                    name: &entry.name,
                    gem_id: Some(&entry.gem_id),
                    skill_id: None,
                },
            )?;
            let key = stat.output_keys().first().ok_or("no output key")?;
            let actual = eval_stat(&added, key)? - eval_stat(&state, key)?;
            assert!(
                (entry.delta.ok_or("no delta")? - actual).abs() < 1e-6,
                "{stat:?} {}",
                entry.name
            );
        }
    }
    Ok(())
}

#[test]
fn socketed_supports_and_their_awakened_versions_are_not_ranked() -> Result<(), Failure> {
    let state = ranking_state(&["Added Fire"])?;
    let result = rank(&state, 0, GemRankStat::HitDps)?;
    assert_eq!(
        names(&result),
        ["Controlled", "Equal Alpha", "Equal Beta", "Weaken"]
    );
    Ok(())
}

#[test]
fn an_active_gem_ranks_by_the_main_skill_and_a_support_by_the_skill_of_its_group()
-> Result<(), Failure> {
    let state = zeal_state()?;
    // Firebolt of the first group is the main skill and deals 100. BigBolt deals 250.
    for (group, expected) in [(0, 20.0), (1, 50.0)] {
        let result = rank(&state, group, GemRankStat::CombinedDps)?;
        let zeal = delta(&result, "Zeal").ok_or("Zeal is not ranked")?;
        assert!((zeal - 25.0).abs() < 1e-9, "{group}: {zeal}");
        let support = delta(&result, "Added Fire").ok_or("Added Fire is not ranked")?;
        assert!((support - expected).abs() < 1e-9, "{group}: {support}");
        let percent = percent(&result, "Added Fire").ok_or("Added Fire has no percent")?;
        assert!((percent - 20.0).abs() < 1e-9, "{group}: {percent}");
    }
    Ok(())
}

#[test]
fn a_slot_with_a_gem_ranks_the_gems_that_replace_it() -> Result<(), Failure> {
    let state = ranking_state(&["Added Fire"])?;
    let result = state
        .gem_ranking_snapshot(0, 1)?
        .compute(GemRankStat::HitDps, &CancelToken::new())?;
    assert_eq!(result.gem_index, 1);
    // Firebolt deals 120 with Added Fire: 150 with Controlled and 110 with Equal Alpha instead.
    let controlled = delta(&result, "Controlled").ok_or("Controlled is not ranked")?;
    assert!((controlled - 30.0).abs() < 1e-9, "{controlled}");
    let alpha = delta(&result, "Equal Alpha").ok_or("Equal Alpha is not ranked")?;
    assert!((alpha + 10.0).abs() < 1e-9, "{alpha}");
    let percent = percent(&result, "Controlled").ok_or("Controlled has no percent")?;
    assert!((percent - 25.0).abs() < 1e-9, "{percent}");
    // The gem of the slot ranks with the others and changes nothing.
    assert_eq!(delta(&result, "Added Fire"), Some(0.0));
    assert!(delta(&result, "Awakened Added Fire").is_some());
    assert_eq!(
        state.active_build().cloned(),
        ranking_state(&["Added Fire"])?.active_build().cloned()
    );
    Ok(())
}

#[test]
fn invalid_requests_are_rejected() -> Result<(), Failure> {
    assert!(matches!(
        BuildState::new().gem_ranking_snapshot(0, 0),
        Err(BuildError::NoActiveBuild)
    ));
    let state = ranking_state(&[])?;
    for (group, slot) in [(2, 0), (0, 2)] {
        assert!(state.gem_ranking_snapshot(group, slot).is_err());
    }
    assert!(state.gem_ranking_snapshot(0, 1).is_ok());
    let mut unloaded = BuildState::new();
    unloaded.import_build(&skill_xml("", true))?;
    assert!(matches!(
        unloaded.gem_ranking_snapshot(0, 0),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    Ok(())
}

#[test]
fn rankings_do_not_depend_on_the_thread_count() -> Result<(), Failure> {
    let snapshot = ranking_state(&[])?.gem_ranking_snapshot(0, 1)?;
    assert_eq!(snapshot.candidate_count(), 6);
    let single = snapshot.compute_batch_on(GemRankStat::CombinedDps, 1, &CancelToken::new())?;
    for workers in [2, 4, MAX_GEM_WORKERS] {
        let parallel =
            snapshot.compute_batch_on(GemRankStat::CombinedDps, workers, &CancelToken::new())?;
        for stat in GemRankStat::ALL {
            assert_eq!(
                parallel.result(stat),
                single.result(stat),
                "{workers} {stat:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn one_computation_caches_every_stat() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let stat = GemRankStat::CombinedDps;
    assert_eq!(state.cached_gem_ranking(0, 1, stat)?, None);

    let combined = state.rank_gems(0, 1, stat, &CancelToken::new())?;

    let snapshot = state.gem_ranking_snapshot(0, 1)?;
    for each in [
        GemRankStat::HitDps,
        GemRankStat::Ehp,
        GemRankStat::MaxHit,
        GemRankStat::FullDps,
    ] {
        assert_eq!(
            state.cached_gem_ranking(0, 1, each)?,
            Some(snapshot.compute(each, &CancelToken::new())?),
            "{each:?}"
        );
    }
    assert_eq!(state.rank_gems(0, 1, stat, &CancelToken::new())?, combined);
    // Another group or gem slot is another key.
    assert_eq!(state.cached_gem_ranking(1, 1, stat)?, None);
    assert_eq!(state.cached_gem_ranking(0, 0, stat)?, None);
    Ok(())
}

#[test]
fn a_missing_baseline_caches_only_the_requested_stat() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    // The monsters of the test constants deal no damage, so the build has no finite `TotalEHP`.
    let ehp = state.rank_gems(0, 1, GemRankStat::Ehp, &CancelToken::new())?;
    // The gems still list, without a delta.
    assert_eq!(names(&ehp).len(), 6);
    assert!(ehp.entries.iter().all(|entry| entry.delta.is_none()));
    let cached = |state: &mut BuildState, stat| state.cached_gem_ranking(0, 1, stat);
    assert_eq!(cached(&mut state, GemRankStat::Ehp)?, Some(ehp));
    assert_eq!(cached(&mut state, GemRankStat::HitDps)?, None);

    let hit = state.rank_gems(0, 1, GemRankStat::HitDps, &CancelToken::new())?;
    assert!(hit.entries.iter().all(|entry| entry.delta.is_some()));
    assert!(cached(&mut state, GemRankStat::Ehp)?.is_some());
    Ok(())
}

/// Edit of a test build.
type BuildChange = fn(&mut BuildState) -> Result<(), BuildError>;

#[test]
fn every_build_change_invalidates_the_ranking_cache() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let changes: [BuildChange; 7] = [
        |s| s.add_gem(0, &GemPick::named("Controlled")),
        |s| s.set_config_bool("conditionFullLife".to_owned(), true),
        |s| s.undo(),
        |s| s.redo(),
        |s| {
            ranking_data()
                .map(|game_data| s.load_game_data(game_data))
                .map_err(|e| BuildError::InvalidInput(e.to_string()))
        },
        |s| s.import_build(&ranking_xml(&[])).map(drop),
        |s| s.new_build(Game::Poe1),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        state.rank_gems(0, 1, GemRankStat::HitDps, &CancelToken::new())?;
        assert_eq!(state.gem_ranking_cache.entries.len(), 1);
        change(&mut state)?;
        assert!(state.gem_ranking_cache.entries.is_empty(), "change {index}");
    }
    Ok(())
}

#[test]
fn stale_ranking_batches_are_not_cached() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let stat = GemRankStat::CombinedDps;
    let snapshot = state.gem_ranking_snapshot(0, 1)?;
    state.add_gem(0, &GemPick::named("Controlled"))?;

    // The batch was in flight while the build changed.
    let old_batch = snapshot.compute_batch(stat, &CancelToken::new())?;
    state.store_gem_ranking(&old_batch);
    assert_eq!(state.cached_gem_ranking(0, 1, stat)?, None);

    let fresh = state.rank_gems(0, 1, stat, &CancelToken::new())?;
    assert_ne!(old_batch.result(stat), Some(&fresh));
    state.store_gem_ranking(&old_batch);
    assert_eq!(state.cached_gem_ranking(0, 1, stat)?, Some(fresh));
    Ok(())
}

#[test]
fn the_least_recently_used_ranking_is_evicted() -> Result<(), Failure> {
    // Firebolt and `EVAL_CACHE_CAPACITY` attack supports give one more slot than the cache holds.
    let mut state = ranking_state(&["Melee"; EVAL_CACHE_CAPACITY])?;
    let stat = GemRankStat::HitDps;
    let slots: Vec<usize> = (0..=EVAL_CACHE_CAPACITY).collect();
    for &slot in &slots[..EVAL_CACHE_CAPACITY] {
        state.rank_gems(0, slot, stat, &CancelToken::new())?;
    }
    // Reading slot 0 makes slot 1 the least recently used.
    assert!(state.cached_gem_ranking(0, 0, stat)?.is_some());
    state.rank_gems(0, EVAL_CACHE_CAPACITY, stat, &CancelToken::new())?;

    assert_eq!(state.cached_gem_ranking(0, 1, stat)?, None);
    for slot in slots.into_iter().filter(|&slot| slot != 1) {
        let cached = state.cached_gem_ranking(0, slot, stat)?;
        assert!(cached.is_some(), "slot {slot}");
    }
    Ok(())
}

#[test]
fn ranks_and_caches_supports_for_poe2_legacy_groups() -> Result<(), Failure> {
    let mut game_data = game_data(Game::Poe2)?;
    let mut spark = spell_skill("Spark", 100.0, &[], &json!([]));
    let skill_data = |key: &str| {
        json!({"groups": [], "mods": [{"name": "SkillData", "mod_type": "LIST",
               "value": {"key": key}, "flags": 0, "keyword_flags": 0, "tags": []}]})
    };
    spark["stat_sets"][0]["stat_map"] = json!({
        "spell_minimum_base_fire_damage": skill_data("FireMin"),
        "spell_maximum_base_fire_damage": skill_data("FireMax"),
    });
    spark["origin"] = json!("item");
    let mut gems = vec![active_gem("Spark", "Spark")];
    let mut skills = vec![spark];
    for (name, require, more, max_level, add) in [
        ("Concentrated", "Spell", 40.0, 50, None),
        ("Minor", "Spell", 10.0, 3, Some("Projectile")),
        ("Brute", "Attack", 50.0, 20, None),
        ("ProjectilePower", "Projectile", 20.0, 3, None),
    ] {
        let mut gem = active_gem(name, name);
        gem["is_support"] = json!(true);
        gem["natural_max_level"] = json!(max_level);
        gems.push(gem);
        let mut skill = more_damage_support(name, require, more);
        skill["add_skill_types"] = json!(add.as_slice());
        skills.push(skill);
    }
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    let spark = gem_xml("Spark");
    let xml = format!(
        r#"<PathOfBuilding2><Build level="30" className="Sorceress" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec treeVersion="0_5" classId="1" nodes="1"/></Tree>
        <Skills activeSkillSet="1"><SkillSet id="1">
        <Skill enabled="true" includeInFullDPS="true">{spark}{}
          <Gem nameSpec="ProjectilePower" skillId="ProjectilePower" enabled="false"/>
        </Skill>
        <Skill enabled="true" source="Item:1:Staff" slot="Weapon 1">{spark}</Skill>
        </SkillSet></Skills><Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Staff
Grants Skill: Level 1 Spark</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>
        <Config><Input name="enemyFireResist" number="0"/></Config></PathOfBuilding2>"#,
        gem_xml("Minor")
    );
    state.import_build(&xml)?;

    // The plain group adopts the group of the staff (`CalcSetup.lua:1960-1970`).
    let groups = &state.active_build().ok_or("no build")?.skill_sets[0].groups;
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].source.as_deref(), Some("Item:1:Staff"));
    let stat = GemRankStat::CombinedDps;
    let slot = new_slot(&state, 0)?;
    let plain = state.rank_gems(0, slot, stat, &CancelToken::new())?;
    assert_eq!(names(&plain), ["Concentrated", "ProjectilePower"]);
    assert!((plain.entries[1].delta.ok_or("no delta")? - 22.0).abs() < 1e-9);
    assert!(
        state
            .cached_gem_ranking(0, slot, GemRankStat::HitDps)?
            .is_some()
    );
    Ok(())
}

/// A main `Firebolt` group and a `BigBolt` group, and the active gem `Zeal`, which adds 25 percent
/// more damage to all skills. The gem `Controlled` is hidden.
fn zeal_state() -> Result<BuildState, Failure> {
    let buff = json!([{"name": "Damage", "mod_type": "MORE", "value": 25, "flags": 0,
        "keyword_flags": 0, "tags": [{"type": "GlobalEffect", "effectType": "Buff"}]}]);
    let game_data = ranking_data_with(|gems, skills| {
        for gem in gems.iter_mut().filter(|gem| gem["name"] == "Controlled") {
            gem["listing"] = json!("hidden");
        }
        gems.push(active_gem("Zeal", "Zeal"));
        skills.push(spell_skill("Zeal", 0.0, &["Buff"], &buff));
    })?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(&ranking_xml(&[]).replace("enabled=\"false\"", "enabled=\"true\""))?;
    Ok(state)
}

#[test]
fn active_gems_with_a_global_effect_rank_and_unlisted_gems_do_not() -> Result<(), Failure> {
    let result = rank(&zeal_state()?, 0, GemRankStat::CombinedDps)?;
    let zeal = result.entries.iter().find(|entry| entry.name == "Zeal");
    assert!(zeal.is_some_and(|entry| !entry.is_support));
    assert!(!names(&result).contains(&"Controlled"));
    assert!(!names(&result).contains(&"BigBolt"));
    Ok(())
}
