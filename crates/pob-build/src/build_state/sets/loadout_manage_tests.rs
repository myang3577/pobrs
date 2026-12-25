//! Tests for creating, renaming, copying, customizing, deleting, and reordering loadouts.

use pob_core::Game;

use crate::tests::edit::doc;
use crate::tests::game_data;
use crate::{BuildError, BuildState, LoadoutEdit, loadout_spec_info, named_loadouts};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BASE_XML: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1,2"/></Tree>
  <Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Cleave" level="20" enabled="true" count="1"/></Skill></SkillSet></Skills>
  <Items activeItemSet="1"><ItemSet id="1"/></Items>
  <Config activeConfigSet="1"><ConfigSet id="1"><Input name="usePowerCharges" boolean="true"/></ConfigSet></Config>
</PathOfBuilding>"#;

fn loaded_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(BASE_XML)?;
    Ok(state)
}

fn loadout_names(state: &BuildState) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(named_loadouts(doc(state)?)
        .into_iter()
        .map(|l| l.name)
        .collect())
}

#[test]
fn creates_renames_copies_and_deletes_loadouts_in_single_undo_steps() -> TestResult {
    let mut state = loaded_state()?;
    assert_eq!(loadout_names(&state)?, ["Default"]);

    // New loadout creates all 4 sets and activates them.
    state.edit_loadout(LoadoutEdit::New {
        name: "Bossing".to_owned(),
    })?;
    assert_eq!(loadout_names(&state)?, ["Default", "Bossing"]);
    let current = doc(&state)?;
    assert_eq!(current.active_spec, 2);
    assert_eq!(current.specs.len(), 2);
    assert_eq!(current.item_sets.len(), 2);
    assert_eq!(current.skill_sets.len(), 2);
    assert_eq!(current.config_sets.len(), 2);
    assert_eq!(
        current.skill_sets[1].groups,
        [] as [pob_core::build_xml::SkillGroup; 0]
    );

    // Undo reverts all 4 sets at once.
    state.undo()?;
    assert_eq!(loadout_names(&state)?, ["Default"]);
    assert_eq!(doc(&state)?.specs.len(), 1);
    state.redo()?;

    // Copy loadout deep-clones the source sets.
    state.edit_loadout(LoadoutEdit::Copy {
        source_name: "Default".to_owned(),
        new_name: "Mapping".to_owned(),
    })?;
    assert_eq!(loadout_names(&state)?, ["Default", "Bossing", "Mapping"]);
    assert_eq!(doc(&state)?.active_spec, 3);
    assert_eq!(doc(&state)?.skill_sets[2].groups.len(), 1);
    assert_eq!(doc(&state)?.config_sets[2].inputs.len(), 1);

    // Rename updates all 4 sets.
    state.edit_loadout(LoadoutEdit::Rename {
        loadout_name: "Mapping".to_owned(),
        new_name: "Clear".to_owned(),
    })?;
    assert_eq!(loadout_names(&state)?, ["Default", "Bossing", "Clear"]);
    assert_eq!(doc(&state)?.specs[2].title.as_deref(), Some("Clear"));
    assert_eq!(doc(&state)?.item_sets[2].title.as_deref(), Some("Clear"));

    // Delete removes the loadout and activates the previous loadout.
    state.edit_loadout(LoadoutEdit::Delete {
        loadout_name: "Clear".to_owned(),
    })?;
    assert_eq!(loadout_names(&state)?, ["Default", "Bossing"]);
    assert_eq!(doc(&state)?.active_spec, 2);
    Ok(())
}

#[test]
fn custom_loadout_mixes_new_and_copied_sets() -> TestResult {
    let mut state = loaded_state()?;
    state.edit_loadout(LoadoutEdit::Custom {
        name: "Hybrid".to_owned(),
        tree_spec: Some(1),
        item_set: None,
        skill_set: Some(1),
        config_set: None,
    })?;
    let current = doc(&state)?;
    assert_eq!(loadout_names(&state)?, ["Default", "Hybrid"]);
    assert_eq!(current.active_spec, 2);
    assert_eq!(current.specs[1].nodes, current.specs[0].nodes);
    assert_eq!(current.skill_sets[1].groups.len(), 1);
    assert_eq!(
        current.config_sets[1].inputs,
        [] as [pob_core::build_xml::ConfigInput; 0]
    );
    Ok(())
}

#[test]
fn reorders_loadouts_while_preserving_unmatched_specs_and_active_spec() -> TestResult {
    let mut state = loaded_state()?;
    state.create_set(
        crate::SetKind::TreeSpec,
        Some("Unmatched".to_owned()),
        false,
    )?;
    state.edit_loadout(LoadoutEdit::New {
        name: "Second".to_owned(),
    })?;
    state.edit_loadout(LoadoutEdit::New {
        name: "Third".to_owned(),
    })?;
    // Specs are: [Default (1), Unmatched (2), Second (3), Third (4)]; active is Third (4).
    assert_eq!(loadout_names(&state)?, ["Default", "Second", "Third"]);
    assert_eq!(doc(&state)?.active_spec, 4);

    // Move Third (loadout pos 3) to pos 1.
    state.edit_loadout(LoadoutEdit::Reorder { from: 3, to: 1 })?;
    let titles: Vec<_> = doc(&state)?
        .specs
        .iter()
        .map(|s| s.title.as_deref().unwrap_or("Default"))
        .collect();
    assert_eq!(titles, ["Third", "Unmatched", "Default", "Second"]);
    assert_eq!(doc(&state)?.active_spec, 1);
    assert_eq!(loadout_names(&state)?, ["Third", "Default", "Second"]);
    Ok(())
}

