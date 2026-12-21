//! `PoE 2` [`AtlasSession`] tests: `new_tree`, undoable Masters edits, `pobrs-atlas:` code
//! import/export round-trip, save/load data validation, and library row points.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use pob_build::GameData;
use pob_build::atlas::planner::AtlasPoints;
use pob_build::atlas::{AtlasError, AtlasMasterPicks, AtlasTree, AtlasVariant};
use pob_core::Game;
use pob_core::tree_url::{DecodedAtlasCode, DecodedAtlasMaster, encode_atlas_code};
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant as DataAtlasVariant};
use pob_fixtures::DesktopFixture;

use super::AtlasSession;
use super::tests::{committed_data_dir, open_session_with_data};
use crate::SessionError;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CORE_ROOT: u32 = 25_703;
const THE_JOURNEY_AHEAD: u32 = 16_758;
const JOURNEY_RARITY_OPTION: u32 = 5320;
const GREATER_GIFTS_FREE: u32 = 1948;
const BREACH_CHOICE: u32 = 4871;
const BREACH_LAVISH_OPTION: u32 = 52_600;

fn poe2_game_data_with_atlas() -> Arc<GameData> {
    static DATA: OnceLock<Arc<GameData>> = OnceLock::new();
    Arc::clone(DATA.get_or_init(|| {
        let fixture = match DesktopFixture::new("atlas_session_poe2_shared_data") {
            Ok(fixture) => fixture,
            Err(err) => unreachable!("fixture creation must succeed: {err}"),
        };
        let dir = match fixture.write_game_data(Game::Poe2, "data") {
            Ok(dir) => dir,
            Err(err) => unreachable!("write_game_data must succeed: {err}"),
        };
        let mut game_data = match GameData::load_from_dir(Game::Poe2, &dir) {
            Ok(data) => data,
            Err(err) => unreachable!("load_from_dir must succeed: {err}"),
        };
        let atlas =
            match AtlasTreeData::from_path(&committed_data_dir().join("atlas-poe2-1_0.json")) {
                Ok(tree) => tree,
                Err(err) => unreachable!("committed PoE 2 atlas must load: {err}"),
            };
        game_data
            .trees
            .insert_atlas("1_0".to_owned(), DataAtlasVariant::Standard, atlas);
        Arc::new(game_data)
    }))
}

fn open_poe2_session(
    label: &str,
) -> Result<(DesktopFixture, AtlasSession), Box<dyn std::error::Error>> {
    open_session_with_data(label, poe2_game_data_with_atlas())
}

