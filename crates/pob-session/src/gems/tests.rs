//! Tests for the gem list and support gem ranking commands.

use pob_build::{
    BuildError, CancelToken, GemLineStyle, GemPick, GemRankStat, GemRankingResult, GemTextColor,
};
use pob_core::Game;
use serde_json::json;

use crate::tests::{test_data_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn gem(name: &str, is_support: bool, req_int: u32) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": format!("Gems/{name}"), "game_id": format!("Gems/{name}"), "name": name,
        "granted_effect_id": format!("{name}Id"),
        "tags": [], "req_str": 0, "req_dex": 0, "req_int": req_int,
        "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": is_support,
    })
}

#[test]
fn lists_sorted_gems_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(state.list_gems(Game::Poe1)?, []);

    let mut game_data = test_data_internal(Game::Poe1)?;
    let colored = |id: &str, color: &str| {
        let mut s = skill(id, 10.0, None);
        s["color"] = json!(color);
        s
    };
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test",
        "gems": [
            gem("Fireball", false, 100),
            gem("Added Fire Damage", true, 0),
            gem("Arc", false, 100)
        ],
        "skills": [
            colored("FireballId", "blue"),
            colored("Added Fire DamageId", "white"),
            colored("ArcId", "blue")
        ],
    })))?;
    state.lock()?.load_game_data(game_data);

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
    pob_fixtures::level_one_spell_skill(id, support_more.is_some(), &keys, &values, &stat_map)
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
) -> Result<crate::BuildSession, Box<dyn std::error::Error>> {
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
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills>
<Config><Input name="enemyFireResist" number="0"/></Config></PathOfBuilding>"#
    );
    let state = test_state();
    let mut game_data = test_data_internal(Game::Poe1)?;
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    state.lock()?.load_game_data(game_data);
    state.import_build(&xml)?;
    Ok(state)
}

/// State with a `Firebolt` spell group and three spell supports.
fn ranking_state() -> Result<crate::BuildSession, Box<dyn std::error::Error>> {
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
    state: &crate::BuildSession,
    stat: GemRankStat,
) -> Result<Option<GemRankingResult>, crate::SessionError> {
    state
        .lock()?
        .cached_gem_ranking(0, 1, stat)
        .map_err(crate::SessionError::from)
}

#[test]
fn gem_ranking_orders_entries_by_descending_delta() -> TestResult {
    let state = ranking_state()?;
    let result = state.rank_gems(0, 1, GemRankStat::CombinedDps, &CancelToken::new())?;

    assert_eq!((result.group_index, result.gem_index), (0, 1));
    assert_eq!(result.stat, GemRankStat::CombinedDps);
    let names: Vec<&str> = result.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Controlled", "Added", "Weaken"]);
    let first = &result.entries[0];
    assert_eq!(first.gem_id, "Gems/Controlled");
    assert!(first.is_support);
    assert!(first.delta.is_some_and(|delta| delta > 0.0));
    assert!(result.entries[2].delta.is_some_and(|delta| delta < 0.0));

    assert!(
        state
            .rank_gems(1, 0, GemRankStat::Ehp, &CancelToken::new())
            .is_err()
    );
    assert!(
        state
            .rank_gems(0, 2, GemRankStat::Ehp, &CancelToken::new())
            .is_err()
    );
    Ok(())
}

#[test]
fn gem_ranking_needs_the_game_data_of_the_build() -> TestResult {
    let state = test_state();
    state.import_build(
        r#"<PathOfBuilding><Build level="1" className="Marauder"/>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"/></SkillSet></Skills>
</PathOfBuilding>"#,
    )?;
    assert_eq!(
        state
            .rank_gems(0, 0, GemRankStat::CombinedDps, &CancelToken::new())
            .map_err(|err| err.to_string()),
        Err(BuildError::GameDataNotLoaded(Game::Poe1).to_string())
    );
    Ok(())
}

#[test]
fn gem_ranking_of_an_older_build_state_is_not_cached() -> TestResult {
    let state = ranking_state()?;
    let snapshot = state.lock()?.gem_ranking_snapshot(0, 1)?;
    let batch = snapshot.compute_batch(GemRankStat::CombinedDps, &CancelToken::new())?;

    state.add_gem(0, &GemPick::named("Controlled"))?;
    let current = state.rank_gems(0, 1, GemRankStat::CombinedDps, &CancelToken::new())?;
    state.lock()?.store_gem_ranking(&batch);
    assert_eq!(
        cached(&state, GemRankStat::CombinedDps)?,
        Some(current),
        "the stale batch neither replaces nor evicts the current ranking"
    );
    Ok(())
}

