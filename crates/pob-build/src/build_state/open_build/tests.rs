use pob_core::Game;

use crate::tests::{TestResult, game_data};
use crate::{
    BuildError, BuildState, ImportTarget, KeptBuild, OldVersion, PassiveAttribute, SavedKind,
};

const POE1: &str = r#"<PathOfBuilding><Build level="10" targetVersion="3_0" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

const POE2: &str = r#"<PathOfBuilding2><Build level="20" targetVersion="0_1" className="Sorceress"/>
<Tree activeSpec="1"><Spec treeVersion="0_5" classId="1" nodes=""/></Tree></PathOfBuilding2>"#;

fn both_games() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.load_game_data(game_data(Game::Poe2)?);
    Ok(state)
}

fn notes(state: &BuildState) -> Option<&str> {
    state.active_build().and_then(|doc| doc.notes.as_deref())
}

#[test]
fn a_switch_back_shows_the_build_as_it_was() -> TestResult {
    let mut state = both_games()?;
    state.import_build(POE1)?;
    state.mark_saved("folder/Slayer");
    state.set_build_header(Some(40), None)?;
    state.update_notes("Draft".to_owned())?;
    state.undo()?;
    state.open_item_text("Rarity: RARE\nTest\nAmber Amulet")?;
    state.add_compared_build(POE1, "Other")?;
    let (doc, display) = (state.active_build().cloned(), state.display_item().cloned());

    state.switch_game(Game::Poe2);
    assert!(state.active_build().is_none(), "PoE 2 has no build yet");
    state.new_build(Game::Poe2)?;
    state.set_path_attribute(PassiveAttribute::Dexterity);
    state.update_notes("PoE 2 notes".to_owned())?;
    assert_eq!(state.display_item(), None);
    assert_eq!(state.compared_build_list()?.rows, []);

    state.switch_game(Game::Poe1);
    assert_eq!(state.active_game(), Game::Poe1);
    assert_eq!(state.active_build().cloned(), doc);
    assert_eq!(state.active_build_name(), Some("folder/Slayer"));
    assert_eq!(state.display_item().cloned(), display);
    let compared = state.compared_build_list()?.rows;
    assert_eq!(compared.len(), 1);
    assert_eq!(compared[0].label, "Other");
    assert_eq!(state.path_attribute(), PassiveAttribute::Strength);
    assert!(state.is_dirty() && state.can_undo() && state.can_redo());
    state.undo()?;
    assert!(!state.is_dirty(), "the saved state is still the clean one");

    state.switch_game(Game::Poe2);
    assert_eq!(notes(&state), Some("PoE 2 notes"));
    assert_eq!(state.path_attribute(), PassiveAttribute::Dexterity);
    Ok(())
}

#[test]
fn a_switch_is_a_replacement_and_the_active_game_is_none() -> TestResult {
    let mut state = both_games()?;
    state.import_build(POE1)?;
    let counts = |state: &BuildState| {
        (
            state.build_generation(),
            state.edit_count(),
            state.revision(),
        )
    };
    let before = counts(&state);
    state.switch_game(Game::Poe1);
    assert_eq!(counts(&state), before);

    state.switch_game(Game::Poe2);
    state.switch_game(Game::Poe1);
    let after = counts(&state);
    assert!(after.0 > before.0 && after.1 > before.1 && after.2 > before.2);
    Ok(())
}

#[test]
fn a_build_of_the_other_game_keeps_the_present_build() -> TestResult {
    let mut state = both_games()?;
    state.import_build(POE1)?;
    state.mark_saved("Slayer");
    state.update_notes("Draft".to_owned())?;

    assert!(state.import_build("<broken").is_err());
    assert_eq!(state.kept_build(), None);
    assert_eq!(notes(&state), Some("Draft"));

    // The file of the active build is not the file of a build of the other game.
    state.import_build_to(POE2, ImportTarget::Active, None, OldVersion::Convert)?;
    assert_eq!(state.active_game(), Game::Poe2);
    assert_eq!(state.active_build_name(), None);
    assert!(state.is_unsaved_import());
    assert_eq!(
        state.kept_build(),
        Some(KeptBuild {
            game: Game::Poe1,
            name: Some("Slayer".to_owned()),
            has_unsaved_work: true,
            is_empty: false,
        })
    );

    state.switch_game(Game::Poe1);
    assert_eq!(notes(&state), Some("Draft"));
    assert!(
        state.kept_build().is_some_and(|kept| kept.has_unsaved_work),
        "an import without a saved name exists nowhere else"
    );
    Ok(())
}

#[test]
fn a_save_labels_the_build_that_it_wrote_after_a_switch() -> TestResult {
    let mut state = both_games()?;
    state.import_build(POE1)?;
    state.update_notes("Draft".to_owned())?;
    let active = state.save_snapshot(Game::Poe1)?;
    state.import_build(POE2)?;
    let kept = state.save_snapshot(Game::Poe1)?;
    assert_eq!(kept, active, "a save writes the same file for a kept build");

    assert!(state.mark_saved_snapshot("Slayer", &active));
    assert_eq!(state.active_build_name(), None);
    assert_eq!(state.build_name(Game::Poe1), Some("Slayer"));
    assert!(
        state
            .kept_build()
            .is_some_and(|kept| !kept.has_unsaved_work)
    );

    let mut empty = BuildState::new();
    empty.import_build(POE1)?;
    assert!(matches!(
        empty.save_snapshot(Game::Poe2),
        Err(BuildError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn library_changes_update_the_builds_of_both_games() -> TestResult {
    let mut state = both_games()?;
    state.import_build(POE1)?;
    state.mark_saved("F/Slayer");
    state.import_build(POE2)?;
    state.mark_saved("F/Witch");

    state.rename_saved(SavedKind::Folder, "F", "G");
    assert_eq!(state.build_name(Game::Poe1), Some("G/Slayer"));
    assert_eq!(state.build_name(Game::Poe2), Some("G/Witch"));

    state.forget_saved(SavedKind::Build, "G/Slayer");
    assert_eq!(state.build_name(Game::Poe1), None);
    assert!(state.kept_build().is_some_and(|kept| kept.has_unsaved_work));
    assert!(!state.is_dirty());

    state.forget_saved_names();
    assert_eq!(state.active_build_name(), None);
    assert!(state.is_dirty());
    Ok(())
}

#[test]
fn loaded_game_data_reaches_the_blank_build_of_the_other_game() -> TestResult {
    let mut state = BuildState::new();
    state.new_build(Game::Poe1)?;
    state.new_build(Game::Poe2)?;
    for game in [Game::Poe1, Game::Poe2] {
        state.load_game_data(game_data(game)?);
        state.refresh_blank_build(game);
    }
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(state.kept_build().is_some_and(|kept| kept.is_empty));

    state.switch_game(Game::Poe1);
    let mut fresh = both_games()?;
    fresh.new_build(Game::Poe1)?;
    assert_eq!(state.active_build(), fresh.active_build());
    Ok(())
}
