//! Tests for the gem list and support gem ranking commands.

use pob_app::{AppError, GemPick, SupportRankStat, SupportRankingResult};
use pob_core::Game;
use serde_json::json;

use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn gem(name: &str, is_support: bool, req_int: u32) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [],
        "id": format!("Gems/{name}"), "name": name, "granted_effect_id": format!("{name}Id"),
        "tags": [], "req_str": 0, "req_dex": 0, "req_int": req_int,
        "natural_max_level": 20, "is_support": is_support,
    })
}

#[test]
fn lists_sorted_gems_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(state.list_gems(Game::Poe1)?, []);

    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data.gems = serde_json::from_value(json!([
        gem("Fireball", false, 100),
        gem("Added Fire Damage", true, 0),
        gem("Arc", false, 100)
    ]))?;
    state.lock()?.load_bundle(bundle);

    let summary: Vec<_> = state
        .list_gems(Game::Poe1)?
        .into_iter()
        .map(|option| (option.name, option.is_support, option.color))
        .collect();
    assert_eq!(
        summary,
        [
            ("Added Fire Damage".to_owned(), true, "none".to_owned()),
            ("Arc".to_owned(), false, "int".to_owned()),
            ("Fireball".to_owned(), false, "int".to_owned()),
        ]
    );
    assert_eq!(state.list_gems(Game::Poe2)?, []);
    Ok(())
}

/// Spell skill that deals `damage` fire damage, or a support skill for spells with `more`
/// percent more damage.
pub(crate) fn skill(id: &str, damage: f64, support_more: Option<f64>) -> serde_json::Value {
    let (keys, values, stat_map) = support_more.map_or_else(
        || {
            (
                json!([
                    "spell_minimum_base_fire_damage",
                    "spell_maximum_base_fire_damage"
                ]),
                json!([damage, damage]),
                json!({}),
            )
        },
        |more| {
            let mods = json!([{"name": "Damage", "mod_type": "MORE", "value": null, "flags": 0,
                               "keyword_flags": 0, "tags": []}]);
            (
                json!(["support_more_damage"]),
                json!([more]),
                json!({"support_more_damage": {"groups": [], "mods": mods}}),
            )
        },
    );
    let is_support = support_more.is_some();
    let level = json!({"stat_interpolation": [], "cost": {}, "reservation": {}, "level": 1, "level_requirement": 1,
                       "cooldown": null, "stored_uses": null, "crit_chance": 0.0,
                       "base_multiplier": null, "attack_speed_multiplier": null,
                       "damage_effectiveness": 1.0});
    let stat_set = json!({"base_flags": [], "stat_keys": keys, "stat_map": stat_map, "constant_stats": [],
                          "levels": [{"stat_interpolation": [], "level": 1, "values": values}], "label": null,
                          "base_effectiveness": null, "incremental_effectiveness": null});
    json!({
        "quality_stats": [], "alt_quality_stats": [], "gem_families": [], "minion_skill_types": [], "ignore_minion_types": false, "minion_uses": [], "minion_has_item_set": false,
        "id": id, "name": id, "is_support": is_support, "cast_time": 1.0, "part_count": 0,
        "skill_types": if is_support { json!([]) } else { json!(["Spell", "Damage", "Hit"]) },
        "require_skill_types": if is_support { json!(["Spell"]) } else { json!([]) },
        "base_mods": [], "exclude_skill_types": [], "add_skill_types": [],
        "levels": [level], "stat_sets": [stat_set],
    })
}

pub(crate) fn ranking_gem(name: &str, is_support: bool) -> serde_json::Value {
    let mut gem = gem(name, is_support, 100);
    gem["granted_effect_id"] = json!(name);
    gem["natural_max_level"] = json!(5);
    gem
}

/// `PoE` 1 state with the `gems` and `skills` game data and a build whose skill groups in Full
/// DPS each hold one level 1 gem of `group_skills`. The enemy has no fire resistance.
pub(crate) fn spell_state(
    gems: &serde_json::Value,
    skills: &serde_json::Value,
    group_skills: &[&str],
) -> Result<crate::DesktopState, Box<dyn std::error::Error>> {
    let groups = group_skills
        .iter()
        .map(|id| {
            format!(
                r#"<Skill enabled="true" includeInFullDPS="true"><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/></Skill>"#
            )
        })
        .collect::<Vec<_>>()
        .concat();
    let xml = format!(
        r#"<PathOfBuilding><Build level="30" className="Marauder" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills>
<Config><Input name="enemyFireResist" number="0"/></Config></PathOfBuilding>"#
    );
    let state = test_state();
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    state.lock()?.load_bundle(bundle);
    state.import_build(&xml)?;
    Ok(state)
}

/// State with a `Firebolt` spell group and three spell supports.
fn ranking_state() -> Result<crate::DesktopState, Box<dyn std::error::Error>> {
    spell_state(
        &json!([
            ranking_gem("Firebolt", false),
            ranking_gem("Controlled", true),
            ranking_gem("Added", true),
            ranking_gem("Weaken", true)
        ]),
        &json!([
            skill("Firebolt", 100.0, None),
            skill("Controlled", 0.0, Some(50.0)),
            skill("Added", 0.0, Some(20.0)),
            skill("Weaken", 0.0, Some(-10.0))
        ]),
        &["Firebolt"],
    )
}

fn cached(
    state: &crate::DesktopState,
    stat: SupportRankStat,
) -> Result<Option<SupportRankingResult>, String> {
    state
        .lock()?
        .cached_support_ranking(0, stat, None, None)
        .map_err(|err| err.to_string())
}

