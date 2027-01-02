//! `PoE 1` visual asset exporter: tree sheets from GGG's `skilltree-export` for each tree version
//! with a `tree_art` tag (and its ruthless/alternate variants), UI images from the local game
//! install, and frozen historical trees, legion art, oils, shared tree art, conqueror rings,
//! portraits, and non-game UI icons preserved from `data/assets/poe1/`.

mod conqueror_rings;
mod skilltree_export;
mod ui_files;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use pob_core::Game;

use self::conqueror_rings::check_conqueror_rings;
use self::skilltree_export::export_ggg_tree_sheets;
pub use self::ui_files::poe1_ui_files;

use super::export::frozen::{
    FrozenCopier, load_frozen_poe1_legion_sprites, preserve_frozen_atlas_tree, preserve_frozen_tree,
};
use super::export::section_icons::{SECTION_ICONS_DIR, export_section_icons};
use super::export::{ExportAssetsConfig, copy_file};
use super::manifest::{GameAssetManifest, SpriteRect, TreeSprites, TreeVersionArt};
use super::required::{TreeArtFormat, check_tree_sprites};
use crate::assets::game_files::{OpenInstall, UiImages, export_ui_files};

/// A sprite rectangle in sheet pixels from GGG `skilltree-export`.
pub(super) struct RawSpriteCoord {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) w: u32,
    pub(super) h: u32,
}

/// Strips the `URL` path and query string from a sheet file name.
fn sheet_basename(raw_filename: &str) -> Result<&str, String> {
    let no_query = raw_filename.split('?').next().unwrap_or(raw_filename);
    let base = no_query.rsplit('/').next().unwrap_or(no_query);
    if base.is_empty() {
        return Err(format!("empty sheet basename in '{raw_filename}'"));
    }
    Ok(base)
}

fn insert_sheet_coords(
    cat_map: &mut BTreeMap<String, SpriteRect>,
    rel_sheet: &str,
    coords: &BTreeMap<String, RawSpriteCoord>,
) {
    for (name, coord) in coords {
        cat_map.insert(
            name.clone(),
            SpriteRect {
                sheet: rel_sheet.to_owned(),
                x: coord.x,
                y: coord.y,
                w: coord.w,
                h: coord.h,
                orig_w: None,
                orig_h: None,
            },
        );
    }
}

/// The art format of `PoE 1` tree `version`. Masteries have effects from 3.16, and 3.16 and 3.17
/// have no sheet for masteries without effects.
fn poe1_art_format(version: &str) -> TreeArtFormat {
    let release = parse_tree_version_prefix(version).unwrap_or((u32::MAX, 0));
    TreeArtFormat::Poe1 {
        plain_masteries: !((3, 16)..(3, 18)).contains(&release),
        mastery_effects: release >= (3, 16),
    }
}

/// The `<major>_<minor>` at the start of a tree version, also of a variant such as `3_25_ruthless`.
fn parse_tree_version_prefix(name: &str) -> Option<(u32, u32)> {
    let mut parts = name.split('_');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Resolves `version` to its GGG `skilltree-export` directory and tree JSON filename, when
/// `tree_art` has an entry for `version` or (for ruthless/alternate variants) its base version.
fn resolve_ggg_export<'a>(
    version: &str,
    tree_art: &'a BTreeMap<String, PathBuf>,
) -> Option<(&'a Path, &'static str)> {
    const VARIANTS: [(&str, &str); 3] = [
        ("_ruthless_alternate", "ruthless-alternate.json"),
        ("_ruthless", "ruthless.json"),
        ("_alternate", "alternate.json"),
    ];
    if let Some(dir) = tree_art.get(version) {
        return Some((dir.as_path(), "data.json"));
    }
    for (suffix, json_file) in VARIANTS {
        if let Some(base) = version.strip_suffix(suffix)
            && let Some(dir) = tree_art.get(base)
        {
            return Some((dir.as_path(), json_file));
        }
    }
    None
}

/// The sprites of one tree or Atlas tree version, while its sheets are copied into
/// `<out_dir>/<rel_prefix>/`.
struct TreeSheetCopy<'a> {
    rel_prefix: &'a str,
    out_dir: &'a Path,
    copied: HashSet<String>,
    sprites: TreeSprites,
}

impl<'a> TreeSheetCopy<'a> {
    fn new(rel_prefix: &'a str, out_dir: &'a Path) -> Self {
        Self {
            rel_prefix,
            out_dir,
            copied: HashSet::new(),
            sprites: TreeSprites::new(),
        }
    }

    /// Adds the sprites of the sheet `filename` to `category`. The first time a sheet is added,
    /// `locate` gives the file to copy from its basename.
    fn add(
        &mut self,
        category: &str,
        filename: &str,
        coords: &BTreeMap<String, RawSpriteCoord>,
        locate: impl FnOnce(&str) -> Result<PathBuf, String>,
    ) -> Result<(), String> {
        let base = sheet_basename(filename)?;
        let rel_sheet = format!("{}/{base}", self.rel_prefix);
        if self.copied.insert(base.to_owned()) {
            copy_file(&locate(base)?, &self.out_dir.join(&rel_sheet))?;
        }
        let cat_map = self.sprites.entry(category.to_owned()).or_default();
        insert_sheet_coords(cat_map, &rel_sheet, coords);
        Ok(())
    }
}

