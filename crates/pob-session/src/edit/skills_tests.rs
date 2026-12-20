//! Tests for desktop views and commands for skill group and gem calculation controls.

use pob_build::GemPick;
use pob_build::{
    GemPaste, GemUpdate, PatchField, SkillEditPreview, SkillGroupPaste, SkillGroupUpdate,
};
use pob_core::build_xml::{SkillCount, SkillWeaponSets};

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const MULTI_SKILL_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
  <Skills activeSkillSet="1"><SkillSet id="1">
    <Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1" slot="Weapon 1" label="Main">
      <Gem nameSpec="Cleave" level="20" quality="5" enabled="true" count="2"/>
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
    assert_eq!(gem.count, SkillCount::from(2));

    // The test game data has no Cleave.
    assert_eq!(
        gem.err_msg.as_deref(),
        Some("Unrecognized gem name 'Cleave'")
    );
    assert_eq!(group.item_sockets, None);
    assert_eq!(group.socket_matches, [false, false]);
    Ok(())
}

#[test]
fn desktop_update_gem_edits_count_with_undo() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;

    let view = state.update_gem(
        0,
        0,
        GemUpdate {
            count: Some(SkillCount::from(5)),
            ..GemUpdate::default()
        },
    )?;
    assert_eq!(view.skills[0].gems[0].count, SkillCount::from(5));

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].gems[0].count, SkillCount::from(2));

    assert!(
        state
            .update_gem(
                0,
                0,
                GemUpdate {
                    count: Some(SkillCount::from(1000)),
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
            group_count: PatchField::Set(SkillCount::from(4)),
            main_active_skill: Some(2),
            weapon_sets: Some(SkillWeaponSets::only(2)),
        },
    )?;
    let group = &view.skills[0];
    assert_eq!(group.label.as_deref(), Some("Boss Setup"));
    assert_eq!(group.slot.as_deref(), Some("Weapon 1 Swap"));
    assert_eq!(group.group_count, Some(SkillCount::from(4)));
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
    assert_eq!(undone.skills[0].group_count, Some(SkillCount::from(4)));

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
fn desktop_move_and_paste_skill_groups_keep_the_main_group() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;

    let view = state.move_skill_group(0, 1)?;
    assert_eq!(labels(&view), [None, Some("Main")]);
    assert_eq!(view.main_socket_group, 2);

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
            count: SkillCount::ONE,
            corruption: pob_build::GemCorruption::None,
        }],
    })?;
    assert_eq!(labels(&view).last(), Some(&Some("Pasted")));
    assert_eq!(view.main_socket_group, 2);

    let view = state.undo_build()?;
    assert_eq!(view.skills.len(), 2);
    let view = state.undo_build()?;
    assert_eq!(labels(&view), [Some("Main"), None]);
    assert_eq!(view.main_socket_group, 1);

    assert!(state.move_skill_group(0, 2).is_err());
    Ok(())
}

#[test]
fn desktop_preview_skill_edit_keeps_the_build() -> TestResult {
    let state = loaded_state()?;
    state.import_build(MULTI_SKILL_XML)?;
    let before = state.build_view()?.ok_or("missing build view")?;
    state.preview_skill_edit(SkillEditPreview::ToggleGem {
        group_index: 0,
        gem_index: 1,
    })?;
    assert!(
        state
            .preview_skill_edit(SkillEditPreview::ToggleGroup { group_index: 9 })
            .is_err()
    );
    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after.skills, before.skills);
    assert!(state.undo_build().is_err());
    Ok(())
}

#[test]
fn desktop_update_gem_edits_level_and_quality() -> TestResult {
    let patch = |level, quality| GemUpdate {
        level,
        quality,
        ..GemUpdate::default()
    };
    let state = loaded_state()?;
    let view = state.update_gem(0, 0, patch(Some(21), None))?;
    assert_eq!(view.skills[0].gems[0].level, Some(21));
    assert_eq!(view.skills[0].gems[0].quality, Some(5));

    let view = state.update_gem(0, 0, patch(None, Some(15)))?;
    assert_eq!(view.skills[0].gems[0].level, Some(21));
    assert_eq!(view.skills[0].gems[0].quality, Some(15));

    assert!(state.update_gem(0, 0, patch(None, None)).is_err());
    assert!(state.update_gem(0, 0, patch(Some(0), None)).is_err());
    assert!(state.update_gem(0, 5, patch(Some(20), None)).is_err());

    // Omitted gem.level in XML stays None when editing quality only.
    state.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
<Gem nameSpec="Cleave" enabled="true"/>
</Skill></SkillSet></Skills></PathOfBuilding>"#,
    )?;
    let view = state.update_gem(0, 0, patch(None, Some(20)))?;
    assert_eq!(view.skills[0].gems[0].level, None);
    assert_eq!(view.skills[0].gems[0].quality, Some(20));
    Ok(())
}

#[test]
fn desktop_remove_gem_updates_view_and_undoes() -> TestResult {
    let state = loaded_state()?;
    let with_two = state.add_gem(0, &GemPick::named("Melee Physical Damage"))?;
    assert_eq!(with_two.skills[0].gems.len(), 2);

    let removed = state.remove_gem(0, 0)?;
    assert_eq!(removed.skills[0].gems.len(), 1);
    assert_eq!(removed.skills[0].gems[0].name_spec, "Melee Physical Damage");

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].gems.len(), 2);
    assert_eq!(undone.skills[0].gems[0].name_spec, "Cleave");

    assert!(state.remove_gem(0, 9).is_err());
    assert!(state.remove_gem(9, 0).is_err());
    Ok(())
}
