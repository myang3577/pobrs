//! Tests for the desktop stat breakdown command and `BuildView.supported_breakdown_stats`.

use pob_app::{CalcsSkillTarget, SkillChoicesUpdate};
use pob_core::{CalcMode, Game};
use serde_json::json;

use crate::DesktopState;
use crate::gems::tests::{ranking_gem, skill, spell_state};
use crate::tests::{loaded_state, test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn assert_game_breakdown(
    state: &DesktopState,
    expected_stat: &str,
    absent_stat: &str,
    expect_item_source: bool,
) -> TestResult {
    let view = state.build_view()?.ok_or("missing build view")?;
    let supported = &view.supported_breakdown_stats;
    assert!(supported.iter().any(|s| s == expected_stat));
    assert!(!supported.iter().any(|s| s == absent_stat));

    let breakdown = state
        .stat_breakdown("Str", &CalcsSkillTarget::default())?
        .ok_or("missing Str breakdown")?;
    assert_eq!(breakdown.stat_key, "Str");
    assert_eq!(Some(breakdown.final_value), view.stats.get("Str").copied());
    assert!(
        breakdown
            .entries
            .iter()
            .any(|e| e.source.starts_with("Tree:"))
    );
    assert_eq!(
        breakdown
            .entries
            .iter()
            .any(|e| e.source.starts_with("Item:")),
        expect_item_source
    );
    Ok(())
}

#[test]
fn stat_breakdown_returns_none_without_build_or_bundle() -> TestResult {
    let state = test_state();
    assert_eq!(
        state.stat_breakdown("Life", &CalcsSkillTarget::default())?,
        None
    );

    state.import_build(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/></PathOfBuilding>",
    )?;
    assert_eq!(
        state.stat_breakdown("Life", &CalcsSkillTarget::default())?,
        None
    );
    Ok(())
}

#[test]
fn stat_breakdown_reads_poe1_sources_and_reports_supported_stats() -> TestResult {
    let state = loaded_state()?;
    assert_game_breakdown(&state, "SpellBlockChance", "Spirit", true)?;
    assert_eq!(
        state.stat_breakdown("NotAStat", &CalcsSkillTarget::default())?,
        None
    );
    Ok(())
}

#[test]
fn stat_breakdown_reads_poe2_sources_and_reports_poe2_supported_stats() -> TestResult {
    let state = test_state();
    let mut bundle = test_bundle_internal(Game::Poe2)?;
    bundle.tree.classes[0].name = "Sorceress".to_owned();
    state.lock()?.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding2><Build level=\"12\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\"/></Tree>\
         </PathOfBuilding2>",
    )?;
    assert_game_breakdown(&state, "Spirit", "ImpaleDPS", false)
}

#[test]
fn sidebar_breakdown_shows_the_calcs_cell_of_the_stat() -> TestResult {
    let state = test_state();
    assert_eq!(state.sidebar_breakdown("Life")?, None);
    let state = loaded_state()?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let life = view
        .sidebar
        .player
        .iter()
        .flatten()
        .find(|row| row.key == "Life");
    let key = life
        .and_then(|row| row.breakdown.clone())
        .ok_or("no Life breakdown")?;
    let breakdown = state.sidebar_breakdown(&key)?.ok_or("missing breakdown")?;
    assert_ne!(breakdown.parts, [] as [pob_app::CellBreakdownPart; 0]);
    Ok(())
}

/// State with two spell groups in Full DPS. The second group deals three times the damage.
fn two_spell_state() -> Result<DesktopState, Box<dyn std::error::Error>> {
    spell_state(
        &json!([ranking_gem("Firebolt", false), ranking_gem("Blaze", false)]),
        &json!([skill("Firebolt", 100.0, None), skill("Blaze", 300.0, None)]),
        &["Firebolt", "Blaze"],
    )
}

fn part(number: u32) -> SkillChoicesUpdate {
    SkillChoicesUpdate {
        skill_part: Some(number),
        ..SkillChoicesUpdate::default()
    }
}

fn group_target(group_index: usize) -> CalcsSkillTarget {
    CalcsSkillTarget {
        group_index: Some(group_index),
        ..CalcsSkillTarget::default()
    }
}