#[test]
fn reorder_keeps_every_spec_when_specs_that_are_not_adjacent_share_a_title() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(
        r#"<PathOfBuilding>
  <Build level="30" className="Marauder"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/><Spec treeVersion="3_30" title="Boss" classId="1" nodes="1"/><Spec treeVersion="3_30" classId="1" nodes="2"/></Tree>
  <Items activeItemSet="1"><ItemSet id="1"/><ItemSet id="2" title="Boss"/></Items>
  <Skills activeSkillSet="1"><SkillSet id="1"/></Skills>
  <Config activeConfigSet="1"><ConfigSet id="1"/></Config>
</PathOfBuilding>"#,
    )?;
    assert_eq!(loadout_names(&state)?, ["Default", "Boss"]);

    state.edit_loadout(LoadoutEdit::Reorder { from: 2, to: 1 })?;
    let specs: Vec<_> = doc(&state)?
        .specs
        .iter()
        .map(|spec| {
            (
                spec.title.as_deref().unwrap_or("Default"),
                spec.nodes.clone(),
            )
        })
        .collect();
    assert_eq!(
        specs,
        [
            ("Boss", vec![1]),
            ("Default", vec![1]),
            ("Default", vec![2])
        ]
    );
    assert_eq!(loadout_names(&state)?, ["Boss", "Default"]);
    Ok(())
}

#[test]
fn rejects_duplicate_blank_unknown_and_last_loadout_delete() -> TestResult {
    let mut state = loaded_state()?;
    assert!(matches!(
        state.edit_loadout(LoadoutEdit::New {
            name: "  ".to_owned(),
        }),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.edit_loadout(LoadoutEdit::New {
            name: "Default".to_owned(),
        }),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.edit_loadout(LoadoutEdit::Delete {
            loadout_name: "Default".to_owned(),
        }),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.edit_loadout(LoadoutEdit::Copy {
            source_name: "Missing".to_owned(),
            new_name: "Other".to_owned(),
        }),
        Err(BuildError::NotFound(_))
    ));
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn loadout_spec_info_reports_class_label_and_points() -> TestResult {
    let state = loaded_state()?;
    let info = loadout_spec_info(doc(&state)?, state.game_data(Game::Poe1), 1);
    assert_eq!(info.0, "Marauder");
    assert_eq!(info.1, 2);
    Ok(())
}

fn assert_active_loadout(state: &BuildState, expected_name: &str) -> TestResult {
    let current = doc(state)?;
    let active = named_loadouts(current)
        .into_iter()
        .find(|loadout| {
            current.active_spec == loadout.tree_spec
                && current.active_item_set == loadout.item_set
                && current.active_skill_set == loadout.skill_set
                && current.active_config_set == loadout.config_set
        })
        .ok_or("no active loadout")?;
    assert_eq!(active.name, expected_name);
    let spec_idx = usize::try_from(current.active_spec)? - 1;
    assert_eq!(
        current.specs[spec_idx].title.as_deref(),
        Some(expected_name)
    );
    assert_eq!(
        current
            .item_sets
            .iter()
            .find(|set| set.id == current.active_item_set)
            .and_then(|set| set.title.as_deref()),
        Some(expected_name)
    );
    assert_eq!(
        current
            .skill_sets
            .iter()
            .find(|set| set.id == current.active_skill_set)
            .and_then(|set| set.title.as_deref()),
        Some(expected_name)
    );
    assert_eq!(
        current
            .config_sets
            .iter()
            .find(|set| set.id == current.active_config_set)
            .and_then(|set| set.title.as_deref()),
        Some(expected_name)
    );
    Ok(())
}

#[test]
fn manages_linked_loadouts_without_losing_active_selection() -> TestResult {
    let mut state = loaded_state()?;
    state.edit_loadout(LoadoutEdit::Copy {
        source_name: "Default".to_owned(),
        new_name: "Copy {1}".to_owned(),
    })?;
    assert_active_loadout(&state, "Copy {1}")?;

    let mut state = loaded_state()?;
    state.edit_loadout(LoadoutEdit::Custom {
        name: "Custom {1}".to_owned(),
        tree_spec: None,
        item_set: None,
        skill_set: None,
        config_set: None,
    })?;
    assert_active_loadout(&state, "Custom {1}")?;

    let mut state = loaded_state()?;
    state.edit_loadout(LoadoutEdit::New {
        name: "Leveling".to_owned(),
    })?;
    state.edit_loadout(LoadoutEdit::New {
        name: "Boss {1}".to_owned(),
    })?;
    state.edit_loadout(LoadoutEdit::Delete {
        loadout_name: "Leveling".to_owned(),
    })?;
    assert!(!loadout_names(&state)?.iter().any(|name| name == "Leveling"));
    assert_active_loadout(&state, "Boss {1}")?;
    Ok(())
}
