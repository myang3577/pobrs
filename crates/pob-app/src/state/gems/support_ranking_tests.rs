use pob_core::Game;
use serde_json::{Value, json};

use super::edits_tests::{active_gem, eval_stat, skill_xml, spell_skill};
use super::support_ranking::{MAX_SUPPORT_WORKERS, read_resolved, stat_deltas};
use crate::state::EVAL_CACHE_CAPACITY;
use crate::tests::bundle;
use crate::{
    AppError, AppState, GameBundle, GemPick, SupportRankStat, SupportRankingResult,
    UnifiedCalcOutput,
};

type Failure = Box<dyn std::error::Error>;

/// Support with `more` percent more damage for skills of type `require`.
fn support_skill(id: &str, require: &str, more: f64) -> Value {
    let mut skill = spell_skill(id, 0.0, &[], &json!([]));
    skill["is_support"] = json!(true);
    skill["skill_types"] = json!([]);
    skill["require_skill_types"] = json!([require]);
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

fn ranking_bundle() -> Result<GameBundle, Failure> {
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
        skills.push(support_skill(&id, require, more));
    }
    if let Some(awakened) = skills.iter_mut().find(|s| s["id"] == "AwakenedAddedFire") {
        awakened["plus_version_of"] = json!("AddedFire");
    }
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    Ok(game_bundle)
}

