//! The art of one `PoE 1` tree version from GGG's `grindinggear/skilltree-export` at the tag of
//! the version: the sheets in `assets/`, and their rectangles in the `sprites` of `data.json`.
//! Upstream `TreeData/<version>/` holds the same sheets, and its `sprites.lua` the same rectangles.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{RawSpriteCoord, TreeSheetCopy};
use crate::assets::manifest::{ExtraTreeImage, TreeSprites, read_json};

/// The zoom level of the sheets that upstream `PassiveTree.lua` draws (`skills-3.jpg`, ...).
const TREE_ZOOM: &str = "0.3835";
/// The zoom level of the sheets that have only one size (`jewel-radius.png`).
const SINGLE_ZOOM: &str = "1";

/// A coordinate of a sprite. Some sprites list more than one value; upstream takes the last.
#[derive(Deserialize)]
#[serde(untagged)]
enum Coord {
    One(u32),
    Many(Vec<u32>),
}

impl Coord {
    fn value(&self) -> Option<u32> {
        match self {
            Self::One(value) => Some(*value),
            Self::Many(values) => values.last().copied(),
        }
    }
}

#[derive(Deserialize)]
struct ExportCoord {
    x: Coord,
    y: Coord,
    w: Coord,
    h: Coord,
}

impl ExportCoord {
    fn rect(&self) -> Option<RawSpriteCoord> {
        Some(RawSpriteCoord {
            x: self.x.value()?,
            y: self.y.value()?,
            w: self.w.value()?,
            h: self.h.value()?,
        })
    }
}

#[derive(Deserialize)]
struct ExportSheet {
    filename: String,
    coords: BTreeMap<String, ExportCoord>,
}

/// A sheet of one zoom level.
struct Sheet {
    /// The `URL` of the sheet, such as `https://web.poecdn.com/image/passive-skill/skills-3.jpg?1`.
    filename: String,
    coords: BTreeMap<String, RawSpriteCoord>,
}

#[derive(Deserialize)]
struct ExportData {
    /// Sprite category to zoom level to sheet.
    sprites: BTreeMap<String, BTreeMap<String, ExportSheet>>,
    /// The class illustrations, keyed by the 1-based class number (absent in Atlas exports).
    #[serde(default, rename = "extraImages")]
    extra_images: BTreeMap<String, ExtraTreeImage>,
}

/// The art of one tree version.
struct TreeExport {
    /// The `assets/` folder of the export.
    assets_dir: PathBuf,
    /// The sheet of each sprite category.
    sheets: BTreeMap<String, Sheet>,
    /// The class illustrations, in class order.
    extra_images: Vec<ExtraTreeImage>,
}

/// Reads `json_file` (for example `data.json` or `ruthless.json`) of the export in `export_dir`.
fn read_tree_export(export_dir: &Path, json_file: &str) -> Result<TreeExport, String> {
    let path = export_dir.join(json_file);
    let data: ExportData = read_json(&path)?;
    let mut sheets = BTreeMap::new();
    for (category, mut zooms) in data.sprites {
        let sheet = zooms
            .remove(TREE_ZOOM)
            .or_else(|| zooms.remove(SINGLE_ZOOM))
            .ok_or_else(|| {
                format!(
                    "{}: sprite category '{category}' has no {TREE_ZOOM} or {SINGLE_ZOOM} sheet",
                    path.display()
                )
            })?;
        let mut coords = BTreeMap::new();
        for (name, coord) in sheet.coords {
            let rect = coord.rect().ok_or_else(|| {
                format!(
                    "{}: sprite '{name}' has an empty coordinate list",
                    path.display()
                )
            })?;
            coords.insert(name, rect);
        }
        let filename = sheet.filename;
        sheets.insert(category, Sheet { filename, coords });
    }
    let mut numbered = Vec::with_capacity(data.extra_images.len());
    for (key, image) in data.extra_images {
        let number: u32 = key
            .parse()
            .map_err(|err| format!("{}: extra image key '{key}': {err}", path.display()))?;
        numbered.push((number, image));
    }
    numbered.sort_by_key(|(number, _)| *number);
    Ok(TreeExport {
        assets_dir: export_dir.join("assets"),
        sheets,
        extra_images: numbered.into_iter().map(|(_, image)| image).collect(),
    })
}

/// Copies the sheets of one tree or Atlas tree version from its GGG export in `export_dir`
/// (`json_file`) into `<out_dir>/<rel_prefix>/`. Returns the sprites and any class illustrations.
pub(super) fn export_ggg_tree_sheets(
    rel_prefix: &str,
    export_dir: &Path,
    json_file: &str,
    out_dir: &Path,
) -> Result<(TreeSprites, Vec<ExtraTreeImage>), String> {
    let export = read_tree_export(export_dir, json_file)?;
    let mut copy = TreeSheetCopy::new(rel_prefix, out_dir);
    for (category, sheet) in &export.sheets {
        copy.add(category, &sheet.filename, &sheet.coords, |base| {
            let src = export.assets_dir.join(base);
            if src.is_file() {
                Ok(src)
            } else {
                Err(format!("missing PoE 1 tree sheet {}", src.display()))
            }
        })?;
    }
    Ok((copy.sprites, export.extra_images))
}
