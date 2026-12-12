//! Tests for the undo and redo history.

use pob_core::Game;

use super::*;
use crate::GemPick;
use crate::edit_tests::{RICH_XML, doc, state_with, tree_bundle};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD: &str = r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree></PathOfBuilding2>"#;

fn nodes(state: &AppState) -> Result<Vec<u32>, AppError> {
    Ok(doc(state)?.specs[0].nodes.clone())
}

#[test]
fn undoes_and_redoes_several_edits() -> TestResult {
    let mut state = state_with(BUILD)?;
    assert!(!state.can_undo() && !state.can_redo());

    state.toggle_passive_node(2, 0)?;
    state.set_build_header(Some(40), "Sorceress", None, None)?;
    state.update_notes("note".to_owned())?;
    assert!(state.can_undo());

    state.undo()?;
    assert_eq!(doc(&state)?.notes, None);
    state.undo()?;
    assert_eq!(doc(&state)?.meta.level, 10);
    assert_eq!(state.status().active_build.map(|b| b.level), Some(10));
    state.undo()?;
    assert_eq!(nodes(&state)?, vec![1]);
    assert!(!state.can_undo());
    assert!(matches!(state.undo(), Err(AppError::InvalidInput(_))));

    state.redo()?;
    assert_eq!(nodes(&state)?, vec![1, 2]);
    state.redo()?;
    state.redo()?;
    assert_eq!(doc(&state)?.notes.as_deref(), Some("note"));
    assert_eq!(state.status().active_build.map(|b| b.level), Some(40));
    assert!(!state.can_redo());
    assert!(matches!(state.redo(), Err(AppError::InvalidInput(_))));
    Ok(())
}

#[test]
fn a_new_edit_clears_redo() -> TestResult {
    let mut state = state_with(BUILD)?;
    state.toggle_passive_node(2, 0)?;
    state.undo()?;
    assert!(state.can_redo());

    state.allocate_passive_nodes(&[5, 6], 0)?;
    assert!(!state.can_redo());
    assert_eq!(nodes(&state)?, vec![1, 5, 6]);
    Ok(())
}

#[test]
fn a_failed_edit_keeps_build_and_history() -> TestResult {
    let mut state = state_with(BUILD)?;
    state.load_bundle(tests::bundle(Game::Poe2)?);
    state.toggle_passive_node(2, 0)?;
    state.undo()?;
    assert!(state.can_redo());

    assert!(state.allocate_passive_nodes(&[1, 99], 0).is_err());
    assert!(state.set_build_header(Some(5), "", None, None).is_err());
    assert!(state.toggle_skill_group(3).is_err());
    assert!(state.set_config_number("x".to_owned(), f64::NAN).is_err());
    assert_eq!(nodes(&state)?, vec![1]);
    assert!(!state.can_undo());
    assert!(state.can_redo());
    Ok(())
}

#[test]
fn every_edit_kind_is_undoable() -> TestResult {
    let mut state = state_with(BUILD)?;
    let original = doc(&state)?.clone();
    state.add_skill_group(Some("Main".to_owned()), None)?;
    state.add_gem(0, &GemPick::named("Fireball"), 20, 0)?;
    state.toggle_gem(0, 0)?;
    state.remove_gem(0, 0)?;
    state.toggle_skill_group(0)?;
    state.set_skill_group_full_dps(0, true)?;
    state.set_main_socket_group(1)?;
    state.equip_custom_item("Ring 1", "Rarity: RARE\nRing\nIron Ring")?;
    state.unequip_slot("Ring 1")?;
    state.equip_custom_item("Flask 1", "Rarity: NORMAL\nGranite Flask")?;
    state.toggle_flask("Flask 1")?;
    state.unequip_slot("Flask 1")?;
    state.set_config_bool("a".to_owned(), true)?;
    state.set_config_number("b".to_owned(), 2.0)?;
    state.set_config_text("c", "d")?;
    state.remove_skill_group(0)?;

    let mut steps = 0;
    while state.can_undo() {
        state.undo()?;
        steps += 1;
    }
    // Selecting the main group that is already selected changes nothing and is not recorded.
    assert_eq!(steps, 15);
    assert_eq!(doc(&state)?, &original);
    Ok(())
}