fn gem_xml(name: &str) -> String {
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

fn names(result: &SupportRankingResult) -> Vec<&str> {
    result
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

fn rank(
    state: &AppState,
    group: usize,
    stat: SupportRankStat,
) -> Result<SupportRankingResult, Failure> {
    Ok(state
        .support_ranking_snapshot(group, None, None)?
        .compute(stat)?)
}

#[test]
fn ranks_compatible_supports_by_descending_delta_then_name() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    let doc_before = state.active_build().cloned();

    let result = rank(&state, 0, SupportRankStat::CombinedDps)?;

    assert_eq!(result.group_index, 0);
    assert_eq!(result.stat, SupportRankStat::CombinedDps);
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
    for stat in [SupportRankStat::CombinedDps, SupportRankStat::FullDps] {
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
                entry.level,
                entry.quality,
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
    let result = rank(&state, 0, SupportRankStat::HitDps)?;
    assert_eq!(
        names(&result),
        ["Controlled", "Equal Alpha", "Equal Beta", "Weaken"]
    );
    assert!((result.baseline_value - 120.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_disabled_group_ranks_as_the_enabled_main_group() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    let result = rank(&state, 1, SupportRankStat::CombinedDps)?;
    assert!((result.baseline_value - 250.0).abs() < 1e-9);
    assert!((result.entries[0].delta - 125.0).abs() < 1e-9);
    // The group is not in the full DPS, so a support does not change it.
    let full = rank(&state, 1, SupportRankStat::FullDps)?;
    assert!(full.entries.iter().all(|entry| entry.delta.abs() < 1e-9));
    Ok(())
}

#[test]
fn overrides_set_the_level_and_quality_of_every_candidate() -> Result<(), Failure> {
    let state = ranking_state(&[])?;
    let result = state
        .support_ranking_snapshot(0, Some(2), Some(20))?
        .compute(SupportRankStat::HitDps)?;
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
        AppState::new().support_ranking_snapshot(0, None, None),
        Err(AppError::NoActiveBuild)
    ));
    let state = ranking_state(&[])?;
    for (group, level, quality) in [(2, None, None), (0, Some(0), None), (0, Some(41), None)] {
        assert!(
            state
                .support_ranking_snapshot(group, level, quality)
                .is_err()
        );
    }
    assert!(state.support_ranking_snapshot(0, None, Some(31)).is_err());
    assert!(
        state
            .support_ranking_snapshot(0, Some(40), Some(30))
            .is_ok()
    );
    let mut unloaded = AppState::new();
    unloaded.import_build(&skill_xml("", true))?;
    assert!(matches!(
        unloaded.support_ranking_snapshot(0, None, None),
        Err(AppError::BundleNotLoaded(Game::Poe1))
    ));
    Ok(())
}

#[test]
fn rankings_do_not_depend_on_the_thread_count() -> Result<(), Failure> {
    let snapshot = ranking_state(&[])?.support_ranking_snapshot(0, None, None)?;
    assert_eq!(snapshot.candidate_count(), 6);
    let single = snapshot.compute_batch_on(SupportRankStat::CombinedDps, 1)?;
    for workers in [2, 4, MAX_SUPPORT_WORKERS] {
        let parallel = snapshot.compute_batch_on(SupportRankStat::CombinedDps, workers)?;
        for stat in SupportRankStat::ALL {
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
fn stats_serialize_in_snake_case() -> Result<(), Failure> {
    let names: Vec<Value> = SupportRankStat::ALL
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()?;
    assert_eq!(
        names,
        ["combined_dps", "hit_dps", "full_dps", "ehp", "max_hit"].map(Value::from)
    );
    Ok(())
}

#[test]
fn one_computation_caches_every_stat() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let stat = SupportRankStat::CombinedDps;
    assert_eq!(state.cached_support_ranking(0, stat, None, None)?, None);

    let combined = state.rank_support_gems(0, stat, None, None)?;

    let snapshot = state.support_ranking_snapshot(0, None, None)?;
    for each in [
        SupportRankStat::HitDps,
        SupportRankStat::Ehp,
        SupportRankStat::MaxHit,
        SupportRankStat::FullDps,
    ] {
        assert_eq!(
            state.cached_support_ranking(0, each, None, None)?,
            Some(snapshot.compute(each)?),
            "{each:?}"
        );
    }
    assert_eq!(state.rank_support_gems(0, stat, None, None)?, combined);
    // Another group or quality is another key.
    assert_eq!(state.cached_support_ranking(1, stat, None, None)?, None);
    assert_eq!(state.cached_support_ranking(0, stat, None, Some(1))?, None);
    Ok(())
}

#[test]
fn a_missing_baseline_caches_only_the_requested_stat() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    // The monsters of the test constants deal no damage, so the build has no finite `TotalEHP`.
    let ehp = state.rank_support_gems(0, SupportRankStat::Ehp, None, None)?;
    assert_eq!(ehp.entries, []);
    assert_eq!(ehp.baseline_value, 0.0);
    let cached = |state: &mut AppState, stat| state.cached_support_ranking(0, stat, None, None);
    assert_eq!(cached(&mut state, SupportRankStat::Ehp)?, Some(ehp));
    assert_eq!(cached(&mut state, SupportRankStat::HitDps)?, None);

    let hit = state.rank_support_gems(0, SupportRankStat::HitDps, None, None)?;
    assert_ne!(hit.entries, []);
    assert!(cached(&mut state, SupportRankStat::Ehp)?.is_some());
    Ok(())
}

/// Edit of a test build.
type BuildChange = fn(&mut AppState) -> Result<(), AppError>;

#[test]
fn every_build_change_invalidates_the_ranking_cache() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let changes: [BuildChange; 7] = [
        |s| s.add_gem(0, &GemPick::named("Controlled"), 1, 0),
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
        state.rank_support_gems(0, SupportRankStat::HitDps, None, None)?;
        assert_eq!(state.support_ranking_cache.entries.len(), 1);
        change(&mut state)?;
        assert!(
            state.support_ranking_cache.entries.is_empty(),
            "change {index}"
        );
    }
    Ok(())
}

#[test]
fn stale_ranking_batches_are_not_cached() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let stat = SupportRankStat::CombinedDps;
    let snapshot = state.support_ranking_snapshot(0, None, None)?;
    state.add_gem(0, &GemPick::named("Controlled"), 1, 0)?;

    // The batch was in flight while the build changed.
    let old_batch = snapshot.compute_batch(stat)?;
    state.store_support_ranking(&old_batch);
    assert_eq!(state.cached_support_ranking(0, stat, None, None)?, None);

    let fresh = state.rank_support_gems(0, stat, None, None)?;
    assert_ne!(old_batch.result(stat), Some(&fresh));
    state.store_support_ranking(&old_batch);
    assert_eq!(
        state.cached_support_ranking(0, stat, None, None)?,
        Some(fresh)
    );
    Ok(())
}

#[test]
fn the_least_recently_used_ranking_is_evicted() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let stat = SupportRankStat::HitDps;
    let qualities: Vec<u32> = (0..=u32::try_from(EVAL_CACHE_CAPACITY)?).collect();
    for &quality in &qualities[..EVAL_CACHE_CAPACITY] {
        state.rank_support_gems(0, stat, None, Some(quality))?;
    }
    // Reading quality 0 makes quality 1 the least recently used.
    assert!(
        state
            .cached_support_ranking(0, stat, None, Some(0))?
            .is_some()
    );
    state.rank_support_gems(0, stat, None, qualities.last().copied())?;

    assert_eq!(state.cached_support_ranking(0, stat, None, Some(1))?, None);
    for quality in qualities.into_iter().filter(|&quality| quality != 1) {
        let cached = state.cached_support_ranking(0, stat, None, Some(quality))?;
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
        let mut skill = support_skill(name, require, more);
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

    let stat = SupportRankStat::CombinedDps;
    let granted = state.rank_support_gems(1, stat, None, None)?;
    assert_eq!(names(&granted), ["Concentrated"]);
    let plain = state.rank_support_gems(0, stat, None, None)?;
    assert_eq!(names(&plain), ["Concentrated", "ProjectilePower"]);
    assert_eq!((plain.entries[0].level, plain.entries[1].level), (40, 3));
    assert!((plain.entries[1].delta - 22.0).abs() < 1e-9);
    assert!(
        state
            .cached_support_ranking(0, SupportRankStat::HitDps, None, None)?
            .is_some()
    );
    Ok(())
}

#[test]
fn zero_subnormal_and_negative_zero_deltas_stay_finite_and_normalized() -> Result<(), Failure> {
    let (zero_delta, zero_rel) = stat_deltas(0.0, 50.0).ok_or("expected finite delta")?;
    assert_eq!((zero_delta, zero_rel), (50.0, 0.0));
    let (_, neg_rel) = stat_deltas(-10.0, 5.0).ok_or("expected finite delta")?;
    assert_eq!(neg_rel, 0.0);
    let (huge_delta, subnormal_rel) =
        stat_deltas(f64::from_bits(1), 1e300).ok_or("expected finite delta")?;
    assert!(huge_delta.is_finite() && subnormal_rel == 0.0);
    let (norm_delta, norm_rel) = stat_deltas(0.0, -0.0).ok_or("expected finite delta")?;
    assert!(norm_delta == 0.0 && !norm_delta.is_sign_negative());
    assert_eq!(norm_rel.to_bits(), 0.0_f64.to_bits());
    // End-to-end zero baseline on a build where no group is in FullDPS.
    let mut state = AppState::new();
    state.load_bundle(ranking_bundle()?);
    let groups = format!(
        "<Skill enabled=\"true\" includeInFullDPS=\"false\">{}</Skill>",
        gem_xml("Firebolt")
    );
    state.import_build(&skill_xml(&groups, true))?;
    let full = rank(&state, 0, SupportRankStat::FullDps)?;
    assert_eq!(full.baseline_value.to_bits(), 0.0_f64.to_bits());
    assert_ne!(full.entries, []);
    assert!(full.entries.iter().all(|e| {
        e.delta.to_bits() == 0.0_f64.to_bits() && e.relative_delta.to_bits() == 0.0_f64.to_bits()
    }));
    Ok(())
}

#[test]
fn fallback_stat_keys_stay_locked_to_the_baseline_key() {
    let output = |pairs: &[(&str, f64)]| {
        let mut out = UnifiedCalcOutput::poe1_stats([]);
        out.stats = pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect();
        out
    };
    // Baseline uses fallback keys (`PhysicalMaximumHitTaken`, `TotalDPS`). Candidates that add
    // primary keys still read the locked fallback keys.
    let base_fallback = output(&[
        ("PhysicalMaximumHitTaken", 1000.0),
        ("TotalDPS", 200.0),
        ("FullDPS", -0.0),
    ]);
    let resolved_fallback = SupportRankStat::ALL.map(|s| s.resolve(&base_fallback));
    assert_eq!(
        resolved_fallback[SupportRankStat::MaxHit.index()],
        Some(("PhysicalMaximumHitTaken", 1000.0))
    );
    assert_eq!(
        resolved_fallback[SupportRankStat::CombinedDps.index()],
        Some(("TotalDPS", 200.0))
    );
    assert_eq!(
        resolved_fallback[SupportRankStat::FullDps.index()].map(|(_, v)| v.to_bits()),
        Some(0.0_f64.to_bits())
    );
    let after_with_primary = output(&[
        ("SecondMinimalMaximumHitTaken", 500.0),
        ("PhysicalMaximumHitTaken", 1200.0),
        ("CombinedDPS", 999.0),
        ("TotalDPS", 250.0),
    ]);
    let values = read_resolved(&after_with_primary, &resolved_fallback);
    assert_eq!(values[SupportRankStat::MaxHit.index()], Some(1200.0));
    assert_eq!(values[SupportRankStat::CombinedDps.index()], Some(250.0));

    // Baseline uses primary keys; candidates that drop them yield `None` instead of mixing keys.
    let base_primary = output(&[
        ("SecondMinimalMaximumHitTaken", 800.0),
        ("PhysicalMaximumHitTaken", 1000.0),
        ("CombinedDPS", 300.0),
        ("TotalDPS", 200.0),
    ]);
    let resolved_primary = SupportRankStat::ALL.map(|s| s.resolve(&base_primary));
    let after_dropped = output(&[("PhysicalMaximumHitTaken", 1200.0), ("TotalDPS", 250.0)]);
    let dropped_values = read_resolved(&after_dropped, &resolved_primary);
    assert_eq!(dropped_values[SupportRankStat::MaxHit.index()], None);
    assert_eq!(dropped_values[SupportRankStat::CombinedDps.index()], None);
}
