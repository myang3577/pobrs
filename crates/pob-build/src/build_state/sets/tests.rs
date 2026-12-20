//! Tests for switching sets and weapon swap, including undo and redo.

use crate::tests::edit::{doc, state_with};
use crate::{BuildError, BuildState, SetKind};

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
            Err(BuildError::NotFound(_))
        ));
    }
    assert!(matches!(
        state.set_active_item_set(2),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.set_active_skill_set(2),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.set_active_config_set(3),
        Err(BuildError::NotFound(_))
    ));
    assert_eq!(doc(&state)?.active_spec, 1);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn weapon_set_selection_sets_the_active_item_set_only() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    state.set_active_item_set(3)?;
    state.set_weapon_set(2)?;
    let swapped = doc(&state)?;
    assert_eq!(swapped.item_sets[1].weapon_set, 2);
    assert_eq!(swapped.item_sets[0].weapon_set, 1);

    state.undo()?;
    assert_eq!(doc(&state)?.item_sets[1].weapon_set, 1);
    Ok(())
}

#[test]
fn edits_need_an_active_build() {
    let mut state = BuildState::new();
    assert!(matches!(
        state.set_active_spec(1),
        Err(BuildError::NoActiveBuild)
    ));
    assert!(matches!(
        state.set_weapon_set(2),
        Err(BuildError::NoActiveBuild)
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

fn class_data() -> Result<crate::GameData, Box<dyn std::error::Error>> {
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
    crate::tests::edit::tree_data(serde_json::json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "t", "groups": [],
        "classes": [
            class(1, "Marauder", &["Juggernaut", "Berserker"]),
            class(2, "Ranger", &["Deadeye", "Pathfinder"])
        ],
        "nodes": [
            {
                "mastery_effect_ids": [], "free_allocate": false,
                "id": 1, "name": "Marauder Start", "kind": "class_start",
                "ascendancy_name": null, "class_start_index": 1, "group_id": null,
                "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
                "stats": [], "grant_passive_points": 0, "unlock_nodes": []
            },
            {
                "mastery_effect_ids": [], "free_allocate": false,
                "id": 101, "name": "Juggernaut", "kind": "ascendancy_start",
                "ascendancy_name": "Juggernaut", "class_start_index": null, "group_id": null,
                "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
                "stats": [], "grant_passive_points": 0, "unlock_nodes": []
            }
        ]
    }))
}

fn names(state: &BuildState) -> Result<(Option<&str>, Option<&str>), BuildError> {
    let meta = &doc(state)?.meta;
    Ok((
        meta.class_name.as_deref(),
        meta.ascend_class_name.as_deref(),
    ))
}

fn class_state_on_spec_two() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = state_with(CLASS_XML)?;
    state.load_game_data(class_data()?);
    state.set_active_spec(2)?;
    assert_eq!(names(&state)?, (Some("Ranger"), Some("Pathfinder")));
    Ok(state)
}

