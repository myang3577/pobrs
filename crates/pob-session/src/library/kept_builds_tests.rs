//! The open build and atlas tree of the game that is not active: saves, renames, deletes, a change
//! of the user folder, and handles of a build that a switch hides.

use pob_build::atlas::{AtlasTree, AtlasVariant};
use pob_build::{OldVersion, SavedKind};
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use crate::assets::AssetStore;
use crate::settings::{LocationFile, UserFolder};
use crate::tests::{POE1_XML, POE2_XML, open_session};
use crate::{BuildSession, SessionError, SessionKind, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The path and the unsaved work of the kept build.
fn kept(state: &BuildSession) -> Result<(Option<String>, bool), Box<dyn std::error::Error>> {
    let kept = state.status()?.session_status.kept_build;
    let kept = kept.ok_or("no kept build")?;
    Ok((kept.name, kept.has_unsaved_work))
}

#[test]
fn a_save_of_the_kept_build_leaves_the_active_build() -> TestResult {
    let dir = DesktopFixture::new("kept_save")?;
    let state = open_session(dir.root());
    state.import_build(POE1_XML)?;
    state.switch_game(Game::Poe2)?;
    assert!(!state.save_kept_build(None)?, "the build has no path yet");
    assert_eq!(kept(&state)?, (None, true));

    assert!(state.save_kept_build(Some("Slayer"))?);
    assert_eq!(kept(&state)?, (Some("Slayer".to_owned()), false));
    assert_eq!(state.active_game(), Game::Poe2);
    let active = state.build_view()?.ok_or("missing view")?;
    assert_eq!(active.session.active_build_name, None);

    state.switch_game(Game::Poe1)?;
    state.update_notes("Edited".to_owned())?;
    state.switch_game(Game::Poe2)?;
    assert!(state.save_kept_build(None)?);
    assert_eq!(kept(&state)?, (Some("Slayer".to_owned()), false));
    let saved = state.load_saved_build("Slayer", OldVersion::Convert)?;
    assert_eq!((saved.game, saved.notes.as_str()), (Game::Poe1, "Edited"));
    Ok(())
}

#[test]
fn the_kept_build_follows_the_renames_and_the_delete_of_its_file() -> TestResult {
    let dir = DesktopFixture::new("kept_rename")?;
    let state = open_session(dir.root());
    state.import_build(POE1_XML)?;
    state.save_build("Slayer")?;
    state.switch_game(Game::Poe2)?;

    state.library().create_saved_folder("F")?;
    state.rename_saved(SavedKind::Build, "Slayer", "F/Slayer")?;
    state.rename_saved(SavedKind::Folder, "F", "G")?;
    assert_eq!(kept(&state)?, (Some("G/Slayer".to_owned()), false));
    state.delete_saved(SavedKind::Folder, "G")?;
    assert_eq!(kept(&state)?, (None, true));
    Ok(())
}

#[test]
fn a_change_of_the_user_folder_forgets_the_paths_of_the_kept_documents() -> TestResult {
    let dir = DesktopFixture::new("kept_user_folder")?;
    let [first, second] = ["first", "second"].map(|name| dir.root().join(name));
    std::fs::create_dir(&first)?;
    std::fs::create_dir(&second)?;
    let sessions = Sessions::new(UserFolder::open(&first)?.root(), AssetStore::default());
    let (_, state) = sessions.open(SessionKind::Window, Game::Poe1);
    state.import_build(POE1_XML)?;
    state.save_build("Slayer")?;
    state.switch_game(Game::Poe2)?;
    let atlas = state.atlas_session();
    atlas.save_as("Mapping")?;
    atlas.switch_game(Game::Poe2);

    let location = LocationFile::new(&dir.root().join("app data"));
    assert!(state.change_user_folder(&UserFolder::open(&second)?, &location)?);
    assert_eq!(kept(&state)?, (None, true));
    let tree = atlas.kept_tree().ok_or("no kept tree")?;
    assert_eq!((tree.name, tree.is_dirty), (None, true));
    Ok(())
}

#[test]
fn a_handle_of_the_build_that_a_switch_hides_changes_no_build() -> TestResult {
    let dir = DesktopFixture::new("kept_handle")?;
    let state = open_session(dir.root());
    state.import_build(POE1_XML)?;
    let handle = state.for_generation(state.revision()?.generation);
    let notes = || -> Result<String, Box<dyn std::error::Error>> {
        Ok(state.build_view()?.ok_or("missing view")?.notes)
    };

    state.switch_game(Game::Poe2)?;
    let edit = handle.update_notes("Stale".to_owned());
    assert!(matches!(edit, Err(SessionError::BuildReplaced)), "{edit:?}");
    assert_eq!(notes()?, "");
    state.switch_game(Game::Poe1)?;
    let edit = handle.update_notes("Stale".to_owned());
    assert!(matches!(edit, Err(SessionError::BuildReplaced)), "{edit:?}");
    assert_eq!(notes()?, "Leveling notes");
    Ok(())
}

#[test]
fn an_import_of_the_other_game_keeps_the_present_build() -> TestResult {
    let dir = DesktopFixture::new("kept_import")?;
    let state = open_session(dir.root());
    state.import_build(POE1_XML)?;
    let before = state.revision()?;
    assert!(state.import_build("<PathOfBuilding2><Build").is_err());
    assert_eq!(state.revision()?, before, "a failed import changes nothing");

    state.import_build(POE2_XML)?;
    assert_eq!(state.active_game(), Game::Poe2);
    assert_eq!(kept(&state)?, (None, true));
    state.switch_game(Game::Poe1)?;
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!((view.game, view.level), (Game::Poe1, 30));
    Ok(())
}

#[test]
fn a_switch_keeps_the_atlas_tree_of_each_game() -> TestResult {
    let dir = DesktopFixture::new("kept_atlas")?;
    let state = open_session(dir.root());
    let (atlas, library) = (state.atlas_session(), state.library());
    atlas.switch_game(Game::Poe2);
    assert_eq!(atlas.kept_tree(), None, "nothing changed the new tree");
    atlas.switch_game(Game::Poe1);

    atlas.add_loadout(Some("Mapping"))?;
    let (doc, revision) = (atlas.document(), atlas.revision());
    atlas.switch_game(Game::Poe2);
    assert_ne!(atlas.revision(), revision);
    assert_eq!(
        (atlas.document().game, atlas.is_dirty()),
        (Game::Poe2, false)
    );
    let save = |path| {
        let save = atlas.start_save(Game::Poe1).ok_or("no tree")?;
        Ok::<_, Box<dyn std::error::Error>>(atlas.finish_save(save, path)?.is_some())
    };
    assert!(!save(None)?, "the tree has no path yet");
    atlas.switch_game(Game::Poe1);
    assert_eq!(atlas.document(), doc);
    assert!(atlas.is_dirty() && atlas.can_undo());

    atlas.switch_game(Game::Poe2);
    assert!(save(Some("Bossing"))?);
    library.rename_atlas_tree("Bossing", "Delve")?;
    let tree = atlas.kept_tree().ok_or("no kept tree")?;
    assert_eq!((tree.game, tree.is_dirty), (Game::Poe1, false));
    assert_eq!(tree.name.as_deref(), Some("Delve"));
    assert_eq!(
        (atlas.document().game, atlas.saved_name()),
        (Game::Poe2, None)
    );
    library.save_new_atlas_tree(
        "Second",
        &AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard),
    )?;
    assert!(
        save(Some("Second")).is_err(),
        "a save does not replace another tree"
    );
    library.delete_atlas_tree("Delve")?;
    let tree = atlas.kept_tree().ok_or("no kept tree")?;
    assert_eq!((tree.name, tree.is_dirty), (None, true));
    Ok(())
}

#[test]
fn an_atlas_save_writes_its_tree_after_a_game_switch() -> TestResult {
    let dir = DesktopFixture::new("atlas_save_switch")?;
    let state = open_session(dir.root());
    let (atlas, library) = (state.atlas_session(), state.library());
    atlas.switch_game(Game::Poe1);
    atlas.add_loadout(Some("Mapping"))?;
    let doc = atlas.document();
    let save = atlas.start_save(Game::Poe1).ok_or("no tree")?;
    atlas.switch_game(Game::Poe2);
    atlas.finish_save(save, Some("Mapping"))?;

    assert_eq!(library.load_atlas_tree("Mapping")?, doc);
    assert_eq!(atlas.saved_name(), None, "the shown tree has no name");
    let kept = atlas.kept_tree().ok_or("no kept tree")?;
    assert_eq!(kept.name.as_deref(), Some("Mapping"));
    assert!(!kept.is_dirty);
    Ok(())
}
