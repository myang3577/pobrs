//! Tests for switching sets and weapon swap, including undo and redo.

use crate::edit_tests::{doc, state_with};
use crate::{AppError, AppState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SETS_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder"/>
  <Tree activeSpec="1">
    <Spec title="First" classId="1" nodes="1,2"/>
    <Spec classId="1" nodes="1,2,3"/>
  </Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1"><Skill slot="Weapon 1" enabled="true"><Gem nameSpec="Cleave"/></Skill></SkillSet>
    <SkillSet id="5" title="Swap gems"/>
  </Skills>
  <Items activeItemSet="1">
    <ItemSet id="1" title="Main"/>
    <ItemSet id="3"/>
  </Items>
  <Config activeConfigSet="1">
    <ConfigSet id="1"/>
    <ConfigSet id="2" title="Boss"><Input name="usePowerCharges" boolean="true"/></ConfigSet>
  </Config>
</PathOfBuilding>"#;

#[test]
fn switches_each_set_and_restores_it_with_undo_and_redo() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    state.set_active_spec(2)?;
    state.set_active_item_set(3)?;
    state.set_active_skill_set(5)?;
    state.set_active_config_set(2)?;
    let edited = doc(&state)?;
    assert_eq!(edited.active_spec, 2);
    assert_eq!(edited.active_item_set, 3);
    assert_eq!(edited.active_skill_set, 5);
    assert_eq!(edited.active_config_set, 2);

    state.undo()?;
    assert_eq!(doc(&state)?.active_config_set, 1);
    state.undo()?;
    state.undo()?;
    state.undo()?;
    let restored = doc(&state)?;
    assert_eq!(
        (
            restored.active_spec,
            restored.active_item_set,
            restored.active_skill_set
        ),
        (1, 1, 1)
    );
    assert!(!state.can_undo());
    state.redo()?;
    assert_eq!(doc(&state)?.active_spec, 2);
    Ok(())
}

#[test]
fn rejects_unknown_sets_without_recording_history() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    for index in [0, 3] {
        assert!(matches!(
            state.set_active_spec(index),
            Err(AppError::NotFound(_))
        ));
    }
    assert!(matches!(
        state.set_active_item_set(2),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        state.set_active_skill_set(2),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        state.set_active_config_set(3),
        Err(AppError::NotFound(_))
    ));
    assert_eq!(doc(&state)?.active_spec, 1);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn weapon_swap_sets_the_active_item_set_only() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    state.set_active_item_set(3)?;
    state.set_weapon_swap(true)?;
    let swapped = doc(&state)?;
    assert!(swapped.item_sets[1].use_second_weapon_set);
    assert!(!swapped.item_sets[0].use_second_weapon_set);

    state.undo()?;
    assert!(!doc(&state)?.item_sets[1].use_second_weapon_set);
    Ok(())
}

#[test]
fn edits_need_an_active_build() {
    let mut state = AppState::new();
    assert!(matches!(
        state.set_active_spec(1),
        Err(AppError::NoActiveBuild)
    ));
    assert!(matches!(
        state.set_weapon_swap(true),
        Err(AppError::NoActiveBuild)
    ));
}

const CLASS_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" ascendClassName="Juggernaut"/>
  <Tree activeSpec="1">
    <Spec classId="1" ascendClassId="1" treeVersion="3_30" nodes="1"/>
    <Spec classId="2" ascendClassId="2" treeVersion="3_30" nodes="2"/>
    <Spec classId="2" ascendClassId="0" treeVersion="3_30" nodes="2"/>
  </Tree>
</PathOfBuilding>"#;

fn class_bundle() -> Result<crate::GameBundle, Box<dyn std::error::Error>> {
    let class = |id: u32, name: &str, ascendancies: &[&str]| {
        let ascendancies: Vec<_> = ascendancies
            .iter()
            .map(|name| serde_json::json!({"id": name, "name": name}))
            .collect();
        serde_json::json!({
            "id": id, "name": name, "base_str": 1, "base_dex": 1, "base_int": 1,
            "start_node": id, "ascendancies": ascendancies
        })
    };
    crate::edit_tests::tree_bundle(serde_json::json!({
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "t", "groups": [],
        "classes": [
            class(1, "Marauder", &["Juggernaut", "Berserker"]),
            class(2, "Ranger", &["Deadeye", "Pathfinder"])
        ],
        "nodes": []
    }))
}

fn names(state: &AppState) -> Result<(Option<&str>, Option<&str>), AppError> {
    let meta = &doc(state)?.meta;
    Ok((
        meta.class_name.as_deref(),
        meta.ascend_class_name.as_deref(),
    ))
}

#[test]
fn switching_spec_syncs_class_and_ascendancy_names_and_undo_restores_them() -> TestResult {
    let mut state = state_with(CLASS_XML)?;
    state.load_bundle(class_bundle()?);
    state.set_active_spec(2)?;
    assert_eq!(names(&state)?, (Some("Ranger"), Some("Pathfinder")));

    state.set_active_spec(3)?;
    assert_eq!(names(&state)?, (Some("Ranger"), None));

    state.undo()?;
    state.undo()?;
    assert_eq!(names(&state)?, (Some("Marauder"), Some("Juggernaut")));
    Ok(())
}

#[test]
fn switching_spec_keeps_names_without_loaded_game_data() -> TestResult {
    let mut state = state_with(CLASS_XML)?;
    state.set_active_spec(2)?;
    assert_eq!(names(&state)?, (Some("Marauder"), Some("Juggernaut")));
    Ok(())
}