#[test]
fn history_is_bounded_and_cleared_by_new_build_and_import() -> TestResult {
    let mut state = state_with(BUILD)?;
    for id in 100..160 {
        state.toggle_passive_node(id, 0)?;
    }
    let mut steps = 0;
    while state.can_undo() {
        state.undo()?;
        steps += 1;
    }
    assert_eq!(steps, 50);
    assert_eq!(nodes(&state)?.len(), 11);

    assert!(state.can_redo());
    state.new_build(Game::Poe1)?;
    assert!(!state.can_undo() && !state.can_redo());

    state.toggle_passive_node(7, 0)?;
    state.import_build(BUILD)?;
    assert!(!state.can_undo());

    assert!(matches!(
        AppState::new().undo(),
        Err(AppError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn switching_game_keeps_the_history() -> TestResult {
    let mut state = state_with(BUILD)?;
    state.toggle_passive_node(7, 0)?;
    state.switch_game(Game::Poe1);
    assert!(state.can_undo());
    state.undo()?;
    assert_eq!(nodes(&state)?, vec![1]);
    Ok(())
}

#[test]
fn an_edit_that_changes_nothing_is_not_recorded() -> TestResult {
    let mut state = state_with(BUILD)?;
    state.allocate_passive_nodes(&[1], 0)?;
    state.allocate_passive_nodes(&[], 0)?;
    state.set_build_header(Some(10), "Sorceress", None, None)?;
    assert!(!state.can_undo());

    state.toggle_passive_node(2, 0)?;
    state.undo()?;
    assert!(state.can_redo());
    state.allocate_passive_nodes(&[1], 0)?;
    assert!(state.can_redo(), "a no-op edit keeps the redo stack");
    Ok(())
}

fn mastery_and_cluster_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let tree = serde_json::json!({
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "t", "groups": [],
        "classes": [{"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10, "base_int": 10,
                     "start_node": 1, "ascendancies": [{"id": "Juggernaut", "name": "Juggernaut"}]}],
        "mastery_effects": {
            "101": ["+50 to maximum Life"],
            "102": ["+30 to Strength"],
            "103": ["+20 to Dexterity"]
        },
        "nodes": [
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "class_start", "ascendancy_name": null,
             "out_edges": [2, 3], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Notable", "kind": "notable", "ascendancy_name": null,
             "out_edges": [4, 6], "in_edges": [1], "stats": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3, "name": "AscStart", "kind": "ascendancy_start", "ascendancy_name": "Juggernaut",
             "out_edges": [5], "in_edges": [1], "stats": [], "grant_passive_points": 0},
            {"id": 4, "name": "Life Mastery", "kind": "mastery", "ascendancy_name": null,
             "out_edges": [], "in_edges": [2], "stats": [], "grant_passive_points": 0,
             "mastery_effect_ids": [101, 102], "unlock_nodes": [], "free_allocate": false},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 5, "name": "Unbreakable", "kind": "notable", "ascendancy_name": "Juggernaut",
             "out_edges": [], "in_edges": [3], "stats": [], "grant_passive_points": 0},
            {"id": 6, "name": "Life Mastery 2", "kind": "mastery", "ascendancy_name": null,
             "out_edges": [], "in_edges": [2], "stats": [], "grant_passive_points": 0,
             "mastery_effect_ids": [101, 102, 103], "unlock_nodes": [], "free_allocate": false}
        ]
    });
    tree_bundle(tree)
}

#[test]
fn sets_mastery_effect_with_undo_redo_and_validates_target() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,4"/></Tree></PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.load_bundle(mastery_and_cluster_bundle()?);

    state.set_mastery_effect(4, Some(101))?;
    assert_eq!(doc(&state)?.specs[0].mastery_effects, vec![(4, 101)]);
    assert!(state.can_undo());

    // Setting the exact same effect does not push a duplicate undo entry.
    state.set_mastery_effect(4, Some(101))?;
    state.set_mastery_effect(4, Some(102))?;
    assert_eq!(doc(&state)?.specs[0].mastery_effects, vec![(4, 102)]);

    state.undo()?;
    assert_eq!(doc(&state)?.specs[0].mastery_effects, vec![(4, 101)]);
    state.undo()?;
    assert_eq!(
        doc(&state)?.specs[0].mastery_effects,
        Vec::<(u32, u32)>::new()
    );
    state.redo()?;
    assert_eq!(doc(&state)?.specs[0].mastery_effects, vec![(4, 101)]);

    state.set_mastery_effect(4, None)?;
    assert_eq!(
        doc(&state)?.specs[0].mastery_effects,
        Vec::<(u32, u32)>::new()
    );

    assert!(matches!(
        state.set_mastery_effect(2, Some(101)),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_mastery_effect(4, Some(999)),
        Err(AppError::InvalidInput(_))
    ));
    state.toggle_passive_node(4, 0)?;
    assert!(matches!(
        state.set_mastery_effect(4, Some(101)),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn counts_passive_ascendancy_and_synthetic_cluster_jewel_nodes() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="80" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,3,4,5,65536,65537,65536"/></Tree>
</PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.load_bundle(mastery_and_cluster_bundle()?);

    assert_eq!(
        state.allocation_counts(None)?,
        AllocationCounts {
            points: 4,
            ascendancy: 1,
            secondary_ascendancy: 0,
            total: 7,
            budget_points: 4,
            max_points: 122,
            max_ascendancy: 8,
            weapon_sets: None,
        }
    );
    Ok(())
}

#[test]
fn deduplicates_mastery_entries_and_rejects_duplicate_effect_across_nodes() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,4,6" masteryEffects="{4,101},{4,102}"/></Tree></PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.load_bundle(mastery_and_cluster_bundle()?);

    state.set_mastery_effect(4, Some(102))?;
    assert_eq!(doc(&state)?.specs[0].mastery_effects, vec![(4, 102)]);

    assert!(matches!(
        state.set_mastery_effect(6, Some(102)),
        Err(AppError::InvalidInput(_))
    ));
    state.set_mastery_effect(6, Some(103))?;
    assert_eq!(
        doc(&state)?.specs[0].mastery_effects,
        vec![(4, 102), (6, 103)]
    );

    // Unallocating node 4 allows node 6 to pick effect 102.
    state.toggle_passive_node(4, 0)?;
    state.set_mastery_effect(6, Some(102))?;
    assert_eq!(doc(&state)?.specs[0].mastery_effects, vec![(6, 102)]);
    Ok(())
}

#[test]
fn allocation_counts_uses_total_as_points_when_tree_is_not_loaded() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="80" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,3,4,65536"/></Tree>
</PathOfBuilding>"#;
    let state = state_with(xml)?;
    assert_eq!(
        state.allocation_counts(None)?,
        AllocationCounts {
            points: 5,
            ascendancy: 0,
            secondary_ascendancy: 0,
            total: 5,
            budget_points: 5,
            max_points: 122,
            max_ascendancy: 8,
            weapon_sets: None,
        }
    );
    Ok(())
}