fn export_poe1_atlas_trees(
    config: &ExportAssetsConfig,
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
    out_dir: &Path,
) -> Result<BTreeMap<String, TreeVersionArt>, String> {
    if let Some(version) = config
        .atlas_tree_art
        .keys()
        .find(|version| !config.atlas_tree_versions.iter().any(|v| v == *version))
    {
        return Err(format!(
            "PoE 1 atlas tree {version} has a GGG export but is not exported"
        ));
    }
    let mut atlas_trees = BTreeMap::new();
    for version in &config.atlas_tree_versions {
        let art = if let Some(export_dir) = config.atlas_tree_art.get(version) {
            let rel_prefix = format!("atlas/{version}");
            let (sprites, extra_images) =
                export_ggg_tree_sheets(&rel_prefix, export_dir, "data.json", out_dir)?;
            check_tree_sprites(Game::Poe1, version, TreeArtFormat::Poe1Atlas, &sprites)?;
            TreeVersionArt {
                sprites,
                extra_images,
                images: BTreeMap::new(),
                connection_art: BTreeMap::new(),
            }
        } else {
            let art = preserve_frozen_atlas_tree(version, frozen, copier)?;
            check_tree_sprites(Game::Poe1, version, TreeArtFormat::Poe1Atlas, &art.sprites)?;
            art
        };
        if atlas_trees.insert(version.clone(), art).is_some() {
            return Err(format!("duplicate PoE 1 atlas tree version '{version}'"));
        }
    }
    Ok(atlas_trees)
}

/// Exports all `PoE 1` visual assets and builds the [`GameAssetManifest`].
pub(crate) fn export_poe1_assets(
    config: &ExportAssetsConfig,
    frozen: &GameAssetManifest,
    install: &OpenInstall,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    if let Some(version) = config
        .tree_art
        .keys()
        .find(|version| !config.tree_versions.iter().any(|v| v == *version))
    {
        return Err(format!(
            "PoE 1 tree {version} has a GGG export but is not exported"
        ));
    }

    let mut copier = FrozenCopier::new(&config.frozen_dir, out_dir);
    let legion = load_frozen_poe1_legion_sprites(frozen, &mut copier)?;

    let mut trees = BTreeMap::new();
    for version in &config.tree_versions {
        let art =
            if let Some((export_dir, json_file)) = resolve_ggg_export(version, &config.tree_art) {
                let rel_prefix = format!("tree/{version}");
                let (mut sprites, extra_images) =
                    export_ggg_tree_sheets(&rel_prefix, export_dir, json_file, out_dir)?;
                for (category, rects) in &legion {
                    sprites.entry(category.clone()).or_default().extend(
                        rects
                            .iter()
                            .map(|(name, rect)| (name.clone(), rect.clone())),
                    );
                }
                check_tree_sprites(Game::Poe1, version, poe1_art_format(version), &sprites)?;
                TreeVersionArt {
                    sprites,
                    extra_images,
                    images: BTreeMap::new(),
                    connection_art: BTreeMap::new(),
                }
            } else {
                let art = preserve_frozen_tree(Game::Poe1, version, frozen, &mut copier)?;
                check_tree_sprites(Game::Poe1, version, poe1_art_format(version), &art.sprites)?;
                art
            };
        if trees.insert(version.clone(), art).is_some() {
            return Err(format!("duplicate PoE 1 tree version '{version}'"));
        }
    }

    let atlas_trees = export_poe1_atlas_trees(config, frozen, &mut copier, out_dir)?;

    let mut ui_icons = BTreeMap::new();
    let ui = UiImages::read(&install.files)?;
    let game_ui_files = poe1_ui_files();
    let generated_ui: BTreeSet<&str> = game_ui_files.iter().map(|f| f.file.as_str()).collect();
    export_ui_files(install, &ui, &game_ui_files, out_dir, &mut ui_icons)?;
    export_section_icons(install, out_dir, &mut ui_icons)?;
    copier.preserve_ui_icons(frozen, &generated_ui, &[SECTION_ICONS_DIR], &mut ui_icons)?;
    check_conqueror_rings(&ui_icons)?;

    let mut ascendancy_portraits = BTreeMap::new();
    copier.preserve_portraits(frozen, &mut ascendancy_portraits)?;

    Ok(GameAssetManifest {
        game: Game::Poe1,
        upstream_commit: config.upstream_commit.clone(),
        trees,
        atlas_trees,
        ui_icons,
        ascendancy_portraits,
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
        skill_icons: BTreeMap::new(),
        export_hash: None,
    })
}
