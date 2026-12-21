//! Tests for [`AtlasSession`]: undo/redo, dirty/revision tracking, library persistence, and
//! variant switching on the committed `3.30` Atlas bundles.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use pob_build::atlas::planner::AtlasStatLine;
use pob_build::atlas::{AtlasError, AtlasTree, AtlasVariant};
use pob_build::{BuildError, GameData};
use pob_core::Game;
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant as DataAtlasVariant};
use pob_fixtures::DesktopFixture;

use super::AtlasSession;
use crate::assets::AssetStore;
use crate::settings::UserFolder;
use crate::{SessionError, SessionKind, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Start-adjacent nodes in `3.30`: `2%` Maps found in Standard, `1%` in Ruthless.
const START_NEIGHBOR_A: u32 = 8132;
const START_NEIGHBOR_B: u32 = 10_884;

/// `Outside Entities` choice node in `3.30` and its Mirror of Delirium effect.
const OUTSIDE_ENTITIES: u32 = 712;
const DELIRIUM_CHOICE_EFFECT: u32 = 17_864;

pub(super) fn committed_data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn poe1_game_data_with_atlas() -> Arc<GameData> {
    static DATA: OnceLock<Arc<GameData>> = OnceLock::new();
    Arc::clone(DATA.get_or_init(|| {
        let fixture = match DesktopFixture::new("atlas_session_shared_data") {
            Ok(fixture) => fixture,
            Err(err) => unreachable!("fixture creation must succeed: {err}"),
        };
        let dir = match fixture.write_game_data(Game::Poe1, "data") {
            Ok(dir) => dir,
            Err(err) => unreachable!("write_game_data must succeed: {err}"),
        };
        let mut game_data = match GameData::load_from_dir(Game::Poe1, &dir) {
            Ok(data) => data,
            Err(err) => unreachable!("load_from_dir must succeed: {err}"),
        };
        let data_dir = committed_data_dir();
        let standard = match AtlasTreeData::from_path(&data_dir.join("atlas-poe1-3_30.json")) {
            Ok(tree) => tree,
            Err(err) => unreachable!("3.30 standard atlas must load: {err}"),
        };
        let ruthless =
            match AtlasTreeData::from_path(&data_dir.join("atlas-poe1-3_30_ruthless.json")) {
                Ok(tree) => tree,
                Err(err) => unreachable!("3.30 ruthless atlas must load: {err}"),
            };
        game_data
            .trees
            .insert_atlas("3_30".to_owned(), DataAtlasVariant::Standard, standard);
        game_data
            .trees
            .insert_atlas("3_30".to_owned(), DataAtlasVariant::Ruthless, ruthless);
        Arc::new(game_data)
    }))
}

pub(super) fn open_session_with_data(
    label: &str,
    game_data: Arc<GameData>,
) -> Result<(DesktopFixture, AtlasSession), Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new(label)?;
    let root = fixture.root().join("user");
    fs::create_dir(&root)?;
    let folder = UserFolder::open(&root)?;
    let sessions = Sessions::new(folder.root(), AssetStore::default());
    let session = AtlasSession::new(
        sessions.library().clone(),
        sessions.assets().clone(),
        game_data,
    );
    Ok((fixture, session))
}

fn open_session(label: &str) -> Result<(DesktopFixture, AtlasSession), Box<dyn std::error::Error>> {
    open_session_with_data(label, poe1_game_data_with_atlas())
}