#[test]
fn toggle_flask_validates_slots_and_supports_undo_redo() -> TestResult {
    assert!(matches!(
        AppState::new().toggle_flask("Flask 1"),
        Err(AppError::NoActiveBuild)
    ));

    let xml = r#"<PathOfBuilding><Build level="80" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
  <Item id="1">Rarity: NORMAL
Granite Flask</Item>
  <Item id="2">Rarity: RARE
Iron Ring</Item>
  <Item id="3">Rarity: NORMAL
Prismatic Tincture</Item>
  <ItemSet id="1">
    <Slot name="Flask 1" itemId="1" active="true"/>
    <Slot name="Flask 2" itemId="0" active="false"/>
    <Slot name="Ring 1" itemId="2" active="true"/>
    <Slot name="Tincture 1" itemId="3" active="false"/>
  </ItemSet>
</Items></PathOfBuilding>"#;
    let mut state = state_with(xml)?;

    assert!(!state.toggle_flask("Flask 1")?);
    assert!(!doc(&state)?.item_sets[0].slots[0].active);

    state.undo()?;
    assert!(doc(&state)?.item_sets[0].slots[0].active);
    state.redo()?;
    assert!(!doc(&state)?.item_sets[0].slots[0].active);

    for invalid in [
        "",
        "   ",
        "Ring 1",
        "Belt",
        "Flask 9",
        "Tincture 1",
        "Charm 1",
    ] {
        assert!(matches!(
            state.toggle_flask(invalid),
            Err(AppError::InvalidInput(_))
        ));
    }
    for missing in ["Flask 2", "Flask 5"] {
        assert!(matches!(
            state.toggle_flask(missing),
            Err(AppError::NotFound(_))
        ));
    }
    Ok(())
}

