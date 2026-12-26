//! Importing and exporting Atlas passive tree links (`PoE 1`) and `pobrs-atlas:` share codes
//! (`PoE 2`) on [`AtlasSession`].

use pob_build::atlas::planner;
use pob_build::atlas::{AtlasError, AtlasLoadout, AtlasTree, AtlasVariant};
use pob_build::{BuildError, GameData};
use pob_core::Game;
use pob_core::tree_url::{TreeUrlError, atlas_link_version, find_atlas_code, find_atlas_link};
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant as DataAtlasVariant};

use super::AtlasSession;
use crate::SessionError;

/// Resolves the Standard atlas tree data for `requested` (`?v=`), falling back to the default
/// Standard version when `requested` is absent or unavailable.
fn resolve_import_tree<'a>(
    game_data: &'a GameData,
    requested: Option<&str>,
) -> Result<&'a AtlasTreeData, BuildError> {
    if let Some(version) = requested {
        match game_data.atlas_tree(Some(version), DataAtlasVariant::Standard) {
            Ok(data) => return Ok(data),
            Err(BuildError::UnknownTreeVersion { .. }) => {}
            Err(err) => return Err(err),
        }
    }
    game_data.atlas_tree(None, DataAtlasVariant::Standard)
}

impl AtlasSession {
    /// Decodes and validates an atlas link or bare code against the loaded `PoE 1` atlas tree
    /// data without changing the open document.
    ///
    /// Uses Standard of the `?v=` version when available, otherwise the default Standard version.
    ///
    /// # Errors
    ///
    /// Returns an error if the link or code is invalid, `PoE 1` game data is not loaded, any
    /// node ID does not exist in the resolved tree, or any choice entry is invalid.
    pub fn prepare_import_link(&self, input: &str) -> Result<AtlasTree, SessionError> {
        let target = find_atlas_link(input).unwrap_or(input);
        let loadout = AtlasLoadout::decode_url("Loadout 1", target)?;
        let game_data = self.game_data.for_game(Game::Poe1)?;
        let data = resolve_import_tree(&game_data, atlas_link_version(target))?;
        planner::validate_loadout(data, &loadout)?;
        Ok(AtlasTree {
            game: Game::Poe1,
            tree_version: data.tree.tree_version.clone(),
            variant: AtlasVariant::Standard,
            active_loadout: 0,
            loadouts: vec![loadout],
        })
    }

    /// Imports `input` as the open `PoE 1` tree, a new unsaved Standard tree, and makes `PoE 1`
    /// active. The open `PoE 2` tree stays.
    ///
    /// Clears undo/redo history, sets `saved_name` to `None`, and marks the document dirty until
    /// saved. On error, the currently open document is left unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if [`Self::prepare_import_link`] fails.
    pub fn import_link(&self, input: &str) -> Result<(), SessionError> {
        let doc = self.prepare_import_link(input)?;
        self.lock().replace_document(doc, None, false);
        Ok(())
    }

    /// Decodes and validates a `pobrs-atlas:` share code against the loaded `PoE 2` atlas tree
    /// data without changing the open document (falling back to the default `PoE 2` version).
    ///
    /// # Errors
    ///
    /// Returns an error if the code is invalid, `PoE 2` game data is not loaded, or any node,
    /// choice, Master, or Master keystone fails validation against the tree data.
    pub fn prepare_import_code(&self, input: &str) -> Result<AtlasTree, SessionError> {
        let target = find_atlas_code(input).unwrap_or(input);
        let (version, loadout) = AtlasLoadout::decode_code("Loadout 1", target)?;
        let game_data = self.game_data.for_game(Game::Poe2)?;
        let data = resolve_import_tree(&game_data, Some(&version))?;
        planner::validate_loadout(data, &loadout)?;
        Ok(AtlasTree {
            game: Game::Poe2,
            tree_version: data.tree.tree_version.clone(),
            variant: AtlasVariant::Standard,
            active_loadout: 0,
            loadouts: vec![loadout],
        })
    }

    /// Imports a `pobrs-atlas:` share code as the open `PoE 2` tree, a new unsaved Standard tree,
    /// and makes `PoE 2` active. The open `PoE 1` tree stays.
    ///
    /// Clears undo/redo history, sets `saved_name` to `None`, and marks the document dirty until
    /// saved. On error, the currently open document is left unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if [`Self::prepare_import_code`] fails.
    pub fn import_code(&self, input: &str) -> Result<(), SessionError> {
        let doc = self.prepare_import_code(input)?;
        self.lock().replace_document(doc, None, false);
        Ok(())
    }

    /// Encodes the active `PoE 2` loadout as a `pobrs-atlas:` share code.
    ///
    /// # Errors
    ///
    /// Returns an error if the open document is not a `PoE 2` tree, the active loadout index is
    /// out of bounds, or encoding fails.
    pub fn export_code(&self) -> Result<String, SessionError> {
        let doc = self.document();
        let active = doc.active().ok_or(AtlasError::InvalidActiveLoadout {
            index: doc.active_loadout,
            count: doc.loadouts.len(),
        })?;
        encode_poe2_loadout(&doc, active)
    }

    /// Encodes the `PoE 2` loadout at `index` as a `pobrs-atlas:` share code.
    ///
    /// # Errors
    ///
    /// Returns an error if the open document is not a `PoE 2` tree, `index` is out of bounds, or
    /// encoding fails.
    pub fn export_loadout_code(&self, index: usize) -> Result<String, SessionError> {
        let doc = self.document();
        let loadout = doc
            .loadouts
            .get(index)
            .ok_or(AtlasError::LoadoutOutOfBounds {
                index,
                count: doc.loadouts.len(),
            })?;
        encode_poe2_loadout(&doc, loadout)
    }
}