#[test]
fn new_tree_undoable_masters_and_snapshot_for_poe2() -> TestResult {
    let (_fixture, session) = open_poe2_session("atlas_poe2_session_edits")?;

    // PoE 2 rejects Ruthless on new_tree and set_variant.
    assert!(matches!(
        session.new_tree(Game::Poe2, AtlasVariant::Ruthless),
        Err(SessionError::Atlas(AtlasError::UnsupportedVariant {
            game: Game::Poe2,
            variant: AtlasVariant::Ruthless,
        }))
    ));
    assert!(matches!(
        session.set_variant(AtlasVariant::Ruthless),
        Err(SessionError::Atlas(AtlasError::UnsupportedVariant {
            game: Game::Poe2,
            variant: AtlasVariant::Ruthless,
        }))
    ));

    session.new_tree(Game::Poe2, AtlasVariant::Standard)?;
    assert_eq!(session.document().game, Game::Poe2);
    assert_eq!(session.document().tree_version, "1_0");
    assert!(!session.is_dirty());

    // Allocate free node path + Breach choice + Master keystones.
    let core_path = session.allocate(GREATER_GIFTS_FREE)?;
    let breach_path = session.allocate(BREACH_CHOICE)?;
    session.set_choice(BREACH_CHOICE, Some(BREACH_LAVISH_OPTION))?;
    session.set_master(Some("Doryani"))?;
    assert!(session.toggle_master_keystone("DoryaniKeystone1")?);
    assert!(session.toggle_master_keystone("DoryaniKeystone6")?);
    assert!(session.toggle_master_keystone("DoryaniKeystone9")?);
    assert!(session.toggle_master_keystone("DoryaniKeystone12")?);

    // 5th keystone is rejected without bumping revision.
    let rev = session.revision();
    assert!(matches!(
        session.toggle_master_keystone("DoryaniKeystone2"),
        Err(SessionError::Atlas(AtlasError::TooManyMasterKeystones {
            count: 5,
            max: 4,
            ..
        }))
    ));
    assert_eq!(session.revision(), rev);

    let snap = session.snapshot()?;
    let expected_core_used = core_path.len() - 1;
    assert_eq!(
        snap.points,
        AtlasPoints {
            used: expected_core_used + breach_path.len(),
            budget: 269,
        }
    );
    assert_eq!(snap.tree_points.len(), 7);
    assert_eq!(snap.tree_points[0].points.used, expected_core_used);
    assert_eq!(snap.tree_points[1].points.used, breach_path.len());
    assert_eq!(snap.master_points, AtlasPoints { used: 4, budget: 4 });
    assert_eq!(
        snap.totals
            .master
            .as_ref()
            .map(|master| master.keystones.len()),
        Some(4)
    );

    // Switching Master clears keystones, and undo restores all 4 keystones.
    session.set_master(Some("Hilda"))?;
    assert_eq!(session.snapshot()?.master_points.used, 0);
    session.undo()?;
    assert_eq!(session.snapshot()?.master_points.used, 4);
    assert_eq!(
        session.document().loadouts[0]
            .master
            .as_ref()
            .map(|picks| picks.master.as_str()),
        Some("Doryani")
    );

    // Reset clears nodes, choices, and Master, and undoes cleanly.
    session.reset_loadout()?;
    assert!(session.document().loadouts[0].nodes.is_empty());
    assert!(session.document().loadouts[0].choices.is_empty());
    assert_eq!(session.document().loadouts[0].master, None);
    session.undo()?;
    assert_eq!(session.snapshot()?.master_points.used, 4);
    Ok(())
}

#[test]
fn pobrs_code_import_export_round_trip_and_rejection() -> TestResult {
    let (_fixture, session) = open_poe2_session("atlas_poe2_code_source")?;
    session.allocate(THE_JOURNEY_AHEAD)?;
    session.set_choice(THE_JOURNEY_AHEAD, Some(JOURNEY_RARITY_OPTION))?;
    session.allocate(BREACH_CHOICE)?;
    session.set_choice(BREACH_CHOICE, Some(BREACH_LAVISH_OPTION))?;
    session.set_master(Some("Hilda"))?;
    session.toggle_master_keystone("HildaKeystone1")?;
    session.toggle_master_keystone("HildaKeystone12")?;

    let code = session.export_code()?;
    assert_eq!(session.export_loadout_code(0)?, code);

    // Import into a second session from wrapped pasted text.
    let (_fixture2, target) = open_poe2_session("atlas_poe2_code_target")?;
    let wrapped = format!("My PoE 2 tree: `{code}`!");
    let prepared = target.prepare_import_code(&wrapped)?;
    assert_eq!(prepared.game, Game::Poe2);
    assert_eq!(prepared.tree_version, "1_0");
    // prepare_import_code does not modify the session.
    assert!(!target.is_dirty());

    target.import_code(&wrapped)?;
    let snap = target.snapshot()?;
    assert_eq!(snap.saved_name, None);
    assert!(snap.is_dirty);
    assert!(!snap.can_undo);
    assert_eq!(snap.tree.loadouts[0], session.document().loadouts[0]);
    assert_eq!(target.export_code()?, code);

    // Unknown tree version in a code falls back to the default PoE 2 version.
    let future_code = encode_atlas_code(&DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "9_9".to_owned(),
        nodes: vec![THE_JOURNEY_AHEAD],
        choices: Vec::new(),
        master: None,
    })?;
    let fallback = target.prepare_import_code(&future_code)?;
    assert_eq!(fallback.tree_version, "1_0");

    // Reject unknown node, unknown Master, and cross-Master keystone without altering session.
    let rev = target.revision();
    let bad_node_code = encode_atlas_code(&DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: vec![64_999],
        choices: Vec::new(),
        master: None,
    })?;
    assert!(matches!(
        target.import_code(&bad_node_code),
        Err(SessionError::Atlas(AtlasError::UnknownNodes(ref ids))) if ids == &[64_999]
    ));

    let bad_master_code = encode_atlas_code(&DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: Vec::new(),
        choices: Vec::new(),
        master: Some(DecodedAtlasMaster {
            master: "Zana".to_owned(),
            keystones: Vec::new(),
        }),
    })?;
    assert!(matches!(
        target.import_code(&bad_master_code),
        Err(SessionError::Atlas(AtlasError::UnknownMaster(ref id))) if id == "Zana"
    ));

    let bad_keystone_code = encode_atlas_code(&DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: Vec::new(),
        choices: Vec::new(),
        master: Some(DecodedAtlasMaster {
            master: "Doryani".to_owned(),
            keystones: vec!["JadoKeystone1".to_owned()],
        }),
    })?;
    assert!(matches!(
        target.import_code(&bad_keystone_code),
        Err(SessionError::Atlas(AtlasError::UnknownMasterKeystone {
            ref master,
            ref keystone,
        })) if master == "Doryani" && keystone == "JadoKeystone1"
    ));
    assert_eq!(target.revision(), rev);
    Ok(())
}