#[test]
fn remove_gem_validates_indexes_and_supports_undo_redo() -> TestResult {
    assert!(matches!(
        AppState::new().remove_gem(0, 0),
        Err(AppError::NoActiveBuild)
    ));

    let mut state = state_with(BUILD)?;
    state.add_skill_group(Some("Main".to_owned()), None)?;
    state.add_gem(0, &GemPick::named("Cleave"), 20, 0)?;
    state.add_gem(0, &GemPick::named("Melee Physical Damage"), 20, 20)?;

    state.remove_gem(0, 0)?;
    let gems = &doc(&state)?.skill_sets[0].groups[0].gems;
    assert_eq!(gems.len(), 1);
    assert_eq!(gems[0].name_spec, "Melee Physical Damage");

    state.undo()?;
    let gems = &doc(&state)?.skill_sets[0].groups[0].gems;
    assert_eq!(gems.len(), 2);
    assert_eq!(gems[0].name_spec, "Cleave");

    state.redo()?;
    assert_eq!(doc(&state)?.skill_sets[0].groups[0].gems.len(), 1);

    assert!(matches!(state.remove_gem(0, 5), Err(AppError::NotFound(_))));
    assert!(matches!(state.remove_gem(3, 0), Err(AppError::NotFound(_))));
    Ok(())
}

#[test]
fn sets_clears_and_undoes_imbued_support() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    let imbued = |state: &AppState, index: usize| -> Result<Option<String>, AppError> {
        Ok(doc(state)?.skill_sets[0].groups[index]
            .imbued_support
            .clone())
    };
    assert_eq!(imbued(&state, 1)?, None);

    state.set_imbued_support(1, Some("  Arrogance ".to_owned()))?;
    assert_eq!(imbued(&state, 1)?.as_deref(), Some("Arrogance"));
    state.set_imbued_support(1, Some("Cruelty".to_owned()))?;
    assert_eq!(imbued(&state, 1)?.as_deref(), Some("Cruelty"));
    state.set_imbued_support(1, Some("  ".to_owned()))?;
    assert_eq!(imbued(&state, 1)?, None);

    state.undo()?;
    assert_eq!(imbued(&state, 1)?.as_deref(), Some("Cruelty"));
    state.undo()?;
    assert_eq!(imbued(&state, 1)?.as_deref(), Some("Arrogance"));
    state.redo()?;
    assert_eq!(imbued(&state, 1)?.as_deref(), Some("Cruelty"));
    Ok(())
}

