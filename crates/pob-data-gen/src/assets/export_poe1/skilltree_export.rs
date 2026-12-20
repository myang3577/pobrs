//! The art of one `PoE 1` tree version from GGG's `grindinggear/skilltree-export` at the tag of
//! the version: the sheets in `assets/`, and their rectangles in the `sprites` of `data.json`.
//! Upstream `TreeData/<version>/` holds the same sheets, and its `sprites.lua` the same rectangles.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::RawSpriteCoord;
use crate::assets::manifest::{ExtraTreeImage, read_json};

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
pub(super) struct Sheet {
    /// The `URL` of the sheet, such as `https://web.poecdn.com/image/passive-skill/skills-3.jpg?1`.
    pub(super) filename: String,
    pub(super) coords: BTreeMap<String, RawSpriteCoord>,
}

#[derive(Deserialize)]
struct ExportData {
    /// Sprite category to zoom level to sheet.
    sprites: BTreeMap<String, BTreeMap<String, ExportSheet>>,
    /// The class illustrations, keyed by the 1-based class number.
    #[serde(rename = "extraImages")]
    extra_images: BTreeMap<String, ExtraTreeImage>,
}

/// The art of one tree version.
pub(super) struct TreeExport {
    /// The `assets/` folder of the export.
    pub(super) assets_dir: PathBuf,
    /// The sheet of each sprite category.
    pub(super) sheets: BTreeMap<String, Sheet>,
    /// The class illustrations, in class order.
    pub(super) extra_images: Vec<ExtraTreeImage>,
}

/// Reads `data.json` of the export in `export_dir`.
pub(super) fn read_tree_export(export_dir: &Path) -> Result<TreeExport, String> {
    let path = export_dir.join("data.json");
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
