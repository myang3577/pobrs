//! `PoE 1` visual asset exporter (copies sprite sheets, legion art, UI icons, oils, portraits).

mod conqueror_rings;

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

use self::conqueror_rings::export_conqueror_rings;

use super::export::{copy_dir_images, copy_file, sorted_dir_images};
use super::manifest::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeSprites, TreeVersionArt};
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

/// The `sprites.lua` art of one tree version.
#[derive(Deserialize)]
struct RawPoe1Tree {
    sprites: BTreeMap<String, RawPoe1Sheet>,
    #[serde(default)]
    extra_images: Vec<ExtraTreeImage>,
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

/// Strips URL path and query string from an upstream `sprites.lua` filename.
fn sheet_basename(raw_filename: &str) -> Result<&str, String> {
    let no_query = raw_filename.split('?').next().unwrap_or(raw_filename);
    let base = no_query.rsplit('/').next().unwrap_or(no_query);
    if base.is_empty() {
        return Err(format!("empty sheet basename in '{raw_filename}'"));
    }
    Ok(base)
}

/// Reads `(width, height)` from a `PNG` IHDR header when `path` is a valid `PNG`.
fn read_png_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut file = File::open(path).ok()?;
    let mut hdr = [0u8; 24];
    file.read_exact(&mut hdr).ok()?;
    if &hdr[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]);
    let h = u32::from_be_bytes([hdr[20], hdr[21], hdr[22], hdr[23]]);
    Some((w, h))
}

/// Parses a plain `<major>_<minor>` tree version directory name. Variant trees such as
/// `3_25_ruthless` or `3_25_alternate` return `None`.
fn parse_tree_version(name: &str) -> Option<(u32, u32)> {
    let (major, minor) = name.split_once('_')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Lists `<version>/<basename>` files in plain sibling version directories, newest first.
fn collect_sibling_sheets(tree_root: &Path, tree_version: &str, basename: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(tree_root) else {
        return Vec::new();
    };
    let mut siblings: Vec<((u32, u32), PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter_map(|dir| {
            let name = dir.file_name()?.to_str()?;
            if name == tree_version {
                return None;
            }
            let version = parse_tree_version(name)?;
            let candidate = dir.join(basename);
            candidate.is_file().then_some((version, candidate))
        })
        .collect();
    siblings.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    siblings.into_iter().map(|(_, path)| path).collect()
}

/// Resolves a `PoE 1` sprite sheet file inside `TreeData/<ver>/`, `TreeData/`, or sibling versions.
///
/// Upstream `3_30/sprites.lua` references `jewel-3.png` and `jewel-radius.png`, which are stored
/// in `TreeData/3_29/` rather than `TreeData/3_30/`. The fallback takes the newest plain sibling
/// version whose sheet has the exact expected `(w, h)`, so a resized or variant sheet never
/// silently replaces it.
fn resolve_poe1_sheet(
    pob_src: &Path,
    tree_version: &str,
    basename: &str,
    expected_w: u32,
    expected_h: u32,
) -> Result<PathBuf, String> {
    let tree_root = pob_src.join("TreeData");
    let primary = tree_root.join(tree_version).join(basename);
    if primary.is_file() {
        return Ok(primary);
    }
    let root_candidate = tree_root.join(basename);
    if root_candidate.is_file() {
        return Ok(root_candidate);
    }
    collect_sibling_sheets(&tree_root, tree_version, basename)
        .into_iter()
        .find(|candidate| read_png_dimensions(candidate) == Some((expected_w, expected_h)))
        .ok_or_else(|| {
            format!(
                "missing PoE 1 sprite sheet '{basename}' ({expected_w}x{expected_h}) under {}",
                tree_root.display()
            )
        })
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

/// Copies the sheets of one tree version into `<out_dir>/tree/<version>/` and returns its
/// sprites, followed by the shared `legion` sprites.
fn export_poe1_tree_sprites(
    version: &str,
    raw: &RawPoe1Tree,
    legion: &TreeSprites,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<TreeSprites, String> {
    let mut tree_sprites = TreeSprites::new();
    let mut copied_sheets: HashSet<String> = HashSet::new();

    for (category, sheet) in &raw.sprites {
        let base = sheet_basename(&sheet.filename)?;
        let rel_sheet = format!("tree/{version}/{base}");
        if copied_sheets.insert(base.to_owned()) {
            let src = resolve_poe1_sheet(pob_src, version, base, sheet.w, sheet.h)?;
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
pub(crate) fn export_poe1_assets(
    raw_json: &str,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let raw: RawPoe1Assets = serde_json::from_str(raw_json)
        .map_err(|err| format!("failed to parse PoE 1 raw asset metadata: {err}"))?;
    let legion = export_poe1_legion_sprites(&raw.legion_sprites, pob_src, out_dir)?;
    let mut trees = BTreeMap::new();
    for (version, raw_tree) in raw.trees {
        let sprites = export_poe1_tree_sprites(&version, &raw_tree, &legion, pob_src, out_dir)?;
        check_tree_sprites(Game::Poe1, &version, TreeArtFormat::Poe1, &sprites)?;
        let art = TreeVersionArt {
            sprites,
            extra_images: raw_tree.extra_images,
            images: BTreeMap::new(),
            connection_art: BTreeMap::new(),
        };
        trees.insert(version, art);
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