fn encode_poe2_loadout(doc: &AtlasTree, loadout: &AtlasLoadout) -> Result<String, SessionError> {
    if doc.game != Game::Poe2 {
        return Err(AtlasError::from(TreeUrlError::UnsupportedAtlasCodeGame(1)).into());
    }
    Ok(loadout.encode_code(&doc.tree_version)?)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use pob_build::GameData;
    use pob_build::atlas::{AtlasError, AtlasLoadout, AtlasVariant};
    use pob_core::Game;
    use pob_core::tree_url::{DecodedAtlasUrl, encode_atlas_url};
    use pob_data_gen::tree::{AtlasTreeData, AtlasVariant as DataAtlasVariant};
    use pob_fixtures::DesktopFixture;

    use super::super::tests::open_session_with_data;
    use crate::{AtlasSession, SessionError};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const START_NEIGHBOR_A: u32 = 8132;
    const OUTSIDE_ENTITIES: u32 = 712;
    const DELIRIUM_CHOICE_EFFECT: u32 = 17_864;

    fn committed_data_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
    }

    fn session_with_versions(
        label: &str,
        extra_version: Option<&str>,
    ) -> Result<(DesktopFixture, AtlasSession), Box<dyn std::error::Error>> {
        let data_fixture = DesktopFixture::new(&format!("{label}_data"))?;
        let data_dir = data_fixture.write_game_data(Game::Poe1, "data")?;
        let mut game_data = GameData::load_from_dir(Game::Poe1, &data_dir)?;
        let standard =
            AtlasTreeData::from_path(&committed_data_dir().join("atlas-poe1-3_30.json"))?;
        if let Some(version) = extra_version {
            let mut alt = standard.clone();
            alt.tree.tree_version = version.to_owned();
            game_data
                .trees
                .insert_atlas(version.to_owned(), DataAtlasVariant::Standard, alt);
        }
        game_data
            .trees
            .insert_atlas("3_30".to_owned(), DataAtlasVariant::Standard, standard);
        open_session_with_data(label, Arc::new(game_data))
    }

    #[test]
    fn imports_valid_link_with_nodes_and_choices_as_unsaved_dirty_tree() -> TestResult {
        let (_fixture, session) = session_with_versions("atlas_import_valid", None)?;
        session.allocate(OUTSIDE_ENTITIES)?;
        session.set_choice(OUTSIDE_ENTITIES, Some(DELIRIUM_CHOICE_EFFECT))?;
        let original = session
            .document()
            .active()
            .cloned()
            .ok_or("missing active loadout")?;
        let url = original.encode_url()?;

        // Import into a fresh session and check nodes, choices, dirty state, and round-trip.
        let (_fixture2, target) = session_with_versions("atlas_import_target", None)?;
        target.import_link(&url)?;
        let snap = target.snapshot()?;
        assert_eq!(snap.saved_name, None);
        assert!(snap.is_dirty);
        assert!(!snap.can_undo);
        assert_eq!(snap.tree.tree_version, "3_30");
        assert_eq!(snap.tree.variant, AtlasVariant::Standard);
        assert_eq!(snap.tree.loadouts.len(), 1);
        let imported = snap.tree.active().ok_or("missing imported loadout")?;
        assert_eq!(imported.nodes, original.nodes);
        assert_eq!(imported.choices, original.choices);
        assert_eq!(imported.encode_url()?, url);
        Ok(())
    }

    #[test]
    fn honors_available_query_version_and_falls_back_when_unavailable() -> TestResult {
        let (_fixture, session) = session_with_versions("atlas_import_version", Some("3_29"))?;
        let url = encode_atlas_url(&DecodedAtlasUrl {
            nodes: vec![START_NEIGHBOR_A],
            choices: Vec::new(),
        })?;

        session.import_link(&format!("{url}?v=3.29"))?;
        assert_eq!(session.document().tree_version, "3_29");

        session.import_link(&format!("{url}?v=3.24"))?;
        assert_eq!(session.document().tree_version, "3_30");
        Ok(())
    }

    #[test]
    fn rejects_unknown_node_ids_and_invalid_input_without_replacing_session() -> TestResult {
        let (_fixture, session) = session_with_versions("atlas_import_errors", None)?;
        session.allocate(START_NEIGHBOR_A)?;
        let rev = session.revision();

        let bad_nodes = encode_atlas_url(&DecodedAtlasUrl {
            nodes: vec![START_NEIGHBOR_A, 64_999, 65_000],
            choices: Vec::new(),
        })?;
        let err = session
            .import_link(&bad_nodes)
            .err()
            .ok_or("expected unknown nodes error")?;
        assert!(matches!(
            err,
            SessionError::Atlas(AtlasError::UnknownNodes(ref ids)) if ids == &[64_999, 65_000]
        ));
        assert!(err.to_string().contains("64999"));
        assert!(err.to_string().contains("65000"));
        assert_eq!(session.revision(), rev);
        assert_eq!(
            session.document().loadouts[0],
            AtlasLoadout {
                name: "Loadout 1".to_owned(),
                nodes: [START_NEIGHBOR_A].into_iter().collect(),
                choices: BTreeMap::new(),
                master_keystones: BTreeSet::new(),
                active_master: None,
            }
        );

        assert!(session.import_link("not-a-valid-link").is_err());
        assert_eq!(session.revision(), rev);
        Ok(())
    }
}