#[test]
fn inspect_calcs_of_another_group_keeps_the_build_unchanged() -> TestResult {
    let state = two_spell_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    let main_dps = before
        .stats
        .get("TotalDPS")
        .copied()
        .ok_or("missing TotalDPS")?;

    let inspected = state.inspect_calcs(&group_target(1), None)?;
    let other_dps = inspected
        .stats
        .get("TotalDPS")
        .copied()
        .ok_or("missing TotalDPS")?;
    assert!(other_dps > main_dps, "{other_dps} <= {main_dps}");
    assert_eq!(
        state.inspect_calcs(&group_target(0), None)?.stats,
        before.stats
    );

    let breakdown = state
        .stat_breakdown("TotalDPS", &group_target(1))?
        .ok_or("missing TotalDPS breakdown")?;
    assert_eq!(breakdown.final_value, other_dps);

    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after.main_socket_group, 1);
    assert_eq!(after.stats, before.stats);
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn the_breakdown_of_a_stat_has_the_calculation_mode() -> TestResult {
    let state = two_spell_state()?;
    state
        .lock()?
        .set_config_number("enemyFireResist".to_owned(), 50.0)?;
    let total_dps = |mode| {
        let target = CalcsSkillTarget {
            mode,
            ..CalcsSkillTarget::default()
        };
        let breakdown = state
            .stat_breakdown("TotalDPS", &target)?
            .ok_or("missing TotalDPS breakdown")?;
        let view = state.inspect_calcs(&target, None)?;
        assert_eq!(Some(&breakdown.final_value), view.stats.get("TotalDPS"));
        Ok::<_, Box<dyn std::error::Error>>(breakdown.final_value)
    };
    // Only Effective DPS includes the resistance of the enemy.
    assert!(total_dps(CalcMode::Effective)? < total_dps(CalcMode::Unbuffed)?);
    Ok(())
}

#[test]
fn full_dps_skill_rows_reach_the_build_view_and_inspection() -> TestResult {
    let state = two_spell_state()?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let names: Vec<_> = view
        .full_dps_skills
        .iter()
        .map(|row| (row.group_index, row.skill_name.as_str()))
        .collect();
    assert_eq!(names, [(0, "Firebolt"), (1, "Blaze")]);
    let combined: f64 = view
        .full_dps_skills
        .iter()
        .map(|row| row.combined_dps)
        .sum();
    let full_dps = view
        .stats
        .get("FullDPS")
        .copied()
        .ok_or("missing FullDPS")?;
    assert!(
        (combined - full_dps).abs() < 1e-6,
        "{combined} != {full_dps}"
    );

    let json = serde_json::to_value(&view)?;
    assert_eq!(json["full_dps_skills"][1]["skill_name"], "Blaze");
    assert_eq!(json["skills"][1]["active_skill_gems"], json!([0]));
    assert_eq!(
        state.inspect_calcs(&group_target(1), None)?.full_dps_skills,
        view.full_dps_skills
    );
    Ok(())
}

#[test]
fn inspect_calcs_rejects_targets_that_do_not_exist() -> TestResult {
    let state = two_spell_state()?;
    assert!(state.inspect_calcs(&group_target(2), None).is_err());
    for (group_index, active_skill, choices) in [
        (2, None, part(1)),
        (0, Some(2), part(1)),
        (0, None, part(2)),
    ] {
        let edit = state.update_calcs_skill_choices(group_index, active_skill, &choices);
        assert!(edit.is_err(), "{group_index} {active_skill:?} {choices:?}");
    }
    assert!(!state.is_dirty());
    state.update_calcs_skill_choices(1, Some(1), &part(1))?;
    assert!(state.is_dirty());
    assert!(test_state().inspect_calcs(&group_target(0), None).is_err());
    Ok(())
}

