//! Synthetic GGG passive tree exports: `skilltree-export` for `PoE 1` and `poe2-skilltree-export`
//! for `PoE 2`.

use std::path::Path;

use pob_data_gen::assets::dds::{RgbaImage, write_png};

use super::{gradient_img_4x4, sample_img_2x2, write_file, write_webp};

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

/// The sheets of the `PoE 2` export: the `JSON` file, the sheet, and its frames. Every sheet is
/// [`gradient_img_4x4`].
pub(crate) const POE2_TREE_SHEETS: &[(&str, &str, &str)] = &[
    (
        "background-witch.json",
        "background-witch.webp",
        r#""classWitch:Class0": { "frame": { "x": 0, "y": 0, "w": 4, "h": 4 } }"#,
    ),
    (
        "background.json",
        "background.webp",
        r#""background:Background2": { "frame": { "x": 0, "y": 0, "w": 4, "h": 4 } }"#,
    ),
    (
        "frame.json",
        "frame.webp",
        r#""frame:PSSkillFrame": { "frame": { "x": 0, "y": 0, "w": 2, "h": 2 } }"#,
    ),
    (
        "group-background.json",
        "group-background.webp",
        r#""startNode:MainCircle": { "frame": { "x": 0, "y": 0, "w": 4, "h": 4 } }"#,
    ),
    (
        "mastery-effect-active.json",
        "mastery-effect-active.webp",
        r#""masteryEffect:Art/effect.png": { "frame": { "x": 0, "y": 0, "w": 4, "h": 4 } }"#,
    ),
    (
        "skills.json",
        "skills.webp",
        r#""skills:Art/a.png": { "frame": { "x": 0, "y": 0, "w": 2, "h": 2 } },
           "skills:Art/b.png": { "frame": { "x": 2, "y": 2, "w": 2, "h": 2 } }"#,
    ),
];

/// A sheet `JSON` file of the `PoE 2` export.
pub(crate) fn poe2_sheet_json(image: &str, frames: &str) -> String {
    format!(r#"{{ "frames": {{ {frames} }}, "meta": {{ "image": "{image}", "scale": 1 }} }}"#)
}

/// Writes a `PoE 2` export into `dir`: Witch has ascendancies, Marauder has none and no sheet.
pub(crate) fn write_poe2_tree_art(dir: &Path) -> Result<(), String> {
    let data = r#"{ "classes": [
        { "name": "Marauder", "ascendancies": [] },
        { "name": "Witch", "ascendancies": [{ "id": "Witch1" }] }
    ] }"#;
    write_file(&dir.join("data.json"), data.as_bytes())?;
    let assets = dir.join("assets");
    for (json, image, frames) in POE2_TREE_SHEETS {
        write_file(
            &assets.join(json),
            poe2_sheet_json(image, frames).as_bytes(),
        )?;
        write_webp(&assets.join(image), &gradient_img_4x4())?;
    }
    Ok(())
}