#[test]
fn load_validates_poe2_loadouts_and_library_rows_report_total_points() -> TestResult {
    let (_fixture, session) = open_poe2_session("atlas_poe2_load_and_library")?;
    let library = session.library().clone();

    // Save a valid PoE 2 tree that includes a free-allocate node and a root node.
    let core_path = session.allocate(GREATER_GIFTS_FREE)?;
    session.set_master(Some("Jado"))?;
    session.toggle_master_keystone("JadoKeystone1")?;
    session.save_as("Endgame")?;

    // Check budget and exact entry_points (excluding free node).
    assert_eq!(
        session.point_budget(Game::Poe2, "1_0", AtlasVariant::Standard)?,
        269
    );
    let list = library.list_atlas_trees()?;
    let row = list
        .trees
        .iter()
        .find(|entry| entry.path == "Endgame")
        .ok_or("missing saved Endgame tree")?;
    assert_eq!(row.game, Some(Game::Poe2));
    assert_eq!(
        session.entry_points(row)?,
        AtlasPoints {
            used: core_path.len() - 1,
            budget: 269,
        }
    );

    // Explicitly saving a doc that also contains CORE_ROOT still excludes root + free node.
    let mut with_root = session.document();
    with_root.loadouts[0].nodes.insert(CORE_ROOT);
    library.save_new_atlas_tree("WithRoot", &with_root)?;
    let list = library.list_atlas_trees()?;
    let with_root_row = list
        .trees
        .iter()
        .find(|entry| entry.path == "WithRoot")
        .ok_or("missing WithRoot row")?;
    assert_eq!(
        session.entry_points(with_root_row)?,
        AtlasPoints {
            used: core_path.len() - 1,
            budget: 269,
        }
    );

    // Loading a saved tree with unknown nodes or invalid Master keystones fails without changing
    // the open session.
    let rev = session.revision();
    let mut bad_nodes = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    bad_nodes.loadouts[0].nodes = BTreeSet::from([64_999]);
    library.save_new_atlas_tree("BadNodes", &bad_nodes)?;
    assert!(matches!(
        session.load("BadNodes"),
        Err(SessionError::Atlas(AtlasError::UnknownNodes(ref ids))) if ids == &[64_999]
    ));

    let mut bad_master = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    let mut picks = AtlasMasterPicks::new("Doryani");
    picks.keystones.insert("NotAKeystone".to_owned());
    bad_master.loadouts[0].master = Some(picks);
    library.save_new_atlas_tree("BadMaster", &bad_master)?;
    assert!(matches!(
        session.load("BadMaster"),
        Err(SessionError::Atlas(AtlasError::UnknownMasterKeystone {
            ref master,
            ref keystone,
        })) if master == "Doryani" && keystone == "NotAKeystone"
    ));

    assert_eq!(session.revision(), rev);
    assert_eq!(session.saved_name().as_deref(), Some("Endgame"));

    // Valid saved tree loads cleanly.
    session.new_tree(Game::Poe2, AtlasVariant::Standard)?;
    session.load("Endgame")?;
    assert_eq!(session.saved_name().as_deref(), Some("Endgame"));
    assert_eq!(session.snapshot()?.master_points.used, 1);
    Ok(())
}
