//! Lazy loader for Atlas passive trees keyed by `(version, variant)`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pob_core::Game;
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant};

use super::{normalize_version, prefixed_json_files};
use crate::BuildError;

#[derive(Debug, Clone)]
struct AtlasEntry {
    file: Option<(Game, String, AtlasVariant, PathBuf)>,
    tree: OnceLock<Result<AtlasTreeData, String>>,
}

impl AtlasEntry {
    fn loaded(tree: AtlasTreeData) -> Self {
        Self {
            file: None,
            tree: OnceLock::from(Ok(tree)),
        }
    }

    fn get(&self) -> Result<&AtlasTreeData, &str> {
        self.tree
            .get_or_init(|| {
                let (game, version, variant, path) = self
                    .file
                    .as_ref()
                    .ok_or_else(|| "atlas tree has no data file".to_owned())?;
                let atlas = AtlasTreeData::from_path(path)?;
                if atlas.tree.game != *game
                    || atlas.tree.tree_version != *version
                    || atlas.variant != *variant
                {
                    return Err(format!(
                        "{} contains the {} atlas tree {} ({})",
                        path.display(),
                        atlas.tree.game,
                        atlas.tree.tree_version,
                        atlas.variant
                    ));
                }
                Ok(atlas)
            })
            .as_ref()
            .map_err(String::as_str)
    }
}

/// Lazy registry of Atlas passive trees keyed by `(version, variant)`.
#[derive(Debug, Clone, Default)]
pub(super) struct AtlasTrees {
    entries: BTreeMap<(String, AtlasVariant), AtlasEntry>,
}

impl AtlasTrees {
    pub(super) fn insert_file(
        &mut self,
        game: Game,
        version: String,
        variant: AtlasVariant,
        path: PathBuf,
    ) {
        let entry = AtlasEntry {
            file: Some((game, version.clone(), variant, path)),
            tree: OnceLock::new(),
        };
        self.entries.insert((version, variant), entry);
    }

    pub(super) fn insert(&mut self, version: String, variant: AtlasVariant, tree: AtlasTreeData) {
        self.entries
            .insert((version, variant), AtlasEntry::loaded(tree));
    }

    pub(super) fn get(
        &self,
        version: &str,
        variant: AtlasVariant,
    ) -> Option<Result<&AtlasTreeData, &str>> {
        self.entries
            .get(&(version.to_owned(), variant))
            .map(AtlasEntry::get)
    }

    pub(super) fn contains(&self, version: &str, variant: AtlasVariant) -> bool {
        self.entries.contains_key(&(version.to_owned(), variant))
    }

