//! Synthetic GGG passive tree exports (`skilltree-export` and `atlastree-export` for `PoE 1`).

use std::path::Path;

use pob_data_gen::assets::dds::{RgbaImage, write_png};

use super::{sample_img_2x2, write_file};

/// The other `PoE 1` categories that the tree view needs. The fixture puts them on `skills-3.png`.
pub(crate) const POE1_OTHER_TREE_CATEGORIES: &[&str] = &[
    "ascendancy",
    "background",
    "frame",
    "groupBackground",
    "keystoneActive",
    "keystoneInactive",
    "line",
    "mastery",
    "masteryActiveEffect",
    "masteryActiveSelected",
    "masteryConnected",
    "masteryInactive",
    "normalInactive",
    "notableActive",
    "notableInactive",
    "startNode",
];

/// The sheets of [`poe1_export_json`]: `skills-3.png`, `jewel-3.png`, and `jewel-radius.png`.
const POE1_SPRITES: &str = r#"
    "normalActive": {
      "0.1246": {
        "filename": "https://web.poecdn.com/image/passive-skill/skills-0.png?ab",
        "coords": { "Art/a.png": { "x": 1, "y": 1, "w": 1, "h": 1 } }
      },
      "0.3835": {
        "filename": "https://web.poecdn.com/image/passive-skill/skills-3.png?abcd",
        "w": 2, "h": 2,
        "coords": { "Art/a.png": { "x": 0, "y": 0, "w": 2, "h": 2 } }
      }
    },
    "jewel": {
      "0.3835": {
        "filename": "https://web.poecdn.com/image/passive-skill/jewel-3.png?1234",
        "coords": { "JewelBlue": { "x": 0, "y": 0, "w": 2, "h": 2 } }
      }
    },
    "jewelRadius": {
      "1": {
        "filename": "https://web.poecdn.com/image/passive-skill/jewel-radius.png?9",
        "coords": { "JewelRadius": { "x": [7, 0], "y": [1, 0], "w": 2, "h": [5, 2] } }
      }
    }"#;

/// `data.json` of a `PoE 1` export: the sprites of [`POE1_SPRITES`], one `skills-3.png` sprite
/// in each of [`POE1_OTHER_TREE_CATEGORIES`], and two class illustrations out of order.
pub(crate) fn poe1_export_json() -> String {
    let others: Vec<String> = POE1_OTHER_TREE_CATEGORIES
        .iter()
        .map(|category| {
            format!(
                r#""{category}": {{ "0.3835": {{ "filename": "skills-3.png",
                   "coords": {{ "{category}": {{ "x": 0, "y": 0, "w": 1, "h": 1 }} }} }} }}"#
            )
        })
        .collect();
    format!(
        r#"{{
  "tree": "Default",
  "sprites": {{ {}, {POE1_SPRITES} }},
  "extraImages": {{
    "2": {{ "x": 3.5, "y": 4.0, "image": "Art/Dex.png" }},
    "1": {{ "x": 1.0, "y": 2.0, "image": "Art/Str.png" }}
  }}
}}"#,
        others.join(",")
    )
}

/// Writes a `PoE 1` export into `dir` with `skills` as its `skills-3.png`.
pub(crate) fn write_poe1_tree_art(dir: &Path, skills: &RgbaImage) -> Result<(), String> {
    let json = poe1_export_json();
    write_file(&dir.join("data.json"), json.as_bytes())?;
    write_file(&dir.join("ruthless.json"), json.as_bytes())?;
    let assets = dir.join("assets");
    write_png(&assets.join("skills-3.png"), skills)?;
    write_png(&assets.join("jewel-3.png"), &sample_img_2x2())?;
    write_png(&assets.join("jewel-radius.png"), &sample_img_2x2())
}

/// The `PoE 1` Atlas sprite categories required by the Atlas tree view.
pub(crate) const POE1_ATLAS_CATEGORIES: &[&str] = &[
    "atlasBackground",
    "background",
    "frame",
    "groupBackground",
    "keystoneActive",
    "keystoneInactive",
    "line",
    "mastery",
    "normalActive",
    "normalInactive",
    "notableActive",
    "notableInactive",
    "startNode",
    "wormholeActive",
    "wormholeInactive",
];

/// `data.json` of a `PoE 1` Atlas export (no `extraImages`, single-zoom `masteryOverlay`).
pub(crate) fn poe1_atlas_export_json() -> String {
    let mut entries: Vec<String> = POE1_ATLAS_CATEGORIES
        .iter()
        .map(|category| {
            format!(
                r#""{category}": {{ "0.3835": {{ "filename": "atlas-skills-3.png?1",
                   "coords": {{ "{category}": {{ "x": 0, "y": 0, "w": 2, "h": 2 }} }} }} }}"#
            )
        })
        .collect();
    entries.push(
        r#""masteryOverlay": { "1": { "filename": "atlas-mastery-overlay.png?2",
           "coords": { "MasteryOverlay": { "x": 0, "y": 0, "w": 2, "h": 2 } } } }"#
            .to_owned(),
    );
    format!(
        r#"{{ "tree": "Atlas", "sprites": {{ {} }} }}"#,
        entries.join(",")
    )
}

/// Writes a synthetic `PoE 1` Atlas export into `dir`.
pub(crate) fn write_poe1_atlas_art(dir: &Path, skills: &RgbaImage) -> Result<(), String> {
    let json = poe1_atlas_export_json();
    write_file(&dir.join("data.json"), json.as_bytes())?;
    let assets = dir.join("assets");
    write_png(&assets.join("atlas-skills-3.png"), skills)?;
    write_png(&assets.join("atlas-mastery-overlay.png"), &sample_img_2x2())
}