#[test]
fn support_ranking_serializes_entries_by_descending_delta() -> TestResult {
    let state = ranking_state()?;
    let result = state.rank_support_gems(0, SupportRankStat::CombinedDps, Some(3), Some(10))?;

    let json = serde_json::to_value(&result)?;
    assert_eq!(json["group_index"], 0);
    assert_eq!(json["stat"], "combined_dps");
    assert!(result.baseline_value > 0.0);
    let names: Vec<&str> = result.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Controlled", "Added", "Weaken"]);
    let first = &json["entries"][0];
    assert_eq!(first["skill_id"], "Controlled");
    assert_eq!(first["gem_id"], "Gems/Controlled");
    assert_eq!(
        (first["level"].as_u64(), first["quality"].as_u64()),
        (Some(3), Some(10))
    );
    let top = &result.entries[0];
    assert!((top.relative_delta - top.delta / result.baseline_value).abs() < 1e-12);
    assert!(result.entries[2].delta < 0.0);

    assert!(
        state
            .rank_support_gems(1, SupportRankStat::Ehp, None, None)
            .is_err()
    );
    assert!(
        state
            .rank_support_gems(0, SupportRankStat::Ehp, Some(0), None)
            .is_err()
    );
    assert!(
        state
            .rank_support_gems(0, SupportRankStat::Ehp, None, Some(31))
            .is_err()
    );
    Ok(())
}

#[test]
fn support_ranking_needs_the_game_data_of_the_build() -> TestResult {
    let state = test_state();
    state.import_build(
        r#"<PathOfBuilding><Build level="1" className="Marauder"/>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"/></SkillSet></Skills>
</PathOfBuilding>"#,
    )?;
    assert_eq!(
        state.rank_support_gems(0, SupportRankStat::CombinedDps, None, None),
        Err(AppError::BundleNotLoaded(Game::Poe1).to_string())
    );
    Ok(())
}

#[test]
fn support_ranking_of_an_older_build_state_is_not_cached() -> TestResult {
    let state = ranking_state()?;
    let snapshot = state.lock()?.support_ranking_snapshot(0, None, None)?;
    let batch = snapshot.compute_batch(SupportRankStat::CombinedDps)?;

    state.add_gem(0, &GemPick::named("Controlled"), 5, 0)?;
    let current = state.rank_support_gems(0, SupportRankStat::CombinedDps, None, None)?;
    state.lock()?.store_support_ranking(&batch);
    assert_eq!(
        cached(&state, SupportRankStat::CombinedDps)?,
        Some(current),
        "the stale batch neither replaces nor evicts the current ranking"
    );
    Ok(())
}

#[test]
fn support_ranking_is_cached_for_every_stat_until_a_skill_edit() -> TestResult {
    let state = ranking_state()?;
    assert_eq!(cached(&state, SupportRankStat::CombinedDps)?, None);

    let dps = state.rank_support_gems(0, SupportRankStat::CombinedDps, None, None)?;
    assert_eq!(
        cached(&state, SupportRankStat::CombinedDps)?,
        Some(dps.clone())
    );
    assert_eq!(
        state.rank_support_gems(0, SupportRankStat::CombinedDps, None, None)?,
        dps
    );
    let hit = cached(&state, SupportRankStat::HitDps)?.ok_or("hit DPS is not cached")?;
    assert_eq!(
        state.rank_support_gems(0, SupportRankStat::HitDps, None, None)?,
        hit
    );

    state.add_gem(0, &GemPick::named("Controlled"), 5, 0)?;
    assert_eq!(cached(&state, SupportRankStat::CombinedDps)?, None);
    let after = state.rank_support_gems(0, SupportRankStat::CombinedDps, None, None)?;
    let names: Vec<&str> = after.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        ["Added", "Weaken"],
        "a socketed support is no candidate"
    );
    assert_eq!(cached(&state, SupportRankStat::CombinedDps)?, Some(after));
    Ok(())
}

#[test]
fn gem_tooltip_and_gem_view_color_come_from_the_game_data() -> TestResult {
    let state = test_state();
    let pick = GemPick::named("Fireball");
    assert!(state.gem_tooltip(Game::Poe1, &pick, 1, 0).is_err());

    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [ranking_gem("Fireball", false)],
        "skills": [skill("Fireball", 10.0, None)],
    })))?;
    state.lock()?.load_bundle(bundle);
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 1, 20)?;
    assert_eq!(
        (tooltip.name.as_str(), tooltip.color.as_str()),
        ("Fireball", "int")
    );
    assert_eq!(tooltip.effects[0].cast_time_secs, Some(1.0));
    let json = serde_json::to_value(&tooltip)?;
    assert_eq!(json["requirements"]["level"], 1);
    assert_eq!(
        json["effects"][0]["stat_sets"][0]["stats"][0]["value"],
        10.0
    );

    state.import_build(
        r#"<PathOfBuilding><Build level="1" className="Marauder"/><Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Fireball" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="Item Skill" level="1" quality="0" enabled="true" count="1"/></Skill></SkillSet></Skills></PathOfBuilding>"#,
    )?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let gems = &view.skills[0].gems;
    assert_eq!(gems[0].color.as_deref(), Some("int"));
    assert_eq!(gems[1].color, None);
    let json = serde_json::to_value(&gems[1])?;
    assert!(json.get("color").is_none());
    Ok(())
}