    pub(super) fn versions(&self) -> impl Iterator<Item = (&str, AtlasVariant)> {
        self.entries
            .keys()
            .map(|(version, variant)| (version.as_str(), *variant))
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Discovers `atlas-<game>-<version>[_ruthless].json` files in `dir`.
pub(super) fn atlas_tree_paths(
    game: Game,
    dir: &Path,
) -> Result<Vec<(String, AtlasVariant, PathBuf)>, BuildError> {
    let prefix = format!("atlas-{game}-");
    let mut paths: Vec<(String, AtlasVariant, PathBuf)> = prefixed_json_files(dir, &prefix)?
        .into_iter()
        .filter_map(|(stem, path)| {
            let (version, variant) = if let Some(base) = stem.strip_suffix("_ruthless") {
                (normalize_version(base), AtlasVariant::Ruthless)
            } else {
                (normalize_version(&stem), AtlasVariant::Standard)
            };
            (!version.is_empty()).then_some((version, variant, path))
        })
        .collect();
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pob_core::Game;
    use pob_data_gen::tree::{AtlasTreeData, AtlasVariant};
    use serde_json::json;

    use super::super::{GameData, PassiveTrees};
    use crate::BuildError;
    use crate::tests::TempDir;

    fn atlas_fixture(
        version: &str,
        variant: AtlasVariant,
        stat: &str,
    ) -> Result<AtlasTreeData, String> {
        let value = json!({
            "variant": variant,
            "start_node": 29045,
            "points": 150,
            "gateways": [{ "from": 2017, "to": 54197 }],
            "tree": {
                "game": "poe1",
                "tree_version": version,
                "upstream_commit": "3.30.0",
                "classes": [],
                "groups": [],
                "mastery_effects": {},
                "nodes": [
                    {
                        "id": 29045, "name": "", "kind": "class_start",
                        "ascendancy_name": null, "class_start_index": null,
                        "group_id": null, "orbit": null, "orbit_index": null,
                        "out_edges": [2017], "in_edges": [], "stats": [],
                        "grant_passive_points": 0, "mastery_effect_ids": [],
                        "unlock_nodes": [], "free_allocate": false
                    },
                    {
                        "id": 2017, "name": "Cryptic Gateway", "kind": "normal",
                        "ascendancy_name": null, "class_start_index": null,
                        "group_id": null, "orbit": null, "orbit_index": null,
                        "out_edges": [54197], "in_edges": [29045], "stats": [stat],
                        "grant_passive_points": 0, "mastery_effect_ids": [],
                        "unlock_nodes": [], "free_allocate": false
                    },
                    {
                        "id": 54197, "name": "Cryptic Gateway", "kind": "normal",
                        "ascendancy_name": null, "class_start_index": null,
                        "group_id": null, "orbit": null, "orbit_index": null,
                        "out_edges": [], "in_edges": [2017], "stats": [],
                        "grant_passive_points": 0, "mastery_effect_ids": [],
                        "unlock_nodes": [], "free_allocate": false
                    }
                ]
            }
        });
        serde_json::from_value(value).map_err(|err| err.to_string())
    }

    #[test]
    fn atlas_files_load_lazily_and_validate_variant_and_version()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new("atlas_trees_lazy")?;
        let std_path = dir.0.join("atlas-poe1-3_30.json");
        let ruth_path = dir.0.join("atlas-poe1-3_30_ruthless.json");
        let std_atlas = atlas_fixture("3_30", AtlasVariant::Standard, "Standard stat")?;
        let ruth_atlas = atlas_fixture("3_30", AtlasVariant::Ruthless, "Ruthless stat")?;

        fs::write(&std_path, serde_json::to_string(&std_atlas)?)?;
        let mut trees = PassiveTrees::default();
        trees.insert_atlas_file(
            Game::Poe1,
            "3_30".to_owned(),
            AtlasVariant::Standard,
            std_path.clone(),
        );
        fs::remove_file(&std_path)?;
        assert!(
            trees
                .atlas("3_30", AtlasVariant::Standard)
                .is_some_and(|r| r.is_err()),
            "atlas file loads on first use, not on registration"
        );

        let mut trees = PassiveTrees::default();
        fs::write(&std_path, serde_json::to_string(&std_atlas)?)?;
        fs::write(&ruth_path, serde_json::to_string(&ruth_atlas)?)?;
        trees.insert_atlas_file(
            Game::Poe1,
            "3_30".to_owned(),
            AtlasVariant::Standard,
            std_path.clone(),
        );
        trees.insert_atlas_file(
            Game::Poe1,
            "3_30".to_owned(),
            AtlasVariant::Ruthless,
            ruth_path,
        );
        // Mismatched variant registration must fail on load.
        trees.insert_atlas_file(
            Game::Poe1,
            "3_30".to_owned(),
            AtlasVariant::Ruthless,
            std_path,
        );
        let mismatch = trees
            .atlas("3_30", AtlasVariant::Ruthless)
            .ok_or("missing ruthless entry")?
            .err()
            .unwrap_or_default();
        assert!(mismatch.contains("standard"), "{mismatch}");

        let loaded = trees
            .atlas("3_30", AtlasVariant::Standard)
            .ok_or("missing standard entry")??;
        assert_eq!(loaded.start_node, 29045);
        assert_eq!(loaded.points, 150);
        assert_eq!(
            loaded.tree.node(2017).map(|n| n.stats.as_slice()),
            Some(&["Standard stat".to_owned()][..])
        );
        Ok(())
    }

    #[test]
    fn the_committed_poe2_atlas_tree_is_the_default() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let loaded = GameData::load_from_dir(Game::Poe2, &dir)?;
        assert_eq!(
            loaded.atlas_tree_versions(),
            [("1_0".to_owned(), AtlasVariant::Standard)]
        );
        let atlas = loaded.atlas_tree(None, AtlasVariant::Standard)?;
        assert_eq!(
            (atlas.tree.game, atlas.tree.tree_version.as_str()),
            (Game::Poe2, "1_0")
        );
        assert_eq!(atlas.roots().len(), 7);
        assert!(matches!(
            loaded.atlas_tree(None, AtlasVariant::Ruthless),
            Err(BuildError::UnknownTreeVersion { .. })
        ));
        Ok(())
    }

    #[test]
    fn game_data_discovers_atlas_bundles_without_confusing_character_trees()
    -> Result<(), Box<dyn std::error::Error>> {
        let fixture = pob_fixtures::DesktopFixture::new("game_data_atlas_load")?;
        let dir = fixture.write_game_data(Game::Poe1, "data")?;

        let std_atlas = atlas_fixture("3_30", AtlasVariant::Standard, "Standard bonus")?;
        let ruth_atlas = atlas_fixture("3_30", AtlasVariant::Ruthless, "Ruthless bonus")?;
        fs::write(
            dir.join("atlas-poe1-3_30.json"),
            serde_json::to_string(&std_atlas)?,
        )?;
        fs::write(
            dir.join("atlas-poe1-3_30_ruthless.json"),
            serde_json::to_string(&ruth_atlas)?,
        )?;

        let loaded = GameData::load_from_dir(Game::Poe1, &dir)?;
        // Character trees must not include atlas files.
        assert_eq!(
            loaded.trees.versions().cloned().collect::<Vec<_>>(),
            ["3_30"]
        );
        assert_eq!(
            loaded.atlas_tree_versions(),
            [
                ("3_30".to_owned(), AtlasVariant::Standard),
                ("3_30".to_owned(), AtlasVariant::Ruthless),
            ]
        );

        // Default version (None) and dotted version ("3.30") both resolve.
        let standard = loaded.atlas_tree(None, AtlasVariant::Standard)?;
        assert_eq!(standard.variant, AtlasVariant::Standard);
        let ruthless = loaded.atlas_tree(Some("3.30"), AtlasVariant::Ruthless)?;
        assert_eq!(ruthless.variant, AtlasVariant::Ruthless);
        assert_eq!(
            ruthless.tree.node(2017).map(|n| n.stats.as_slice()),
            Some(&["Ruthless bonus".to_owned()][..])
        );

        // Unknown version returns UnknownTreeVersion with available entries.
        let err = loaded.atlas_tree(Some("3_29"), AtlasVariant::Standard);
        assert!(matches!(
            err,
            Err(BuildError::UnknownTreeVersion {
                game: Game::Poe1,
                ref version,
                ref available,
            }) if version == "3_29" && available == &["3_30", "3_30_ruthless"]
        ));
        Ok(())
    }
}
