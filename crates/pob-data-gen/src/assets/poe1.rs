//! `PoE 1` visual asset exporter: the tree sheets of GGG's `skilltree-export` for each tree
//! version with a `tree_art` tag, the tree sheets of upstream for the other versions, the UI
//! images of the game files, and the legion art, other UI icons, oils, and portraits of upstream.

mod conqueror_rings;
mod image_size;
mod skilltree_export;
mod standalone_art;
mod ui_files;
mod upstream_sheets;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

use self::conqueror_rings::export_conqueror_rings;
use self::skilltree_export::export_ggg_tree_sheets;
use self::standalone_art::add_standalone_art;
pub use self::ui_files::poe1_ui_files;
use self::upstream_sheets::export_upstream_tree_sheets;

use super::export::{copy_dir_images, copy_file, sorted_dir_images};
use super::manifest::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeSprites, TreeVersionArt};
use super::required::{TreeArtFormat, check_tree_sprites};
use crate::assets::game_files::{OpenInstall, UiImages, export_ui_files};

/// Prefixes of root `src/TreeData/*.png` files exported as standalone shared tree art.
const SHARED_TREE_PREFIXES: &[&str] = &[
    "Ascendancy",
    "Azmeri",
    "Background",
    "Blighted",
    "Charm",
    "Cluster",
    "GroupBackground",
    "JewelFrame",
    "JewelSocket",
    "LineConnector",
    "PS",
    "imgPS",
];

