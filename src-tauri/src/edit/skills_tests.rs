//! Tests for desktop views and commands for skill group and gem calculation controls.

use pob_app::{GemPaste, GemUpdate, PatchField, SkillGroupPaste, SkillGroupUpdate};
use pob_core::build_xml::SkillWeaponSets;

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const MULTI_SKILL_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Skills activeSkillSet="1"><SkillSet id="1">
    <Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1" slot="Weapon 1" label="Main">
      <Gem nameSpec="Cleave" level="20" quality="5" enabled="true" count="2" skillMineCount="4" skillStageCount="3"/>
      <Gem nameSpec="Fireball" level="20" quality="0" enabled="true" count="1"/>
    </Skill>
    <Skill enabled="true" slot="Helmet" imbuedSupport="Arrogance Support"/>
  </SkillSet></Skills>
</PathOfBuilding>"#;

#[test]
fn build_view_exposes_gem_and_group_calc_controls() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let group = &view.skills[0];
    let gem = &group.gems[0];

    assert_eq!(group.group_count, None);
    assert_eq!(group.main_active_skill, 1);
    assert_eq!(gem.count, 2);
    assert_eq!(gem.skill_mine_count, Some(4));
    assert_eq!(gem.skill_stage_count, Some(3));

    let json = serde_json::to_value(group)?;
    assert_eq!(json["group_count"], serde_json::Value::Null);
    assert_eq!(json["main_active_skill"], 1);
    assert_eq!(json["gems"][0]["count"], 2);
    assert_eq!(json["gems"][0]["skill_mine_count"], 4);
    assert_eq!(json["gems"][0]["skill_stage_count"], 3);
    Ok(())
}

#[test]
fn desktop_update_gem_edits_count_mine_and_stage_with_undo() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;

    let view = state.update_gem(
        0,
        0,
        GemUpdate {
            count: Some(5),
            skill_mine_count: PatchField::Set(8),
            skill_stage_count: PatchField::Clear,
            ..GemUpdate::default()
        },
    )?;
    let gem = &view.skills[0].gems[0];
    assert_eq!(gem.count, 5);
    assert_eq!(gem.skill_mine_count, Some(8));
    assert_eq!(gem.skill_stage_count, None);

    let cleared = state.update_gem(
        0,
        0,
        GemUpdate {
            skill_mine_count: PatchField::Clear,
            ..GemUpdate::default()
        },
    )?;
    assert_eq!(cleared.skills[0].gems[0].skill_mine_count, None);

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].gems[0].skill_mine_count, Some(8));
    let undone_again = state.undo_build()?;
    assert_eq!(undone_again.skills[0].gems[0].count, 2);
    assert_eq!(undone_again.skills[0].gems[0].skill_stage_count, Some(3));

    assert!(
        state
            .update_gem(
                0,
                0,
                GemUpdate {
                    count: Some(1000),
                    ..GemUpdate::default()
                },
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn desktop_update_skill_group_edits_label_slot_count_and_main_active() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;

    let view = state.update_skill_group(
        0,
        SkillGroupUpdate {
            label: PatchField::Set("Boss Setup".to_owned()),
            slot: PatchField::Set("Weapon 1 Swap".to_owned()),
            group_count: PatchField::Set(4),
            main_active_skill: Some(2),
            weapon_sets: Some(SkillWeaponSets::only(2)),
        },
    )?;
    let group = &view.skills[0];
    assert_eq!(group.label.as_deref(), Some("Boss Setup"));
    assert_eq!(group.slot.as_deref(), Some("Weapon 1 Swap"));
    assert_eq!(group.group_count, Some(4));
    assert_eq!(group.main_active_skill, 2);

    let cleared = state.update_skill_group(
        0,
        SkillGroupUpdate {
            label: PatchField::Clear,
            slot: PatchField::Clear,
            group_count: PatchField::Clear,
            main_active_skill: None,
            weapon_sets: None,
        },
    )?;
    let group = &cleared.skills[0];
    assert_eq!(group.label, None);
    assert_eq!(group.slot, None);
    assert_eq!(group.group_count, None);
    assert_eq!(group.main_active_skill, 2);

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].label.as_deref(), Some("Boss Setup"));
    assert_eq!(undone.skills[0].group_count, Some(4));

    assert!(
        state
            .update_skill_group(0, SkillGroupUpdate::default())
            .is_err()
    );
    assert!(
        state
            .update_skill_group(
                0,
                SkillGroupUpdate {
                    main_active_skill: Some(0),
                    ..SkillGroupUpdate::default()
                },
            )
            .is_err()
    );
    Ok(())
}

fn labels(view: &crate::BuildView) -> Vec<Option<&str>> {
    view.skills
        .iter()
        .map(|group| group.label.as_deref())
        .collect()
}

#[test]
fn desktop_move_duplicate_and_paste_skill_groups_keep_the_main_group() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;

    let view = state.move_skill_group(0, 1)?;
    assert_eq!(labels(&view), [None, Some("Main")]);
    assert_eq!(view.main_socket_group, 2);

    let view = state.duplicate_skill_group(0)?;
    assert_eq!(labels(&view), [None, None, Some("Main")]);
    assert_eq!(view.skills[1].imbued_support, None);
    assert_eq!(view.main_socket_group, 3);

    let view = state.paste_skill_group(SkillGroupPaste {
        label: Some("Pasted".to_owned()),
        slot: None,
        enabled: true,
        include_in_full_dps: false,
        weapon_sets: SkillWeaponSets::ALL,
        gems: vec![GemPaste {
            name_spec: "Cleave".to_owned(),
            gem_id: None,
            skill_id: None,
            level: 20,
            quality: 0,
            enabled: true,
            count: 1,
            corruption: pob_app::GemCorruption::None,
        }],
    })?;
    assert_eq!(labels(&view).last(), Some(&Some("Pasted")));
    assert_eq!(view.main_socket_group, 3);

    let view = state.undo_build()?;
    assert_eq!(view.skills.len(), 3);
    state.undo_build()?;
    let view = state.undo_build()?;
    assert_eq!(labels(&view), [Some("Main"), None]);
    assert_eq!(view.main_socket_group, 1);

    assert!(state.move_skill_group(0, 2).is_err());
    assert!(state.duplicate_skill_group(2).is_err());
    Ok(())
}