#[test]
fn gem_ranking_is_cached_for_every_stat_until_a_skill_edit() -> TestResult {
    let state = ranking_state()?;
    assert_eq!(cached(&state, GemRankStat::CombinedDps)?, None);

    let dps = state.rank_gems(0, 1, GemRankStat::CombinedDps, &CancelToken::new())?;
    assert_eq!(cached(&state, GemRankStat::CombinedDps)?, Some(dps.clone()));
    assert_eq!(
        state.rank_gems(0, 1, GemRankStat::CombinedDps, &CancelToken::new())?,
        dps
    );
    let hit = cached(&state, GemRankStat::HitDps)?.ok_or("hit DPS is not cached")?;
    assert_eq!(
        state.rank_gems(0, 1, GemRankStat::HitDps, &CancelToken::new())?,
        hit
    );

    state.add_gem(0, &GemPick::named("Controlled"))?;
    assert_eq!(cached(&state, GemRankStat::CombinedDps)?, None);
    let after = state.rank_gems(0, 1, GemRankStat::CombinedDps, &CancelToken::new())?;
    let names: Vec<&str> = after.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        ["Controlled", "Added", "Weaken"],
        "the gem of the slot is also ranked"
    );
    assert_eq!(cached(&state, GemRankStat::CombinedDps)?, Some(after));
    Ok(())
}

#[test]
fn canceled_gem_ranking_stops_without_caching() -> TestResult {
    let state = ranking_state()?;
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = state.rank_gems(0, 1, GemRankStat::CombinedDps, &cancel);
    assert!(
        matches!(
            result,
            Err(crate::SessionError::Build(BuildError::Canceled))
        ),
        "{result:?}"
    );
    assert_eq!(cached(&state, GemRankStat::CombinedDps)?, None);
    Ok(())
}

#[test]
fn gem_tooltip_and_gem_view_color_come_from_the_game_data() -> TestResult {
    let state = test_state();
    let pick = GemPick::named("Fireball");
    assert!(state.gem_tooltip(Game::Poe1, &pick, 1, 0).is_err());

    let mut game_data = test_data_internal(Game::Poe1)?;
    let mut fireball = skill("Fireball", 10.0, None);
    fireball["color"] = json!("blue");
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [ranking_gem("Fireball", false)],
        "skills": [fireball],
    })))?;
    state.lock()?.load_game_data(game_data);
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 1, 20)?;
    assert_eq!(
        (tooltip.name.as_str(), tooltip.color.as_str()),
        ("Fireball", "int")
    );
    let title = &tooltip.lines[0];
    assert_eq!(title.style, GemLineStyle::Title);
    assert_eq!(title.spans[0].color, GemTextColor::Gem);
    assert_eq!(title.spans[0].text, "Fireball");

    state.import_build(
        r#"<PathOfBuilding><Build level="1" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Fireball" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="Item Skill" level="1" quality="0" enabled="true" count="1"/></Skill></SkillSet></Skills></PathOfBuilding>"#,
    )?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let gems = &view.skills[0].gems;
    assert_eq!(gems[0].color.as_deref(), Some("int"));
    assert_eq!(gems[1].color, None);
    Ok(())
}

#[test]
fn replace_gem_updates_the_view_and_undoes() -> TestResult {
    let state = ranking_state()?;
    let replaced = state.replace_gem(0, 0, &GemPick::named("Controlled"))?;
    assert_eq!(replaced.skills[0].gems.len(), 1);
    assert_eq!(replaced.skills[0].gems[0].name_spec, "Controlled");

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].gems[0].name_spec, "Firebolt");

    assert!(state.replace_gem(0, 1, &GemPick::named("Added")).is_err());
    assert!(state.replace_gem(0, 0, &GemPick::named("Unknown")).is_err());
    Ok(())
}

#[test]
fn added_gems_rank_the_slot_after_the_last_gem_of_the_named_group() -> TestResult {
    let state = ranking_state()?;
    let group = |label: &str| crate::edit::build_edits::GroupRef {
        index: 1,
        label: label.to_owned(),
    };
    let ranked = state.rank_added_gems(
        &group("Firebolt"),
        GemRankStat::CombinedDps,
        &CancelToken::new(),
    )?;
    assert_eq!(
        ranked,
        state.rank_gems(0, 1, GemRankStat::CombinedDps, &CancelToken::new())?
    );
    let error = state
        .rank_added_gems(
            &group("Other"),
            GemRankStat::CombinedDps,
            &CancelToken::new(),
        )
        .err()
        .ok_or("a wrong label ranks")?;
    assert!(error.to_string().contains("`Firebolt`"), "{error}");
    Ok(())
}