#[derive(Deserialize)]
struct RawSpriteCoord {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// A sheet of upstream `sprites.lua`, `tree.lua`, or `TreeData/legion/tree-legion.lua`.
#[derive(Deserialize)]
struct RawPoe1Sheet {
    filename: String,
    #[serde(default)]
    w: u32,
    #[serde(default)]
    h: u32,
    #[serde(default)]
    coords: BTreeMap<String, RawSpriteCoord>,
}

/// The upstream art of one tree version.
#[derive(Deserialize)]
struct RawPoe1Tree {
    /// The upstream sprite sheets of a version without a GGG export.
    #[serde(default)]
    sprites: Option<BTreeMap<String, RawPoe1Sheet>>,
    /// The class illustrations of a version without a GGG export.
    #[serde(default)]
    extra_images: Vec<ExtraTreeImage>,
    /// The names of the standalone images that upstream draws the frames and backgrounds with.
    assets: Vec<String>,
}

#[derive(Deserialize)]
struct RawPoe1Assets {
    upstream_commit: String,
    /// The art of each exported tree version, keyed by version.
    trees: BTreeMap<String, RawPoe1Tree>,
    /// The art of `TreeData/legion/`, which every tree version draws.
    #[serde(default)]
    legion_sprites: BTreeMap<String, Vec<RawPoe1Sheet>>,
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

/// The sprites of one tree version, while its sheets are copied into `<out_dir>/tree/<version>/`.
struct TreeSheetCopy<'a> {
    version: &'a str,
    out_dir: &'a Path,
    copied: HashSet<String>,
    sprites: TreeSprites,
}

impl<'a> TreeSheetCopy<'a> {
    fn new(version: &'a str, out_dir: &'a Path) -> Self {
        Self {
            version,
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
        let rel_sheet = format!("tree/{}/{base}", self.version);
        if self.copied.insert(base.to_owned()) {
            copy_file(&locate(base)?, &self.out_dir.join(&rel_sheet))?;
        }
        let cat_map = self.sprites.entry(category.to_owned()).or_default();
        insert_sheet_coords(cat_map, &rel_sheet, coords);
        Ok(())
    }
}

/// Exports the sheets of tree `version`: from `ggg_export` when the version has a `tree_art` tag,
/// else from upstream. Returns the sprites and the class illustrations.
fn export_tree_version_sheets(
    version: &str,
    raw_tree: &RawPoe1Tree,
    ggg_export: Option<&Path>,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<(TreeSprites, Vec<ExtraTreeImage>), String> {
    match (ggg_export, &raw_tree.sprites) {
        (Some(export_dir), None) => export_ggg_tree_sheets(version, export_dir, out_dir),
        (None, Some(sheets)) => Ok((
            export_upstream_tree_sheets(version, sheets, pob_src, out_dir)?,
            raw_tree.extra_images.clone(),
        )),
        _ => Err(format!(
            "PoE 1 tree {version} must have exactly one of a GGG export and upstream sprites"
        )),
    }
}

fn copy_legion_sheet_once(
    base: &str,
    legion_src_dir: &Path,
    legion_dst_dir: &Path,
    copied: &mut HashSet<String>,
) -> Result<(), String> {
    if !copied.insert(base.to_owned()) {
        return Ok(());
    }
    let src = legion_src_dir.join(base);
    if !src.is_file() {
        return Err(format!("missing PoE 1 legion sheet {}", src.display()));
    }
    copy_file(&src, &legion_dst_dir.join(base))
}

/// Copies the legion sheets into `<out_dir>/tree/legion/` and returns their sprites.
fn export_poe1_legion_sprites(
    legion: &BTreeMap<String, Vec<RawPoe1Sheet>>,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<TreeSprites, String> {
    let mut tree_sprites = TreeSprites::new();
    let legion_src_dir = pob_src.join("TreeData").join("legion");
    let legion_dst_dir = out_dir.join("tree").join("legion");
    let mut copied: HashSet<String> = HashSet::new();

    for (raw_category, sheets) in legion {
        let target_category = if raw_category == "treeAssets" {
            "legion".to_owned()
        } else {
            raw_category.clone()
        };
        let cat_map = tree_sprites.entry(target_category).or_default();
        for sheet in sheets {
            let base = sheet_basename(&sheet.filename)?;
            copy_legion_sheet_once(base, &legion_src_dir, &legion_dst_dir, &mut copied)?;
            let rel_sheet = format!("tree/legion/{base}");
            insert_sheet_coords(cat_map, &rel_sheet, &sheet.coords);
        }
    }
    Ok(tree_sprites)
}

fn copy_poe1_root_tree_pngs(
    pob_src: &Path,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let tree_root = pob_src.join("TreeData");
    for (src, file_name, stem) in sorted_dir_images(&tree_root)? {
        if stem.ends_with("Oil") {
            copy_file(&src, &out_dir.join("ui").join("oils").join(&file_name))?;
            ui_icons.insert(stem, format!("ui/oils/{file_name}"));
        } else if SHARED_TREE_PREFIXES
            .iter()
            .any(|prefix| stem.starts_with(prefix))
        {
            copy_file(&src, &out_dir.join("ui").join("tree").join(&file_name))?;
            ui_icons
                .entry(stem)
                .or_insert_with(|| format!("ui/tree/{file_name}"));
        }
    }
    Ok(())
}

/// Exports all `PoE 1` visual assets and builds the [`GameAssetManifest`].
///
/// `tree_art` holds the GGG `skilltree-export` of each tree version with a `tree_art` tag.
pub(crate) fn export_poe1_assets(
    raw_json: &str,
    pob_src: &Path,
    install: &OpenInstall,
    tree_art: &BTreeMap<String, PathBuf>,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let raw: RawPoe1Assets = serde_json::from_str(raw_json)
        .map_err(|err| format!("failed to parse PoE 1 raw asset metadata: {err}"))?;
    if let Some(version) = tree_art
        .keys()
        .find(|version| !raw.trees.contains_key(*version))
    {
        return Err(format!(
            "PoE 1 tree {version} has a GGG export but is not exported"
        ));
    }
    let legion = export_poe1_legion_sprites(&raw.legion_sprites, pob_src, out_dir)?;
    let mut trees = BTreeMap::new();
    for (version, raw_tree) in raw.trees {
        let ggg_export = tree_art.get(&version).map(PathBuf::as_path);
        let (mut sprites, extra_images) =
            export_tree_version_sheets(&version, &raw_tree, ggg_export, pob_src, out_dir)?;
        for (category, rects) in &legion {
            sprites.entry(category.clone()).or_default().extend(
                rects
                    .iter()
                    .map(|(name, rect)| (name.clone(), rect.clone())),
            );
        }
        add_standalone_art(&version, &raw_tree.assets, &mut sprites, pob_src, out_dir)?;
        check_tree_sprites(Game::Poe1, &version, poe1_art_format(&version), &sprites)?;
        let art = TreeVersionArt {
            sprites,
            extra_images,
            images: BTreeMap::new(),
            connection_art: BTreeMap::new(),
        };
        trees.insert(version, art);
    }

    let mut ui_icons = BTreeMap::new();
    let ui = UiImages::read(&install.files)?;
    export_ui_files(
        install,
        &ui,
        &poe1_ui_files(),
        pob_src,
        out_dir,
        &mut ui_icons,
    )?;
    let assets_src = pob_src.join("Assets");
    copy_dir_images(
        &assets_src.join("monstercategory"),
        &out_dir.join("ui").join("monstercategory"),
        "ui/monstercategory",
        Some("monstercategory"),
        true,
        &mut ui_icons,
    )?;
    copy_poe1_root_tree_pngs(pob_src, out_dir, &mut ui_icons)?;
    export_conqueror_rings(pob_src, out_dir, &mut ui_icons)?;

    let mut ascendancy_portraits = BTreeMap::new();
    copy_dir_images(
        &assets_src.join("ascendants"),
        &out_dir.join("ascendants"),
        "ascendants",
        None,
        true,
        &mut ascendancy_portraits,
    )?;

    Ok(GameAssetManifest {
        game: Game::Poe1,
        upstream_commit: raw.upstream_commit,
        trees,
        ui_icons,
        ascendancy_portraits,
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
        skill_icons: BTreeMap::new(),
        export_hash: None,
    })
}
