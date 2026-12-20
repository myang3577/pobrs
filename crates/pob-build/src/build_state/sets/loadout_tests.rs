//! Tests for loadout switching and for tree spec and build comparison.

use pob_core::Game;

use crate::tests::edit::doc;
use crate::tests::game_data;
use crate::{BuildError, BuildState, DiffKind, LoadoutSelection, evaluate_build};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];

/// A build with two of each set. The second spec allocates node 2 and has another class.
fn loadout_xml(game: Game) -> String {
    let (root, class, other_class, tree) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", 3, "3_30"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", 8, "0_5"),
    };
    format!(
        r#"<{root}>
  <Build level="30" className="{class}" mainSocketGroup="1"/>
  <Tree activeSpec="1">
    <Spec treeVersion="{tree}" classId="1" nodes="1"/>
    <Spec treeVersion="{tree}" classId="{other_class}" nodes="1,2"/>
  </Tree>
  <Skills activeSkillSet="1"><SkillSet id="1"/><SkillSet id="5"/></Skills>
  <Items activeItemSet="1"><ItemSet id="1"/><ItemSet id="3"/></Items>
  <Config activeConfigSet="1">
    <ConfigSet id="1"/>
    <ConfigSet id="2"><Input name="usePowerCharges" boolean="true"/></ConfigSet>
  </Config>
</{root}>"#
    )
}

fn loaded_state(game: Game) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(game)?);
    state.import_build(&loadout_xml(game))?;
    Ok(state)
}

const ALL_SETS: LoadoutSelection = LoadoutSelection {
    tree_spec: Some(2),
    item_set: Some(3),
    skill_set: Some(5),
    config_set: Some(2),
};

const CURRENT_SETS: LoadoutSelection = LoadoutSelection {
    tree_spec: Some(1),
    item_set: Some(1),
    skill_set: Some(1),
    config_set: Some(1),
};

fn active_ids(state: &BuildState) -> Result<(u32, u32, u32, u32), BuildError> {
    let doc = doc(state)?;
    Ok((
        doc.active_spec,
        doc.active_item_set,
        doc.active_skill_set,
        doc.active_config_set,
    ))
}

#[test]
fn switches_all_sets_in_one_undoable_edit() -> TestResult {
    for game in GAMES {
        let mut state = loaded_state(game)?;
        let class = doc(&state)?.meta.class_name.clone();
        let output = state.switch_loadout(ALL_SETS)?;
        assert_eq!(output.map(|out| out.game), Some(game));
        assert_eq!(active_ids(&state)?, (2, 3, 5, 2));
        assert_ne!(
            doc(&state)?.meta.class_name,
            class,
            "class follows the spec"
        );
        assert!(state.is_dirty());

        state.undo()?;
        assert_eq!(active_ids(&state)?, (1, 1, 1, 1));
        assert_eq!(doc(&state)?.meta.class_name, class);
        assert!(!state.can_undo(), "one switch is one undo entry");
        assert!(!state.is_dirty());
        state.redo()?;
        assert_eq!(active_ids(&state)?, (2, 3, 5, 2));
    }
    Ok(())
}

#[test]
fn rejects_an_unknown_set_without_partial_changes() -> TestResult {
    let mut state = loaded_state(Game::Poe1)?;
    let before = doc(&state)?.clone();
    let invalid = [
        LoadoutSelection {
            tree_spec: Some(0),
            ..ALL_SETS
        },
        LoadoutSelection {
            tree_spec: Some(3),
            ..ALL_SETS
        },
        LoadoutSelection {
            item_set: Some(2),
            ..ALL_SETS
        },
        LoadoutSelection {
            skill_set: Some(2),
            ..ALL_SETS
        },
        LoadoutSelection {
            config_set: Some(3),
            ..ALL_SETS
        },
    ];
    for selection in invalid {
        let result = state.switch_loadout(selection);
        assert!(
            matches!(result, Err(BuildError::NotFound(_))),
            "{selection:?}"
        );
        assert_eq!(doc(&state)?, &before);
        assert!(!state.can_undo() && !state.is_dirty());
    }
    let result = BuildState::new().switch_loadout(ALL_SETS);
    assert!(matches!(result, Err(BuildError::NoActiveBuild)));
    Ok(())
}

#[test]
fn unchanged_selection_records_no_edit() -> TestResult {
    let mut state = loaded_state(Game::Poe2)?;
    for selection in [LoadoutSelection::default(), CURRENT_SETS] {
        let output = state.switch_loadout(selection)?;
        assert!(output.is_some(), "the build is still calculated");
        assert!(!state.can_undo() && !state.is_dirty());
    }
    let mut unloaded = BuildState::new();
    unloaded.import_build(&loadout_xml(Game::Poe1))?;
    assert_eq!(unloaded.switch_loadout(CURRENT_SETS)?, None);
    Ok(())
}