#[test]
fn imbued_support_follows_the_upstream_slot_rules() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    let invalid = |result: Result<(), AppError>| matches!(result, Err(AppError::InvalidInput(_)));
    // Group 0 already has an imbued support, so no other group of its slot can take one.
    state.add_skill_group(None, Some("Weapon 1".to_owned()))?;
    assert!(invalid(
        state.set_imbued_support(2, Some("Arrogance".to_owned()))
    ));
    // A group without a slot cannot take one, but it can be cleared.
    state.add_skill_group(None, None)?;
    assert!(invalid(
        state.set_imbued_support(3, Some("Arrogance".to_owned()))
    ));
    state.set_imbued_support(3, None)?;
    // Clearing the first group frees the slot.
    state.set_imbued_support(0, None)?;
    state.set_imbued_support(2, Some("Arrogance".to_owned()))?;
    assert!(matches!(
        state.set_imbued_support(9, None),
        Err(AppError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn imbued_support_is_poe1_only_and_needs_a_build() -> TestResult {
    let mut poe2 = state_with(
        r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill slot="Weapon 1" enabled="true"/></SkillSet></Skills>
</PathOfBuilding2>"#,
    )?;
    assert!(matches!(
        poe2.set_imbued_support(0, Some("Arrogance".to_owned())),
        Err(AppError::InvalidInput(_))
    ));
    assert!(!poe2.can_undo());
    assert!(matches!(
        AppState::new().set_imbued_support(0, None),
        Err(AppError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn tracks_dirty_state_and_active_build_name_across_edits_saves_and_resets() -> TestResult {
    let empty = AppState::new();
    assert!(!empty.is_dirty());
    assert_eq!(empty.active_build_name(), None);

    let mut state = state_with(BUILD)?;
    assert!(!state.is_dirty());
    assert_eq!(state.active_build_name(), None);

    state.toggle_passive_node(2, 0)?;
    assert!(state.is_dirty());

    state.undo()?;
    assert!(
        !state.is_dirty(),
        "undoing back to clean state clears dirty"
    );

    state.redo()?;
    assert!(state.is_dirty(), "redoing past clean state marks dirty");

    state.mark_saved("my-sorc");
    assert!(!state.is_dirty());
    assert_eq!(state.active_build_name(), Some("my-sorc"));

    // Undoing before the saved checkpoint is also a change from the saved snapshot.
    state.undo()?;
    assert!(state.is_dirty());
    assert_eq!(state.active_build_name(), Some("my-sorc"));
    state.redo()?;
    assert!(!state.is_dirty());

    state.import_build(BUILD)?;
    assert!(!state.is_dirty());
    assert_eq!(state.active_build_name(), None);

    state.mark_saved("before-new");
    state.toggle_passive_node(2, 0)?;
    assert!(state.is_dirty());
    state.new_build(Game::Poe1)?;
    assert!(!state.is_dirty());
    assert_eq!(state.active_build_name(), None);
    Ok(())
}

#[test]
fn saved_snapshot_keeps_later_edits_dirty() -> TestResult {
    let mut state = state_with(BUILD)?;
    let snapshot = state.save_snapshot()?;
    state.toggle_passive_node(2, 0)?;

    assert!(state.mark_saved_snapshot("snap", &snapshot));
    assert!(state.is_dirty(), "an edit after the snapshot stays unsaved");
    assert_eq!(state.active_build_name(), Some("snap"));
    state.undo()?;
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn saved_snapshot_does_not_label_a_replacement_build() -> TestResult {
    let mut state = state_with(BUILD)?;
    let imported = state.save_snapshot()?;
    state.new_build(Game::Poe1)?;
    state.toggle_passive_node(2, 0)?;
    let dirty = state.is_dirty();

    assert!(!state.mark_saved_snapshot("old", &imported));
    assert_eq!(state.active_build_name(), None);
    assert_eq!(state.is_dirty(), dirty);

    let created = state.save_snapshot()?;
    state.import_build(BUILD)?;
    assert!(!state.mark_saved_snapshot("new", &created));
    assert_eq!(state.active_build_name(), None);
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn forgetting_the_active_saved_name_makes_the_build_unsaved() -> TestResult {
    let mut state = state_with(BUILD)?;
    state.mark_saved("alpha");

    state.forget_saved(SavedKind::Build, "other");
    assert_eq!(state.active_build_name(), Some("alpha"));
    assert!(!state.is_dirty());

    state.forget_saved(SavedKind::Build, "alpha");
    assert_eq!(state.active_build_name(), None);
    assert!(state.is_dirty());
    Ok(())
}
