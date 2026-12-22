//! Tests for saved atlas tree storage and folder operations in [`Library`].

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_build::atlas::planner::AtlasPoints;
use pob_build::atlas::{AtlasError, AtlasLoadout, AtlasTree, AtlasVariant};
use pob_core::Game;
use pob_data_gen::tree::AtlasTreeData;
use pob_fixtures::DesktopFixture;

use crate::assets::AssetStore;
use crate::library::SavedAtlasList;
use crate::settings::UserFolder;
use crate::{SessionError, SessionKind, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SAMPLE_BUILD: &str =
    "<PathOfBuilding><Build level=\"40\" className=\"Ranger\"/></PathOfBuilding>";

fn sample_atlas(variant: AtlasVariant, nodes: &[u32]) -> AtlasTree {
    let mut tree = AtlasTree::new(Game::Poe1, "3_30", variant);
    tree.loadouts[0].nodes = nodes.iter().copied().collect();
    tree
}

fn open_user_sessions(
    label: &str,
) -> Result<(DesktopFixture, PathBuf, Sessions), Box<dyn std::error::Error>> {
    let dir = DesktopFixture::new(label)?;
    let root = dir.root().join("user");
    fs::create_dir(&root)?;
    let folder = UserFolder::open(&root)?;
    let sessions = Sessions::new(folder.root(), AssetStore::default());
    Ok((dir, root, sessions))
}

#[test]
fn saves_lists_loads_renames_copies_and_deletes_atlas_trees_and_folders() -> TestResult {
    let (_dir, root, sessions) = open_user_sessions("atlas_store_crud")?;
    assert!(root.join("atlas").is_dir());

    let library = sessions.library();
    assert_eq!(library.list_atlas_trees()?, SavedAtlasList::default());

    let mut mapping = sample_atlas(AtlasVariant::Standard, &[12_826, 28_029, 45_404]);
    mapping.loadouts[0].choices = BTreeMap::from([(12_826, 10_181)]);
    let mut bossing = AtlasLoadout::new("Bossing");
    bossing.nodes = BTreeSet::from([100, 200, 300, 400, 500]);
    mapping.loadouts.push(bossing);
    mapping.active_loadout = 1;

    let (saved_path, list) = library.save_new_atlas_tree("  League Start ", &mapping)?;
    assert_eq!(saved_path, "League Start");
    assert_eq!(list.trees.len(), 1);
    let row = &list.trees[0];
    assert_eq!(row.path, "League Start");
    assert_eq!(row.name, "League Start");
    assert_eq!(row.folder, "");
    assert!(row.modified.is_some());
    assert_eq!(row.game, Some(Game::Poe1));
    assert_eq!(row.tree_version.as_deref(), Some("3_30"));
    assert_eq!(row.variant, Some(AtlasVariant::Standard));
    assert_eq!(row.allocated_points, Some(5));

    // Overwriting with `save_new` fails; `save` replaces cleanly.
    assert!(
        library
            .save_new_atlas_tree("League Start", &mapping)
            .is_err()
    );
    mapping.active_loadout = 0;
    let updated = library.save_atlas_tree("League Start", &mapping)?;
    assert_eq!(updated.trees[0].allocated_points, Some(3));
    assert_eq!(library.load_atlas_tree("League Start")?, mapping);

    // Folder operations: create, save inside, rename, copy, delete.
    let list = library.create_atlas_folder("Endgame")?;
    assert_eq!(list.folders.len(), 1);
    assert_eq!(list.folders[0].path, "Endgame");

    let ruthless = sample_atlas(AtlasVariant::Ruthless, &[42]);
    let (ruthless_path, list) = library.save_new_atlas_tree("Endgame/Ruthless", &ruthless)?;
    assert_eq!(ruthless_path, "Endgame/Ruthless");
    let nested = list
        .trees
        .iter()
        .find(|row| row.path == "Endgame/Ruthless")
        .ok_or("missing nested atlas tree")?;
    assert_eq!(nested.name, "Ruthless");
    assert_eq!(nested.folder, "Endgame");
    assert_eq!(nested.game, Some(Game::Poe1));
    assert_eq!(nested.variant, Some(AtlasVariant::Ruthless));
    assert_eq!(nested.allocated_points, Some(1));
    assert!(library.atlas_tree_path("Endgame/Ruthless")?.is_file());
    assert!(library.atlas_folder_path("Endgame")?.is_dir());

    let (copied_path, _) = library.copy_atlas_tree("Endgame/Ruthless", "Endgame/Copy")?;
    assert_eq!(copied_path, "Endgame/Copy");
    let (renamed_path, _) = library.rename_atlas_tree("Endgame/Copy", "Moved")?;
    assert_eq!(renamed_path, "Moved");
    assert_eq!(library.load_atlas_tree("Moved")?, ruthless);

    let (copied_folder, _) = library.copy_atlas_folder("Endgame", "Archive")?;
    assert_eq!(copied_folder, "Archive");
    let (renamed_folder, list) = library.rename_atlas_folder("Archive", "Old")?;
    assert_eq!(renamed_folder, "Old");
    let tree_paths: Vec<&str> = list.trees.iter().map(|t| t.path.as_str()).collect();
    assert_eq!(
        tree_paths,
        ["Endgame/Ruthless", "League Start", "Moved", "Old/Ruthless"]
    );

    let list = library.delete_atlas_tree("Moved")?;
    assert_eq!(list.trees.len(), 3);
    let list = library.delete_atlas_folder("Old")?;
    let folder_paths: Vec<&str> = list.folders.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(folder_paths, ["Endgame"]);
    Ok(())
}

#[test]
fn atlas_and_builds_coexist_in_the_same_user_folder() -> TestResult {
    let (_dir, root, sessions) = open_user_sessions("atlas_and_builds")?;
    let (_, build_session) = sessions.open(SessionKind::Window, Game::Poe1);
    build_session.import_build(SAMPLE_BUILD)?;
    build_session.save_build("Starter")?;

    let atlas = sample_atlas(AtlasVariant::Standard, &[1, 2, 3]);
    sessions.library().save_new_atlas_tree("Starter", &atlas)?;

    assert!(root.join("builds/Starter.xml").is_file());
    assert!(root.join("atlas/Starter.json").is_file());
    assert_eq!(sessions.library().list_saved_builds()?.builds.len(), 1);
    assert_eq!(sessions.library().list_atlas_trees()?.trees.len(), 1);
    Ok(())
}

#[test]
fn lists_game_for_poe1_and_poe2_and_none_for_corrupt_files() -> TestResult {
    let (_dir, root, sessions) = open_user_sessions("atlas_validation_and_corrupt")?;
    let library = sessions.library();

    let mut invalid = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Ruthless);
    invalid.loadouts[0].nodes.insert(10);
    assert!(matches!(
        library.save_new_atlas_tree("Bad", &invalid),
        Err(SessionError::Atlas(AtlasError::UnsupportedVariant {
            game: Game::Poe2,
            variant: AtlasVariant::Ruthless,
        }))
    ));
    assert!(!root.join("atlas/Bad.json").exists());

    let mut poe2 = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    poe2.loadouts[0].nodes = BTreeSet::from([25_703, 55_675]);
    poe2.loadouts[0].master_keystones = BTreeSet::from(["DoryaniKeystone1".to_owned()]);
    library.save_new_atlas_tree("Endgame PoE2", &poe2)?;

    let poe1 = sample_atlas(AtlasVariant::Standard, &[10]);
    library.save_new_atlas_tree("Endgame PoE1", &poe1)?;

    fs::write(root.join("atlas/Damaged.json"), "{not json")?;
    let list = library.list_atlas_trees()?;
    assert_eq!(list.trees.len(), 3);

    let damaged = list
        .trees
        .iter()
        .find(|row| row.path == "Damaged")
        .ok_or("missing Damaged row")?;
    assert_eq!(damaged.name, "Damaged");
    assert_eq!(damaged.folder, "");
    assert_eq!(damaged.game, None);
    assert_eq!(damaged.tree_version, None);
    assert_eq!(damaged.variant, None);
    assert_eq!(damaged.allocated_points, None);
    assert!(matches!(
        library.load_atlas_tree("Damaged"),
        Err(SessionError::Atlas(AtlasError::Json(_)))
    ));

    let poe1_row = list
        .trees
        .iter()
        .find(|row| row.path == "Endgame PoE1")
        .ok_or("missing PoE 1 row")?;
    assert_eq!(poe1_row.game, Some(Game::Poe1));
    assert_eq!(poe1_row.tree_version.as_deref(), Some("3_30"));

    let poe2_row = list
        .trees
        .iter()
        .find(|row| row.path == "Endgame PoE2")
        .ok_or("missing PoE 2 row")?;
    assert_eq!(poe2_row.game, Some(Game::Poe2));
    assert_eq!(poe2_row.tree_version.as_deref(), Some("1_0"));
    assert_eq!(poe2_row.variant, Some(AtlasVariant::Standard));
    assert_eq!(poe2_row.allocated_points, Some(2));
    assert_eq!(
        poe2_row.active_nodes,
        Some(BTreeSet::from([25_703, 55_675]))
    );
    assert_eq!(library.load_atlas_tree("Endgame PoE2")?, poe2);

    // Against committed PoE 2 tree data, root 25703 and free-allocate node 1948 cost 0 points
    // and the total budget across all 7 trees is 269.
    let poe2_data = AtlasTreeData::from_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/atlas-poe2-1_0.json"),
    )?;
    assert_eq!(
        poe2_row.points_with_data(&poe2_data),
        Some(AtlasPoints {
            used: 1,
            budget: 269,
        })
    );
    assert_eq!(damaged.points_with_data(&poe2_data), None);
    Ok(())
}