fn dual_effect_part_state(
    main_socket_group: u32,
    main_active_skill: u32,
) -> Result<DesktopState, Box<dyn std::error::Error>> {
    let mut gem = ranking_gem("Frozen Legion", false);
    gem["granted_effect_id"] = json!("FrozenLegion");
    gem["secondary_granted_effect_id"] = json!("FrozenSweep");
    let mut primary = skill("FrozenLegion", 100.0, None);
    primary["name"] = json!("Frozen Legion");
    let mut secondary = skill("FrozenSweep", 200.0, None);
    secondary["name"] = json!("Frozen Sweep");
    secondary["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 2]);

    let xml = format!(
        r#"<PathOfBuilding><Build level="30" className="Marauder" mainSocketGroup="{main_socket_group}"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" mainActiveSkill="{main_active_skill}">
<Gem nameSpec="Frozen Legion" gemId="Gems/Frozen Legion" skillId="FrozenLegion" level="1" quality="0" enabled="true" count="1"/>
</Skill>
</SkillSet></Skills>
<Config><Input name="enemyFireResist" number="0"/></Config></PathOfBuilding>"#
    );
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mut raw = serde_json::to_value(&bundle.data)?;
    raw["gems"] = json!([gem]);
    raw["skills"] = json!([primary, secondary]);
    bundle.data = serde_json::from_value(raw)?;
    let state = test_state();
    state.lock()?.load_bundle(bundle);
    state.import_build(&xml)?;
    Ok(state)
}

#[test]
fn dual_skill_gem_exposes_and_validates_per_skill_part_counts() -> TestResult {
    let state = dual_effect_part_state(1, 1)?;
    let view = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(
        view.skills[0].active_skills,
        vec!["Frozen Legion", "Frozen Sweep"]
    );
    assert_eq!(view.skills[0].active_skill_gems, vec![0, 0]);
    assert_eq!(view.skills[0].active_skill_part_counts, vec![0, 2]);

    state.update_calcs_skill_choices(0, Some(2), &part(2))?;
    assert!(
        state
            .stat_breakdown("TotalDPS", &group_target(0))?
            .is_some()
    );
    let inspected = state.inspect_calcs(&group_target(0), None)?.skill_choices;
    assert_eq!(inspected.map(|choices| choices.part), Some(2));
    let view = state.build_view()?.ok_or("missing build view")?;
    let group = &view.skills[0];
    assert_eq!(
        (group.main_active_skill, group.main_active_skill_calcs),
        (1, 2)
    );

    for (active_skill, choices) in [(1, part(2)), (2, part(3))] {
        let edit = state.update_calcs_skill_choices(0, Some(active_skill), &choices);
        assert!(edit.is_err(), "{active_skill} {choices:?}");
    }
    Ok(())
}

#[test]
fn choices_of_a_stale_active_skill_belong_to_the_last_one() -> TestResult {
    // The saved main group 5 and active skill 4 are more than the group and its 2 skills.
    let state = dual_effect_part_state(5, 4)?;
    state.update_main_skill_choices(&part(2))?;
    assert!(state.update_main_skill_choices(&part(3)).is_err());
    assert!(state.update_calcs_skill_choices(4, None, &part(1)).is_err());
    assert!(
        state
            .update_calcs_skill_choices(0, Some(4), &part(1))
            .is_err()
    );
    Ok(())
}

fn poe2_spell(id: &str, damage: f64, part_count: usize) -> serde_json::Value {
    let mut entry = skill(id, damage, None);
    entry["parts"] = json!(vec![json!({ "name": "", "flags": {} }); part_count]);
    let data_mod = |key: &str| {
        json!({
            "mods": [{
                "name": "SkillData", "mod_type": "LIST", "value": { "key": key },
                "flags": 0, "keyword_flags": 0, "tags": []
            }],
            "groups": [], "div": null, "mult": null,
            "value": null, "base": null, "skill_flag": null
        })
    };
    entry["stat_sets"][0]["base_flags"] = json!(["spell", "hit"]);
    entry["stat_sets"][0]["stat_map"] = json!({
        "spell_minimum_base_fire_damage": data_mod("FireMin"),
        "spell_maximum_base_fire_damage": data_mod("FireMax"),
    });
    entry
}

/// State with a plain group that adopts the group of an item. Both have the skill `Sigil`.
fn adopted_group_state() -> Result<DesktopState, Box<dyn std::error::Error>> {
    let mut bundle = test_bundle_internal(Game::Poe2)?;
    bundle.tree.classes[0].name = "Sorceress".to_owned();
    let mut raw = serde_json::to_value(&bundle.data)?;
    raw["skills"] = json!([
        poe2_spell("Sigil", 50.0, 0),
        poe2_spell("LegacySpell", 100.0, 0),
        poe2_spell("GrantedSpell", 300.0, 2),
    ]);
    raw["skills"][0]["origin"] = json!("item");
    raw["gems"] = json!([{
        "id": "Sigil", "game_id": "Sigil", "name": "Sigil", "granted_effect_id": "Sigil",
        "is_support": false,
        "secondary_granted_effect_id": null, "additional_granted_effect_ids": [],
        "granted_effect_display_order": [], "tags": [], "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 1, "tag_string": "", "is_lineage": false, "listing": "listed"
    }]);
    bundle.data = serde_json::from_value(raw)?;
    let state = test_state();
    state.lock()?.load_bundle(bundle);
    state.import_build(
        r#"<PathOfBuilding2><Build level="30" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
  <Skill enabled="true" mainActiveSkill="2">
    <Gem skillId="Sigil" nameSpec="Sigil" level="1"/>
    <Gem skillId="LegacySpell" nameSpec="LegacySpell" level="1"/>
  </Skill>
  <Skill enabled="true" slot="Weapon 1" source="Item:1:Staff">
    <Gem skillId="Sigil" nameSpec="Sigil" level="1"/>
    <Gem skillId="GrantedSpell" nameSpec="GrantedSpell" level="1"/>
  </Skill>
</SkillSet></Skills>
<Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Staff
Grants Skill: Level 1 Sigil</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>
</PathOfBuilding2>"#,
    )?;
    Ok(state)
}

#[test]
fn the_active_skill_of_an_item_group_changes_the_main_output() -> TestResult {
    let state = adopted_group_state()?;
    let dps = |view: crate::BuildView| view.stats.get("TotalDPS").copied();
    let view = state.build_view()?.ok_or("missing build view")?;
    // The plain group adopts the group of the staff and its gems (`CalcSetup.lua:1960-1970`).
    let [group] = view.skills.as_slice() else {
        return Err("expected one skill group".into());
    };
    assert_eq!(group.source.as_deref(), Some("Item:1:Staff"));
    assert_eq!(
        group.active_skills,
        ["Sigil", "LegacySpell", "GrantedSpell"]
    );
    let before = dps(view).ok_or("no TotalDPS")?;
    let select = |active: u32| {
        state.update_skill_group(
            0,
            pob_app::SkillGroupUpdate {
                main_active_skill: Some(active),
                ..pob_app::SkillGroupUpdate::default()
            },
        )
    };
    assert!(dps(select(3)?).ok_or("no TotalDPS")? > before * 2.0);
    Ok(())
}