#[test]
fn undo_redo_and_dirty_revision_across_node_and_choice_edits() -> TestResult {
    let (_fixture, session) = open_session("atlas_session_undo_nodes")?;

    assert!(!session.is_dirty());
    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(session.saved_name(), None);
    let rev0 = session.revision();

    // Allocate path to a choice node.
    let added = session.allocate(OUTSIDE_ENTITIES)?;
    assert_ne!(added, [] as [u32; 0]);
    assert!(session.is_dirty());
    assert!(session.can_undo());
    assert!(!session.can_redo());
    let rev1 = session.revision();
    assert_eq!(rev1, rev0 + 1);

    // No-op allocate does not bump revision or record undo.
    let noop = session.allocate(OUTSIDE_ENTITIES)?;
    assert_eq!(noop, [] as [u32; 0]);
    assert_eq!(session.revision(), rev1);

    // Select a choice, then refund the root step (clearing nodes and choice).
    session.set_choice(OUTSIDE_ENTITIES, Some(DELIRIUM_CHOICE_EFFECT))?;
    assert_eq!(session.revision(), rev1 + 1);
    let root_step = added[0];
    let removed = session.refund(root_step)?;
    assert_eq!(removed.len(), added.len());
    assert!(session.document().loadouts[0].nodes.is_empty());
    assert!(session.document().loadouts[0].choices.is_empty());

    // Undo refund -> restores nodes and choice.
    session.undo()?;
    assert!(
        session.document().loadouts[0]
            .nodes
            .contains(&OUTSIDE_ENTITIES)
    );
    assert_eq!(
        session.document().loadouts[0]
            .choices
            .get(&OUTSIDE_ENTITIES),
        Some(&DELIRIUM_CHOICE_EFFECT)
    );
    assert!(session.can_redo());

    // Undo choice, then undo allocation -> back to clean initial state.
    session.undo()?;
    assert!(session.document().loadouts[0].choices.is_empty());
    session.undo()?;
    assert!(!session.can_undo());
    assert!(
        !session.is_dirty(),
        "undoing to initial clean state clears dirty"
    );

    // Redo back to allocated + chosen state.
    session.redo()?;
    session.redo()?;
    assert!(session.is_dirty());
    assert_eq!(
        session.document().loadouts[0]
            .choices
            .get(&OUTSIDE_ENTITIES),
        Some(&DELIRIUM_CHOICE_EFFECT)
    );

    // Reset loadout clears active nodes and choices, and undoes cleanly.
    session.reset_loadout()?;
    assert!(session.document().loadouts[0].nodes.is_empty());
    assert!(session.document().loadouts[0].choices.is_empty());
    assert!(!session.can_redo());
    session.undo()?;
    assert!(
        session.document().loadouts[0]
            .nodes
            .contains(&OUTSIDE_ENTITIES)
    );
    Ok(())
}

#[test]
fn loadout_management_enforces_max_three_and_supports_undo_redo() -> TestResult {
    let (_fixture, session) = open_session("atlas_session_loadouts")?;

    let second = session.add_loadout(Some("  Bossing  "))?;
    assert_eq!(second, 1);
    assert_eq!(session.document().active_loadout, 1);
    assert_eq!(session.document().loadouts[1].name, "Bossing");

    let third = session.add_loadout(None)?;
    assert_eq!(third, 2);
    assert_eq!(session.document().loadouts[2].name, "Loadout 2");

    // Fourth loadout is rejected without mutating state.
    let rev = session.revision();
    assert!(matches!(
        session.add_loadout(Some("Fourth")),
        Err(SessionError::Atlas(AtlasError::TooManyLoadouts {
            count: 4,
            max: 3,
        }))
    ));
    assert_eq!(session.revision(), rev);

    // Rename, switch, and delete loadouts.
    session.rename_loadout(0, "Mapping")?;
    assert_eq!(session.document().loadouts[0].name, "Mapping");
    assert!(matches!(
        session.rename_loadout(0, "   "),
        Err(SessionError::Atlas(AtlasError::EmptyLoadoutName))
    ));

    session.switch_loadout(0)?;
    assert_eq!(session.document().active_loadout, 0);

    session.delete_loadout(2)?;
    session.delete_loadout(1)?;
    assert_eq!(session.document().loadouts.len(), 1);
    assert!(matches!(
        session.delete_loadout(0),
        Err(SessionError::Atlas(AtlasError::CannotDeleteLastLoadout))
    ));

    // Undo restores deleted loadouts and active index.
    session.undo()?;
    assert_eq!(session.document().loadouts.len(), 2);
    session.undo()?;
    assert_eq!(session.document().loadouts.len(), 3);
    session.redo()?;
    assert_eq!(session.document().loadouts.len(), 2);
    Ok(())
}

