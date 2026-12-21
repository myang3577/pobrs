//! Preserves frozen visual assets and their manifest entries from the committed
//! `data/assets/<game>/` directory into the staging directory of an export.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Component, Path};

use pob_core::Game;

use super::copy_file;
use crate::assets::manifest::{GameAssetManifest, TreeSprites, TreeVersionArt};

/// Loads the committed asset manifest from `frozen_dir` and checks that it matches `game`.
pub(crate) fn load_frozen_manifest(
    game: Game,
    frozen_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let manifest = GameAssetManifest::from_path(&frozen_dir.join("manifest.json"))?;
    if manifest.game != game {
        return Err(format!(
            "frozen manifest in {} is for {}, expected {game}",
            frozen_dir.display(),
            manifest.game
        ));
    }
    Ok(manifest)
}

/// Validates that `rel_path` is a non-empty relative path with no parent-directory traversal.
fn check_rel_path(rel_path: &str) -> Result<(), String> {
    let path = Path::new(rel_path);
    if rel_path.is_empty()
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!("invalid frozen asset path '{rel_path}'"));
    }
    Ok(())
}

/// Copies frozen files from `frozen_dir` into `staging`, deduplicating repeated copies.
pub(crate) struct FrozenCopier<'a> {
    frozen_dir: &'a Path,
    staging: &'a Path,
    copied: HashSet<String>,
}

impl<'a> FrozenCopier<'a> {
    pub(crate) fn new(frozen_dir: &'a Path, staging: &'a Path) -> Self {
        Self {
            frozen_dir,
            staging,
            copied: HashSet::new(),
        }
    }

    /// Copies `rel_path` from `frozen_dir` into `staging` once. Missing files fail.
    pub(crate) fn copy_rel(&mut self, rel_path: &str) -> Result<(), String> {
        check_rel_path(rel_path)?;
        if !self.copied.insert(rel_path.to_owned()) {
            return Ok(());
        }
        let src = self.frozen_dir.join(rel_path);
        if !src.is_file() {
            return Err(format!("missing frozen asset {}", src.display()));
        }
        copy_file(&src, &self.staging.join(rel_path))
    }

    /// Whether `rel_path` is a frozen file that this copier copied into `staging`.
    pub(crate) fn staged(&self, rel_path: &str) -> bool {
        self.copied.contains(rel_path)
    }

    /// Copies every sheet and standalone image referenced by `art`.
    pub(crate) fn copy_tree_art(&mut self, art: &TreeVersionArt) -> Result<(), String> {
        for rect in art.sprites.values().flat_map(BTreeMap::values) {
            self.copy_rel(&rect.sheet)?;
        }
        for rel_path in art.images.values() {
            self.copy_rel(rel_path)?;
        }
        Ok(())
    }

    /// Copies every frozen `ui_icons` entry that is not regenerated from the game install.
    ///
    /// Entries matching `ui/<name>` for `<name>` in `generated_ui_files` or starting with any
    /// prefix in `generated_prefixes` are skipped so live game-file exports replace them.
    pub(crate) fn preserve_ui_icons(
        &mut self,
        frozen: &GameAssetManifest,
        generated_ui_files: &BTreeSet<&str>,
        generated_prefixes: &[&str],
        target: &mut BTreeMap<String, String>,
    ) -> Result<(), String> {
        for (key, rel_path) in &frozen.ui_icons {
            let regenerated_file = rel_path
                .strip_prefix("ui/")
                .is_some_and(|name| generated_ui_files.contains(name));
            let regenerated_dir = generated_prefixes
                .iter()
                .any(|prefix| rel_path.starts_with(prefix));
            if regenerated_file || regenerated_dir {
                continue;
            }
            self.copy_rel(rel_path)?;
            target.insert(key.clone(), rel_path.clone());
        }
        Ok(())
    }

    /// Copies every frozen `ascendancy_portraits` entry and its image file.
    pub(crate) fn preserve_portraits(
        &mut self,
        frozen: &GameAssetManifest,
        target: &mut BTreeMap<String, String>,
    ) -> Result<(), String> {
        for (key, rel_path) in &frozen.ascendancy_portraits {
            self.copy_rel(rel_path)?;
            target.insert(key.clone(), rel_path.clone());
        }
        Ok(())
    }
}

/// Preserves a frozen passive tree version and every image file it references.
pub(crate) fn preserve_frozen_tree(
    game: Game,
    version: &str,
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
) -> Result<TreeVersionArt, String> {
    let art = frozen
        .trees
        .get(version)
        .ok_or_else(|| format!("frozen manifest has no {game} tree {version}"))?;
    copier.copy_tree_art(art)?;
    Ok(art.clone())
}

/// Preserves a frozen `PoE 1` Atlas tree version and every image file it references.
pub(crate) fn preserve_frozen_atlas_tree(
    version: &str,
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
) -> Result<TreeVersionArt, String> {
    let art = frozen
        .atlas_trees
        .get(version)
        .ok_or_else(|| format!("frozen manifest has no poe1 atlas tree {version}"))?;
    copier.copy_tree_art(art)?;
    Ok(art.clone())
}

/// Records one frozen legion sprite entry from `version`, verifying consistency across trees.
fn record_legion_sprite(
    version: &str,
    category: &str,
    name: &str,
    rect: &crate::assets::manifest::SpriteRect,
    copier: &mut FrozenCopier<'_>,
    legion: &mut TreeSprites,
) -> Result<(), String> {
    let cat_map = legion.entry(category.to_owned()).or_default();
    if let Some(existing) = cat_map.get(name) {
        if existing != rect {
            return Err(format!(
                "frozen PoE 1 legion sprite '{category}/{name}' differs in tree {version}"
            ));
        }
        return Ok(());
    }
    copier.copy_rel(&rect.sheet)?;
    cat_map.insert(name.to_owned(), rect.clone());
    Ok(())
}

/// Extracts the frozen `PoE 1` legion sprites (`tree/legion/*`) from `frozen` and copies their
/// sheet files into staging.
pub(crate) fn load_frozen_poe1_legion_sprites(
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
) -> Result<TreeSprites, String> {
    let mut legion = TreeSprites::new();
    for (version, art) in &frozen.trees {
        for (category, rects) in &art.sprites {
            for (name, rect) in rects {
                if rect.sheet.starts_with("tree/legion/") {
                    record_legion_sprite(version, category, name, rect, copier, &mut legion)?;
                }
            }
        }
    }
    if legion.is_empty() {
        return Err("frozen PoE 1 manifest has no tree/legion/ sprites".to_owned());
    }
    Ok(legion)
}