#[test]
fn noop_switch_loadout_preserves_redo_stack() -> TestResult {
    let mut state = loaded_state(Game::Poe1)?;
    state.switch_loadout(ALL_SETS)?;
    state.undo()?;
    assert!(state.can_redo());

    for selection in [LoadoutSelection::default(), CURRENT_SETS] {
        state.switch_loadout(selection)?;
        assert!(state.can_redo(), "no-op switch keeps redo stack");
        assert_eq!(active_ids(&state)?, (1, 1, 1, 1));
    }
    state.redo()?;
    assert_eq!(active_ids(&state)?, (2, 3, 5, 2));
    Ok(())
}

#[test]
fn compare_without_game_data_keeps_structural_diff_and_empty_stats() -> TestResult {
    let mut state = BuildState::new();
    state.import_build(&loadout_xml(Game::Poe1))?;
    let mut target = doc(&state)?.clone();
    target.active_spec = 2;
    target.active_config_set = 2;
    let target_eval = evaluate_build(&target, &game_data(Game::Poe1)?)?;

    let diff = state.compare_with_document(&target, Some(&target_eval))?;
    assert!(diff.same_game);
    assert_eq!(diff.tree.added_nodes, [2]);
    assert_eq!(diff.config.len(), 1);
    assert_eq!(diff.config[0].key, "usePowerCharges");
    assert_eq!(diff.stats, [] as [pob_core::compare::StatDelta; 0]);
    Ok(())
}

#[test]
fn compares_tree_specs_of_the_active_build() -> TestResult {
    for game in GAMES {
        let state = loaded_state(game)?;
        let diff = state.compare_tree_specs(1, 2)?;
        assert_eq!(diff.added_nodes, [2]);
        assert_eq!(diff.removed_nodes, [] as [u32; 0]);
        assert_eq!(diff.shared_node_count, 1);
        assert!(diff.class_changed);
        assert!(state.compare_tree_specs(2, 2)?.is_empty());
        for (base, target) in [(0, 1), (1, 3)] {
            let result = state.compare_tree_specs(base, target);
            assert!(matches!(result, Err(BuildError::NotFound(_))));
        }
    }
    Ok(())
}

#[test]
fn compares_the_active_build_with_another_document() -> TestResult {
    for game in GAMES {
        let state = loaded_state(game)?;
        let mut target = doc(&state)?.clone();
        target.active_spec = 2;
        target.active_config_set = 2;
        let base_eval = evaluate_build(doc(&state)?, &game_data(game)?)?;
        let target_eval = evaluate_build(&target, &game_data(game)?)?;

        let diff = state.compare_with_document(&target, Some(&target_eval))?;
        assert!(diff.same_game);
        assert_eq!(diff.tree.added_nodes, [2]);
        let keys: Vec<_> = diff
            .config
            .iter()
            .map(|row| (row.key.as_str(), row.kind))
            .collect();
        assert_eq!(keys, [("usePowerCharges", DiffKind::Added)]);
        let strength = diff.stats.iter().find(|row| row.key == "Str");
        let expected = target_eval.stat("Str").zip(base_eval.stat("Str"));
        assert_eq!(
            strength.map(|row| row.delta),
            expected.map(|(after, before)| after - before)
        );
        assert!(strength.is_some_and(|row| row.delta != 0.0));

        let structural = state.compare_with_document(&target, None)?;
        assert_eq!(structural.stats, [] as [pob_core::compare::StatDelta; 0]);
        assert_eq!(structural.tree, diff.tree);
    }
    Ok(())
}

#[test]
fn rejects_comparing_builds_of_different_games() -> TestResult {
    let state = loaded_state(Game::Poe1)?;
    let other = loaded_state(Game::Poe2)?;
    let other_doc = doc(&other)?;
    let result = state.compare_with_document(other_doc, None);
    assert!(matches!(result, Err(BuildError::InvalidInput(_))));

    let same_game = doc(&state)?.clone();
    let other_eval = evaluate_build(other_doc, &game_data(Game::Poe2)?)?;
    let result = state.compare_with_document(&same_game, Some(&other_eval));
    assert!(matches!(result, Err(BuildError::InvalidInput(_))));
    Ok(())
}

#[test]
fn compare_with_document_populates_and_reuses_cached_active_output() -> TestResult {
    let mut state = BuildState::new();
    state.import_build(&loadout_xml(Game::Poe1))?;
    state.load_game_data(game_data(Game::Poe1)?);
    assert!(
        state.cached_active_output().is_none(),
        "loading game data after import leaves active output uncached"
    );

    let mut target = doc(&state)?.clone();
    target.active_spec = 2;
    let target_eval = evaluate_build(&target, &game_data(Game::Poe1)?)?;

    let structural = state.compare_with_document(&target, None)?;
    assert_eq!(structural.stats, [] as [pob_core::compare::StatDelta; 0]);
    assert!(
        state.cached_active_output().is_none(),
        "structural diff does not trigger active build evaluation"
    );

    let first = state.compare_with_document(&target, Some(&target_eval))?;
    assert!(
        state.cached_active_output().is_some(),
        "stat diff caches active output via evaluate_active_build"
    );
    let second = state.compare_with_document(&target, Some(&target_eval))?;
    assert_eq!(first, second);
    Ok(())
}
