//! Tests for the sidebar breakdowns and the Calcs inspection of other skills.

use pob_build::{CalcsSkillTarget, SkillChoicesUpdate};
use pob_core::Game;
use serde_json::json;

use crate::BuildSession;
use crate::gems::tests::{ranking_gem, skill, spell_state};
use crate::tests::{loaded_state, test_data_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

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
    assert_ne!(breakdown.parts, [] as [pob_build::CellBreakdownPart; 0]);
    Ok(())
}

/// State with two spell groups in Full DPS. The second group deals three times the damage.
fn two_spell_state() -> Result<BuildSession, Box<dyn std::error::Error>> {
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
    let total_dps = |group| -> Result<f64, Box<dyn std::error::Error>> {
        let view = state.lock()?.calcs_view(&group_target(group), None)?;
        Ok(view.output.stat("TotalDPS").ok_or("missing TotalDPS")?)
    };
    let main_dps = total_dps(0)?;
    let other_dps = total_dps(1)?;
    assert_eq!(Some(main_dps), before.stats.get("TotalDPS").copied());
    assert!(other_dps > main_dps, "{other_dps} <= {main_dps}");
    state.inspect_calcs(&group_target(1), None)?;

    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after.main_socket_group, 1);
    assert_eq!(after.stats, before.stats);
    assert!(!state.is_dirty());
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
) -> Result<BuildSession, Box<dyn std::error::Error>> {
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
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" mainActiveSkill="{main_active_skill}">
<Gem nameSpec="Frozen Legion" gemId="Gems/Frozen Legion" skillId="FrozenLegion" level="1" quality="0" enabled="true" count="1"/>
</Skill>
</SkillSet></Skills>
<Config><Input name="enemyFireResist" number="0"/></Config></PathOfBuilding>"#
    );
    let mut game_data = test_data_internal(Game::Poe1)?;
    let mut raw = serde_json::to_value(&game_data.data)?;
    raw["gems"] = json!([gem]);
    raw["skills"] = json!([primary, secondary]);
    game_data.data = serde_json::from_value(raw)?;
    let state = test_state();
    state.lock()?.load_game_data(game_data);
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
fn adopted_group_state() -> Result<BuildSession, Box<dyn std::error::Error>> {
    let mut game_data = test_data_internal(Game::Poe2)?;
    game_data.tree.classes[0].name = "Sorceress".to_owned();
    let mut raw = serde_json::to_value(&game_data.data)?;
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
    game_data.data = serde_json::from_value(raw)?;
    let state = test_state();
    state.lock()?.load_game_data(game_data);
    state.import_build(
        r#"<PathOfBuilding2><Build level="30" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="1" nodes="1"/></Tree>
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
            pob_build::SkillGroupUpdate {
                main_active_skill: Some(active),
                ..pob_build::SkillGroupUpdate::default()
            },
        )
    };
    assert!(dps(select(3)?).ok_or("no TotalDPS")? > before * 2.0);
    Ok(())
}