#[test]
fn switching_spec_syncs_class_and_ascendancy_names_and_undo_restores_them() -> TestResult {
    let mut state = class_state_on_spec_two()?;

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

const SINGLE_SET_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder"/>
  <Tree activeSpec="1"><Spec title="Starter" classId="1" treeVersion="3_30" nodes="1,2"/></Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1" title="Main"><Skill slot="Weapon 1" enabled="true"><Gem nameSpec="Cleave"/></Skill></SkillSet>
  </Skills>
  <Items activeItemSet="1">
    <ItemSet id="1" title="Gear"><Slot name="Ring 1" itemId="1"/></ItemSet>
  </Items>
  <Config activeConfigSet="1">
    <ConfigSet id="1" title="Mapping"><Input name="usePowerCharges" boolean="true"/></ConfigSet>
  </Config>
</PathOfBuilding>"#;

#[test]
fn creates_and_activates_new_sets_for_all_four_kinds() -> TestResult {
    let mut state = state_with(SINGLE_SET_XML)?;
    let spec_id = state.create_set(SetKind::TreeSpec, Some("Endgame".to_owned()), true)?;
    let item_id = state.create_set(SetKind::ItemSet, Some("Boss Gear".to_owned()), true)?;
    let skill_id = state.create_set(SetKind::SkillSet, None, false)?;
    let cfg_id = state.create_set(SetKind::ConfigSet, Some("  Uber  ".to_owned()), true)?;

    assert_eq!((spec_id, item_id, skill_id, cfg_id), (2, 2, 2, 2));
    let edited = doc(&state)?;
    assert_eq!(edited.active_spec, 2);
    assert_eq!(edited.specs[1].title.as_deref(), Some("Endgame"));
    assert_eq!(edited.specs[1].tree_version.as_deref(), Some("3_30"));
    assert_eq!(edited.active_item_set, 2);
    assert_eq!(edited.item_sets[1].title.as_deref(), Some("Boss Gear"));
    assert_eq!(edited.active_skill_set, 1, "activate=false keeps active");
    assert_eq!(edited.skill_sets[1].title, None);
    assert_eq!(edited.active_config_set, 2);
    assert_eq!(edited.config_sets[1].title.as_deref(), Some("Uber"));
    Ok(())
}

#[test]
fn duplicates_sets_deeply_with_default_and_custom_titles() -> TestResult {
    let mut state = state_with(SINGLE_SET_XML)?;
    let spec_copy = state.duplicate_set(SetKind::TreeSpec, 1, None, true)?;
    let item_copy = state.duplicate_set(SetKind::ItemSet, 1, Some("Bossing".to_owned()), true)?;
    let skill_copy = state.duplicate_set(SetKind::SkillSet, 1, None, true)?;
    let cfg_copy = state.duplicate_set(SetKind::ConfigSet, 1, None, true)?;

    assert_eq!((spec_copy, item_copy, skill_copy, cfg_copy), (2, 2, 2, 2));
    let edited = doc(&state)?;
    assert_eq!(edited.specs[1].title.as_deref(), Some("Starter (Copy)"));
    assert_eq!(edited.specs[1].nodes, vec![1, 2]);
    assert_eq!(edited.item_sets[1].title.as_deref(), Some("Bossing"));
    assert_eq!(edited.item_sets[1].slots.len(), 1);
    assert_eq!(edited.skill_sets[1].title.as_deref(), Some("Main (Copy)"));
    assert_eq!(edited.skill_sets[1].groups.len(), 1);
    assert_eq!(
        edited.config_sets[1].title.as_deref(),
        Some("Mapping (Copy)")
    );
    assert_eq!(edited.config_sets[1].inputs.len(), 1);
    Ok(())
}

#[test]
fn renames_sets_and_rejects_blank_titles_or_missing_ids() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    for (kind, id, next) in [
        (SetKind::TreeSpec, 1, "Leveling"),
        (SetKind::ItemSet, 3, "Swapped"),
        (SetKind::SkillSet, 5, "Single Target"),
        (SetKind::ConfigSet, 2, "Pinnacle"),
    ] {
        state.rename_set(kind, id, format!(" {next} "))?;
    }
    let edited = doc(&state)?;
    assert_eq!(edited.specs[0].title.as_deref(), Some("Leveling"));
    assert_eq!(edited.item_sets[1].title.as_deref(), Some("Swapped"));
    assert_eq!(edited.skill_sets[1].title.as_deref(), Some("Single Target"));
    assert_eq!(edited.config_sets[1].title.as_deref(), Some("Pinnacle"));

    assert!(matches!(
        state.rename_set(SetKind::ItemSet, 1, "   ".to_owned()),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.rename_set(SetKind::SkillSet, 99, "Valid".to_owned()),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn deletes_active_set_with_fallback_and_rejects_deleting_last_set() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    state.set_active_spec(2)?;
    state.set_active_item_set(3)?;
    state.set_active_skill_set(5)?;
    state.set_active_config_set(2)?;

    state.delete_set(SetKind::TreeSpec, 2)?;
    state.delete_set(SetKind::ItemSet, 3)?;
    state.delete_set(SetKind::SkillSet, 5)?;
    state.delete_set(SetKind::ConfigSet, 2)?;

    let after = doc(&state)?;
    assert_eq!(
        (
            after.active_spec,
            after.active_item_set,
            after.active_skill_set,
            after.active_config_set
        ),
        (1, 1, 1, 1)
    );
    assert_eq!(
        (
            after.specs.len(),
            after.item_sets.len(),
            after.skill_sets.len(),
            after.config_sets.len()
        ),
        (1, 1, 1, 1)
    );

    for kind in [
        SetKind::TreeSpec,
        SetKind::ItemSet,
        SetKind::SkillSet,
        SetKind::ConfigSet,
    ] {
        assert!(matches!(
            state.delete_set(kind, 1),
            Err(BuildError::InvalidInput(_))
        ));
    }

    // Undo restores the deleted active config set.
    state.undo()?;
    let restored = doc(&state)?;
    assert_eq!(restored.config_sets.len(), 2);
    assert_eq!(restored.active_config_set, 2);
    state.redo()?;
    assert_eq!(doc(&state)?.config_sets.len(), 1);
    Ok(())
}

#[test]
fn deleting_earlier_tree_spec_preserves_active_spec_and_deleting_active_syncs_class() -> TestResult
{
    let mut state = class_state_on_spec_two()?;

    // Deleting spec 1 while spec 2 is active shifts active to 1 and keeps Ranger/Pathfinder.
    state.delete_set(SetKind::TreeSpec, 1)?;
    assert_eq!(doc(&state)?.active_spec, 1);
    assert_eq!(names(&state)?, (Some("Ranger"), Some("Pathfinder")));

    // Deleting active spec 1 falls back to the remaining spec (Ranger/None).
    state.delete_set(SetKind::TreeSpec, 1)?;
    assert_eq!(doc(&state)?.active_spec, 1);
    assert_eq!(names(&state)?, (Some("Ranger"), None));
    Ok(())
}

#[test]
fn deleting_active_third_set_activates_previous_middle_set() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    let spec3 = state.create_set(SetKind::TreeSpec, Some("Third".to_owned()), true)?;
    let item3 = state.create_set(SetKind::ItemSet, Some("Third".to_owned()), true)?;
    let skill3 = state.create_set(SetKind::SkillSet, Some("Third".to_owned()), true)?;
    let cfg3 = state.create_set(SetKind::ConfigSet, Some("Third".to_owned()), true)?;
    assert_eq!((spec3, item3, skill3, cfg3), (3, 4, 6, 3));

    state.delete_set(SetKind::TreeSpec, spec3)?;
    state.delete_set(SetKind::ItemSet, item3)?;
    state.delete_set(SetKind::SkillSet, skill3)?;
    state.delete_set(SetKind::ConfigSet, cfg3)?;

    let after = doc(&state)?;
    assert_eq!(
        (
            after.active_spec,
            after.active_item_set,
            after.active_skill_set,
            after.active_config_set
        ),
        (2, 3, 5, 2)
    );
    Ok(())
}

#[test]
fn new_tree_spec_uses_latest_version_and_preserves_ascendancy() -> TestResult {
    let xml = r#"<PathOfBuilding>
      <Build level="80" className="Marauder" ascendClassName="Juggernaut"/>
      <Tree activeSpec="1">
        <Spec classId="1" ascendClassId="1" secondaryAscendClassId="2"
              ascendancyInternalId="Marauder1" treeVersion="3_25" nodes="1,101"/>
      </Tree>
    </PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.load_game_data(class_data()?);

    let new_id = state.create_set(SetKind::TreeSpec, Some("Latest".to_owned()), true)?;
    assert_eq!(new_id, 2);
    assert_eq!(names(&state)?, (Some("Marauder"), Some("Juggernaut")));

    let spec = &doc(&state)?.specs[1];
    assert_eq!(spec.tree_version.as_deref(), Some("3_30"));
    assert_eq!(spec.class_id, Some(1));
    assert_eq!(spec.ascend_class_id, Some(1));
    assert_eq!(spec.secondary_ascend_class_id, 2);
    assert_eq!(spec.ascendancy_internal_id.as_deref(), Some("Marauder1"));
    assert_eq!(spec.nodes, vec![1, 101]);
    Ok(())
}

#[test]
fn tree_spec_create_and_delete_undo_and_redo_restore_active_and_names() -> TestResult {
    let mut state = class_state_on_spec_two()?;

    let created = state.create_set(SetKind::TreeSpec, Some("Boss".to_owned()), true)?;
    assert_eq!(created, 4);
    assert_eq!(doc(&state)?.active_spec, 4);
    assert_eq!(names(&state)?, (Some("Ranger"), Some("Pathfinder")));

    state.undo()?;
    assert_eq!(doc(&state)?.specs.len(), 3);
    assert_eq!(doc(&state)?.active_spec, 2);
    assert_eq!(names(&state)?, (Some("Ranger"), Some("Pathfinder")));

    state.redo()?;
    assert_eq!(doc(&state)?.specs.len(), 4);
    assert_eq!(doc(&state)?.active_spec, 4);

    // Delete active spec 4 -> activates previous spec 3 (Ranger/None); undo restores spec 4.
    state.delete_set(SetKind::TreeSpec, 4)?;
    assert_eq!(doc(&state)?.active_spec, 3);
    assert_eq!(names(&state)?, (Some("Ranger"), None));

    state.undo()?;
    assert_eq!(doc(&state)?.specs.len(), 4);
    assert_eq!(doc(&state)?.active_spec, 4);
    assert_eq!(names(&state)?, (Some("Ranger"), Some("Pathfinder")));

    state.redo()?;
    assert_eq!(doc(&state)?.specs.len(), 3);
    assert_eq!(doc(&state)?.active_spec, 3);
    assert_eq!(names(&state)?, (Some("Ranger"), None));
    Ok(())
}

#[test]
fn moving_a_tree_spec_keeps_the_active_one() -> TestResult {
    let mut state = state_with(SETS_XML)?;
    state.create_set(SetKind::TreeSpec, Some("Third".to_owned()), false)?;
    let order = |state: &BuildState| -> Result<(Vec<usize>, u32), Box<dyn std::error::Error>> {
        let build = doc(state)?;
        // The specs have 2, 3, and 0 nodes.
        let sizes = build.specs.iter().map(|spec| spec.nodes.len()).collect();
        Ok((sizes, build.active_spec))
    };
    state.set_active_spec(2)?;
    for (from, to, expected) in [
        (1, 3, (vec![3, 0, 2], 1)),
        (3, 1, (vec![2, 3, 0], 2)),
        (2, 3, (vec![2, 0, 3], 3)),
        (3, 2, (vec![2, 3, 0], 2)),
        (1, 1, (vec![2, 3, 0], 2)),
    ] {
        state.move_set(SetKind::TreeSpec, from, to)?;
        assert_eq!(order(&state)?, expected, "{from} to {to}");
    }
    state.undo()?;
    assert_eq!(order(&state)?, (vec![2, 0, 3], 3));
    for (from, to) in [(0, 1), (1, 4)] {
        assert!(matches!(
            state.move_set(SetKind::TreeSpec, from, to),
            Err(BuildError::NotFound(_))
        ));
    }
    Ok(())
}