#[test]
fn save_save_as_and_load_round_trip_through_library() -> TestResult {
    let (_fixture, session) = open_session("atlas_session_persistence")?;

    // Unsaved tree cannot use `save()`; returns Ok(None).
    assert_eq!(session.save()?, None);

    session.allocate(START_NEIGHBOR_A)?;
    session.allocate(START_NEIGHBOR_B)?;
    assert!(session.is_dirty());

    session.library().create_atlas_folder("League")?;
    let (saved_path, list) = session.save_as("League/  Mapping ")?;
    assert_eq!(saved_path, "League/Mapping");
    assert_eq!(list.trees.len(), 1);
    assert_eq!(session.saved_name().as_deref(), Some("League/Mapping"));
    assert!(!session.is_dirty());

    // Saving as another existing path is rejected; saving as its own path overwrites cleanly.
    session.library().save_new_atlas_tree(
        "Other",
        &AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard),
    )?;
    assert!(session.save_as("Other").is_err());
    assert_eq!(session.save_as("League/Mapping")?.0, "League/Mapping");

    // Subsequent edit marks dirty; `save()` overwrites in place and clears dirty.
    let rev_before_save = session.revision();
    session.add_loadout(Some("Bossing"))?;
    assert!(session.is_dirty());
    assert!(session.revision() > rev_before_save);
    let rev_after_edit = session.revision();

    let saved_list = session.save()?.ok_or("expected saved list")?;
    assert_eq!(saved_list.trees.len(), 2);
    assert!(!session.is_dirty());
    assert_eq!(session.revision(), rev_after_edit);

    // Open a fresh tree, then load the saved tree back.
    session.new_tree(Game::Poe1, AtlasVariant::Ruthless)?;
    assert_eq!(session.saved_name(), None);
    assert!(!session.is_dirty());
    assert!(!session.can_undo());
    assert_eq!(session.document().variant, AtlasVariant::Ruthless);

    session.load("League/Mapping")?;
    assert_eq!(session.saved_name().as_deref(), Some("League/Mapping"));
    assert!(!session.is_dirty());
    assert!(!session.can_undo());
    assert_eq!(session.document().variant, AtlasVariant::Standard);
    assert_eq!(session.document().loadouts.len(), 2);
    assert_eq!(session.document().active_loadout, 1);
    assert!(
        session.document().loadouts[0]
            .nodes
            .contains(&START_NEIGHBOR_A)
    );
    assert!(
        session.document().loadouts[0]
            .nodes
            .contains(&START_NEIGHBOR_B)
    );
    Ok(())
}

#[test]
fn every_open_session_follows_renames_and_deletes_and_budget_reads_the_tree() -> TestResult {
    let (_fixture, session) = open_session("atlas_session_saved_name")?;
    let library = session.library().clone();
    library.create_atlas_folder("League")?;
    library.create_atlas_folder("Leaguer")?;
    session.save_as("League/Mapping")?;
    // A second session, as in another window, opens the same tree.
    let other = AtlasSession::new(
        library.clone(),
        session.assets().clone(),
        poe1_game_data_with_atlas(),
    );
    other.load("League/Mapping")?;
    let saved_names = || (session.saved_name(), other.saved_name());
    let both = |name: &str| (Some(name.to_owned()), Some(name.to_owned()));

    // A rename of a folder with a similar prefix changes nothing.
    library.rename_atlas_folder("Leaguer", "Old")?;
    assert_eq!(saved_names(), both("League/Mapping"));

    assert_eq!(
        session.point_budget(Game::Poe1, "3_30", AtlasVariant::Standard)?,
        150
    );
    assert!(
        session
            .point_budget(Game::Poe1, "2_0", AtlasVariant::Standard)
            .is_err()
    );

    library.create_atlas_folder("Archive")?;
    library.rename_atlas_folder("League", "Archive/League")?;
    assert_eq!(saved_names(), both("Archive/League/Mapping"));
    library.rename_atlas_tree("Archive/League/Mapping", "Archive/Bossing")?;
    assert_eq!(saved_names(), both("Archive/Bossing"));
    assert!(!session.is_dirty() && !other.is_dirty());

    // Deleting the folder of the tree forgets its name in both sessions and leaves them dirty.
    library.delete_atlas_folder("Old")?;
    assert_eq!(saved_names(), both("Archive/Bossing"));
    library.delete_atlas_folder("Archive")?;
    assert_eq!(saved_names(), (None, None));
    assert!(session.is_dirty() && other.is_dirty());

    // Deleting a saved tree forgets it too.
    session.save_as("Delve")?;
    other.load("Delve")?;
    library.delete_atlas_tree("Delve")?;
    assert_eq!(saved_names(), (None, None));
    Ok(())
}

