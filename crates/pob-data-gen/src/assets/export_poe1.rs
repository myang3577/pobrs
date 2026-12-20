//! `PoE 1` visual asset exporter: the tree sheets of GGG's `skilltree-export`, and the legion art,
//! UI icons, oils, and portraits of upstream.

mod conqueror_rings;
mod skilltree_export;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

use self::conqueror_rings::export_conqueror_rings;
use self::skilltree_export::{TreeExport, read_tree_export};

use super::export::{copy_dir_images, copy_file, sorted_dir_images};
use super::manifest::{GameAssetManifest, SpriteRect, TreeSprites, TreeVersionArt};
use super::required::{TreeArtFormat, check_tree_sprites};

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

/// A sheet of upstream `TreeData/legion/tree-legion.lua`.
#[derive(Deserialize)]
struct RawPoe1Sheet {
    filename: String,
    #[serde(default)]
    coords: BTreeMap<String, RawSpriteCoord>,
}

#[derive(Deserialize)]
struct RawPoe1Assets {
    upstream_commit: String,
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

/// Copies the sheets of one tree version from its GGG export into `<out_dir>/tree/<version>/` and
/// returns its sprites, followed by the shared `legion` sprites.
fn export_poe1_tree_sprites(
    version: &str,
    export: &TreeExport,
    legion: &TreeSprites,
    out_dir: &Path,
) -> Result<TreeSprites, String> {
    let mut tree_sprites = TreeSprites::new();
    let mut copied_sheets: HashSet<String> = HashSet::new();

    for (category, sheet) in &export.sheets {
        let base = sheet_basename(&sheet.filename)?;
        let rel_sheet = format!("tree/{version}/{base}");
        if copied_sheets.insert(base.to_owned()) {
            let src = export.assets_dir.join(base);
            if !src.is_file() {
                return Err(format!("missing PoE 1 tree sheet {}", src.display()));
            }
            copy_file(&src, &out_dir.join(&rel_sheet))?;
        }
        let cat_map = tree_sprites.entry(category.clone()).or_default();
        insert_sheet_coords(cat_map, &rel_sheet, &sheet.coords);
    }
    for (category, sprites) in legion {
        tree_sprites.entry(category.clone()).or_default().extend(
            sprites
                .iter()
                .map(|(name, rect)| (name.clone(), rect.clone())),
        );
    }
    Ok(tree_sprites)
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
/// `tree_art` holds the GGG `skilltree-export` of each tree version. Every version has one.
pub(crate) fn export_poe1_assets(
    raw_json: &str,
    pob_src: &Path,
    tree_art: &BTreeMap<String, PathBuf>,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let raw: RawPoe1Assets = serde_json::from_str(raw_json)
        .map_err(|err| format!("failed to parse PoE 1 raw asset metadata: {err}"))?;
    if tree_art.is_empty() {
        return Err("PoE 1 asset export has no tree version with art".to_owned());
    }
    let legion = export_poe1_legion_sprites(&raw.legion_sprites, pob_src, out_dir)?;
    let mut trees = BTreeMap::new();
    for (version, export_dir) in tree_art {
        let export = read_tree_export(export_dir)?;
        let sprites = export_poe1_tree_sprites(version, &export, &legion, out_dir)?;
        check_tree_sprites(Game::Poe1, version, TreeArtFormat::Poe1, &sprites)?;
        let art = TreeVersionArt {
            sprites,
            extra_images: export.extra_images,
            images: BTreeMap::new(),
            connection_art: BTreeMap::new(),
        };
        trees.insert(version.clone(), art);
    }

    let mut ui_icons = BTreeMap::new();
    let assets_src = pob_src.join("Assets");
    copy_dir_images(
        &assets_src,
        &out_dir.join("ui"),
        "ui",
        None,
        false,
        &mut ui_icons,
    )?;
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
