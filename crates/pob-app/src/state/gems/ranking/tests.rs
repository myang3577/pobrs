use pob_core::Game;
use serde_json::{Value, json};

use super::super::edits_tests::{active_gem, eval_stat, skill_xml, spell_skill, support_skill};
use super::MAX_GEM_WORKERS;
use crate::state::EVAL_CACHE_CAPACITY;
use crate::tests::bundle;
use crate::{AppError, AppState, GameBundle, GemPick, GemRankStat, GemRankingResult};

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

pub(super) fn ranking_bundle() -> Result<GameBundle, Failure> {
    ranking_bundle_with(|_, _| {})
}

/// The ranking bundle after `change` changes its gems and its skills.
pub(super) fn ranking_bundle_with(
    change: impl FnOnce(&mut Vec<Value>, &mut Vec<Value>),
) -> Result<GameBundle, Failure> {
    let mut game_bundle = bundle(Game::Poe1)?;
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
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    Ok(game_bundle)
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

fn ranking_state(extra: &[&str]) -> Result<AppState, Failure> {
    let mut state = AppState::new();
    state.load_bundle(ranking_bundle()?);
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

pub(super) fn rank(
    state: &AppState,
    group: usize,
    stat: GemRankStat,
) -> Result<GemRankingResult, Failure> {
    Ok(state
        .gem_ranking_snapshot(group, None, None)?
        .compute(stat)?)
}

#[test]
fn ranks_compatible_supports_by_descending_delta_then_name() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    let doc_before = state.active_build().cloned();

    let result = rank(&state, 0, GemRankStat::CombinedDps)?;

    assert_eq!(result.group_index, 0);
    assert_eq!(result.stat, GemRankStat::CombinedDps);
    assert!((result.baseline_value - 100.0).abs() < 1e-9);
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
    assert_eq!(
        (top.gem_id.as_str(), top.skill_id.as_str()),
        ("Gems/Controlled", "Controlled")
    );
    assert_eq!((top.level, top.quality, top.color.as_str()), (5, 0, "none"));
    assert!((top.delta - 50.0).abs() < 1e-9);
    assert!((top.relative_delta - 0.5).abs() < 1e-9);
    assert!(result.entries[5].delta < 0.0);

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
                    skill_id: Some(&entry.skill_id),
                },
                Some(entry.level),
                Some(entry.quality),
            )?;
            let key = stat.output_keys().first().ok_or("no output key")?;
            let actual = eval_stat(&added, key)? - eval_stat(&state, key)?;
            assert!(
                (entry.delta - actual).abs() < 1e-6,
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
    assert!((result.baseline_value - 120.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_gem_of_another_group_ranks_by_its_effect_on_the_main_skill() -> Result<(), Failure> {
    let state = zeal_state()?;
    for group in [0, 1] {
        let result = rank(&state, group, GemRankStat::CombinedDps)?;
        assert!((result.baseline_value - 100.0).abs() < 1e-9, "{group}");
        let delta = |name: &str| {
            let mut entries = result.entries.iter();
            entries.find(|entry| entry.name == name).map(|e| e.delta)
        };
        let zeal = delta("Zeal").ok_or("Zeal is not ranked")?;
        assert!((zeal - 25.0).abs() < 1e-9, "{group}: {zeal}");
        // A support of the other group does not change the main skill.
        let support = delta("Added Fire").ok_or("Added Fire is not ranked")?;
        let expected = if group == 0 { 20.0 } else { 0.0 };
        assert!((support - expected).abs() < 1e-9, "{group}: {support}");
    }
    Ok(())
}

#[test]
fn overrides_set_the_level_and_quality_of_every_candidate() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    let result = state
        .gem_ranking_snapshot(0, Some(2), Some(20))?
        .compute(GemRankStat::HitDps)?;
    assert!(
        result
            .entries
            .iter()
            .all(|entry| (entry.level, entry.quality) == (2, 20))
    );
    Ok(())
}

#[test]
fn invalid_requests_are_rejected() -> Result<(), Failure> {
    assert!(matches!(
        AppState::new().gem_ranking_snapshot(0, None, None),
        Err(AppError::NoActiveBuild)
    ));
    let state = ranking_state(&[])?;
    for (group, level, quality) in [(2, None, None), (0, Some(0), None), (0, Some(41), None)] {
        assert!(state.gem_ranking_snapshot(group, level, quality).is_err());
    }
    assert!(state.gem_ranking_snapshot(0, None, Some(31)).is_err());
    assert!(state.gem_ranking_snapshot(0, Some(40), Some(30)).is_ok());
    let mut unloaded = AppState::new();
    unloaded.import_build(&skill_xml("", true))?;
    assert!(matches!(
        unloaded.gem_ranking_snapshot(0, None, None),
        Err(AppError::BundleNotLoaded(Game::Poe1))
    ));
    Ok(())
}

#[test]
fn rankings_do_not_depend_on_the_thread_count() -> Result<(), Failure> {
    let snapshot = ranking_state(&[])?.gem_ranking_snapshot(0, None, None)?;
    assert_eq!(snapshot.candidate_count(), 6);
    let single = snapshot.compute_batch_on(GemRankStat::CombinedDps, 1)?;
    for workers in [2, 4, MAX_GEM_WORKERS] {
        let parallel = snapshot.compute_batch_on(GemRankStat::CombinedDps, workers)?;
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
    assert_eq!(state.cached_gem_ranking(0, stat, None, None)?, None);

    let combined = state.rank_gems(0, stat, None, None)?;

    let snapshot = state.gem_ranking_snapshot(0, None, None)?;
    for each in [
        GemRankStat::HitDps,
        GemRankStat::Ehp,
        GemRankStat::MaxHit,
        GemRankStat::FullDps,
    ] {
        assert_eq!(
            state.cached_gem_ranking(0, each, None, None)?,
            Some(snapshot.compute(each)?),
            "{each:?}"
        );
    }
    assert_eq!(state.rank_gems(0, stat, None, None)?, combined);
    // Another group or quality is another key.
    assert_eq!(state.cached_gem_ranking(1, stat, None, None)?, None);
    assert_eq!(state.cached_gem_ranking(0, stat, None, Some(1))?, None);
    Ok(())
}

#[test]
fn a_missing_baseline_caches_only_the_requested_stat() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    // The monsters of the test constants deal no damage, so the build has no finite `TotalEHP`.
    let ehp = state.rank_gems(0, GemRankStat::Ehp, None, None)?;
    assert_eq!(ehp.entries, []);
    assert_eq!(ehp.baseline_value, 0.0);
    let cached = |state: &mut AppState, stat| state.cached_gem_ranking(0, stat, None, None);
    assert_eq!(cached(&mut state, GemRankStat::Ehp)?, Some(ehp));
    assert_eq!(cached(&mut state, GemRankStat::HitDps)?, None);

    let hit = state.rank_gems(0, GemRankStat::HitDps, None, None)?;
    assert_ne!(hit.entries, []);
    assert!(cached(&mut state, GemRankStat::Ehp)?.is_some());
    Ok(())
}

/// Edit of a test build.
type BuildChange = fn(&mut AppState) -> Result<(), AppError>;

#[test]
fn every_build_change_invalidates_the_ranking_cache() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let changes: [BuildChange; 7] = [
        |s| s.add_gem(0, &GemPick::named("Controlled"), Some(1), Some(0)),
        |s| s.set_config_bool("conditionFullLife".to_owned(), true),
        |s| s.undo(),
        |s| s.redo(),
        |s| {
            ranking_bundle()
                .map(|bundle| s.load_bundle(bundle))
                .map_err(|e| AppError::InvalidInput(e.to_string()))
        },
        |s| s.import_build(&ranking_xml(&[])).map(drop),
        |s| s.new_build(Game::Poe1),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        state.rank_gems(0, GemRankStat::HitDps, None, None)?;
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
    let snapshot = state.gem_ranking_snapshot(0, None, None)?;
    state.add_gem(0, &GemPick::named("Controlled"), Some(1), Some(0))?;

    // The batch was in flight while the build changed.
    let old_batch = snapshot.compute_batch(stat)?;
    state.store_gem_ranking(&old_batch);
    assert_eq!(state.cached_gem_ranking(0, stat, None, None)?, None);

    let fresh = state.rank_gems(0, stat, None, None)?;
    assert_ne!(old_batch.result(stat), Some(&fresh));
    state.store_gem_ranking(&old_batch);
    assert_eq!(state.cached_gem_ranking(0, stat, None, None)?, Some(fresh));
    Ok(())
}

#[test]
fn the_least_recently_used_ranking_is_evicted() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let stat = GemRankStat::HitDps;
    let qualities: Vec<u32> = (0..=u32::try_from(EVAL_CACHE_CAPACITY)?).collect();
    for &quality in &qualities[..EVAL_CACHE_CAPACITY] {
        state.rank_gems(0, stat, None, Some(quality))?;
    }
    // Reading quality 0 makes quality 1 the least recently used.
    assert!(state.cached_gem_ranking(0, stat, None, Some(0))?.is_some());
    state.rank_gems(0, stat, None, qualities.last().copied())?;

    assert_eq!(state.cached_gem_ranking(0, stat, None, Some(1))?, None);
    for quality in qualities.into_iter().filter(|&quality| quality != 1) {
        let cached = state.cached_gem_ranking(0, stat, None, Some(quality))?;
        assert!(cached.is_some(), "quality {quality}");
    }
    Ok(())
}

#[test]
fn ranks_and_caches_supports_for_poe2_legacy_groups() -> Result<(), Failure> {
    let mut game_bundle = bundle(Game::Poe2)?;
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
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    let mut state = AppState::new();
    state.load_bundle(game_bundle);
    let spark = gem_xml("Spark");
    let xml = format!(
        r#"<PathOfBuilding2><Build level="30" className="Sorceress" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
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
    let plain = state.rank_gems(0, stat, None, None)?;
    assert_eq!(names(&plain), ["Concentrated", "ProjectilePower"]);
    assert_eq!((plain.entries[0].level, plain.entries[1].level), (40, 3));
    assert!((plain.entries[1].delta - 22.0).abs() < 1e-9);
    assert!(
        state
            .cached_gem_ranking(0, GemRankStat::HitDps, None, None)?
            .is_some()
    );
    Ok(())
}

/// A main `Firebolt` group and a `BigBolt` group, and the active gem `Zeal`, which adds 25 percent
/// more damage to all skills. The gem `Controlled` is hidden.
fn zeal_state() -> Result<AppState, Failure> {
    let buff = json!([{"name": "Damage", "mod_type": "MORE", "value": 25, "flags": 0,
        "keyword_flags": 0, "tags": [{"type": "GlobalEffect", "effectType": "Buff"}]}]);
    let game_bundle = ranking_bundle_with(|gems, skills| {
        for gem in gems.iter_mut().filter(|gem| gem["name"] == "Controlled") {
            gem["listing"] = json!("hidden");
        }
        gems.push(active_gem("Zeal", "Zeal"));
        skills.push(spell_skill("Zeal", 0.0, &["Buff"], &buff));
    })?;
    let mut state = AppState::new();
    state.load_bundle(game_bundle);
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