#[test]
fn variant_switch_preserves_node_ids_and_recalculates_stats() -> TestResult {
    let (_fixture, session) = open_session("atlas_session_variant")?;

    session.allocate(START_NEIGHBOR_A)?;
    session.allocate(START_NEIGHBOR_B)?;

    let std_snap = session.snapshot()?;
    assert_eq!(std_snap.tree.variant, AtlasVariant::Standard);
    assert_eq!(std_snap.points.used, 2);
    assert_eq!(
        std_snap.totals.stats,
        vec![AtlasStatLine {
            text: "4% increased Maps found in your Maps".to_owned(),
            count: 2,
        }]
    );

    // Switching to Ruthless preserves node IDs and updates totals to Ruthless values.
    session.set_variant(AtlasVariant::Ruthless)?;
    let ruth_snap = session.snapshot()?;
    assert_eq!(ruth_snap.tree.variant, AtlasVariant::Ruthless);
    assert_eq!(
        ruth_snap.tree.loadouts[0].nodes,
        std_snap.tree.loadouts[0].nodes
    );
    assert_eq!(
        ruth_snap.totals.stats,
        vec![AtlasStatLine {
            text: "2% increased Maps found in your Maps".to_owned(),
            count: 2,
        }]
    );

    // Undo restores Standard and its totals.
    session.undo()?;
    let undone_snap = session.snapshot()?;
    assert_eq!(undone_snap.tree.variant, AtlasVariant::Standard);
    assert_eq!(undone_snap.totals.stats, std_snap.totals.stats);
    Ok(())
}

#[test]
fn load_rejects_missing_tree_version_without_disturbing_session() -> TestResult {
    let (_fixture, session) = open_session("atlas_session_missing_version")?;
    session.allocate(START_NEIGHBOR_A)?;
    let rev_before = session.revision();

    let unknown_version_doc = AtlasTree::new(Game::Poe1, "3_25", AtlasVariant::Standard);
    session
        .library()
        .save_new_atlas_tree("Legacy", &unknown_version_doc)?;

    let err = session.load("Legacy");
    assert!(matches!(
        err,
        Err(SessionError::Build(BuildError::UnknownTreeVersion {
            game: Game::Poe1,
            ref version,
            ..
        })) if version == "3_25"
    ));

    // Existing open session stays completely unchanged.
    assert_eq!(session.revision(), rev_before);
    assert!(
        session.document().loadouts[0]
            .nodes
            .contains(&START_NEIGHBOR_A)
    );
    assert_eq!(session.saved_name(), None);
    Ok(())
}

#[test]
fn sessions_and_build_session_constructors_pick_up_loaded_game_data() -> TestResult {
    let fixture = DesktopFixture::new("atlas_session_from_sessions")?;
    let user_root = fixture.root().join("user");
    fs::create_dir(&user_root)?;
    let folder = UserFolder::open(&user_root)?;
    let sessions = Sessions::new(folder.root(), AssetStore::default());

    let atlas_from_sessions = sessions.atlas_session();
    let (_, build_session) = sessions.open(SessionKind::Windowless, Game::Poe1);
    let atlas_from_build = build_session.atlas_session();

    // Before game data loads, operations requiring tree data report GameDataNotLoaded.
    assert!(matches!(
        atlas_from_sessions.allocate(START_NEIGHBOR_A),
        Err(SessionError::Build(BuildError::GameDataNotLoaded(
            Game::Poe1
        )))
    ));

    // Populate a fixture data dir with PoE 1 game data + committed 3.30 atlas bundles.
    let data_dir = fixture.write_game_data(Game::Poe1, "data")?;
    let committed = committed_data_dir();
    fs::copy(
        committed.join("atlas-poe1-3_30.json"),
        data_dir.join("atlas-poe1-3_30.json"),
    )?;
    fs::copy(
        committed.join("atlas-poe1-3_30_ruthless.json"),
        data_dir.join("atlas-poe1-3_30_ruthless.json"),
    )?;
    sessions.load_game_data(&Ok(data_dir));

    // Both handles automatically see the loaded PoE 1 Atlas tree data.
    atlas_from_sessions.allocate(START_NEIGHBOR_A)?;
    atlas_from_build.allocate(START_NEIGHBOR_B)?;
    assert_eq!(atlas_from_sessions.snapshot()?.points.used, 1);
    assert_eq!(atlas_from_build.snapshot()?.points.used, 1);
    Ok(())
}
