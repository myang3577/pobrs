//! The sheets of a `PoE 2` tree version from GGG's `grindinggear/poe2-skilltree-export` at the tag
//! of the version, as upstream `Export/Scripts/passivetree_ggg.lua` reads them: each sheet in
//! `assets/` has a `JSON` file of its rectangles. Upstream `TreeData/<version>/` holds the same
//! sheets.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::sheets::{RawSpriteCoord, RawSpriteCoords};
use crate::assets::manifest::read_json;

/// The sheets that upstream reads for every tree. Each class with ascendancies adds its
/// `background-<class>.json`.
const TREE_SHEETS: &[&str] = &[
    "frame.json",
    "background.json",
    "skills.json",
    "mastery-effect-active.json",
    "group-background.json",
];

#[derive(Deserialize)]
struct ExportClass {
    name: String,
    ascendancies: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct ExportData {
    classes: Vec<ExportClass>,
}

#[derive(Deserialize)]
struct Frame {
    frame: RawSpriteCoord,
}

#[derive(Deserialize)]
struct SheetMeta {
    /// The file name of the sheet, such as `skills.webp`.
    image: String,
}

#[derive(Deserialize)]
struct SheetFile {
    /// `<category>:<name>` to rectangle.
    frames: BTreeMap<String, Frame>,
    meta: SheetMeta,
}

/// The sprite name that upstream gives a `<category>:<name>` frame.
fn sprite_name(frame_name: &str) -> String {
    let (category, name) = frame_name.split_once(':').unwrap_or((frame_name, ""));
    match (category, name) {
        ("startNode", "MainCircle") => "BGTree".to_owned(),
        ("startNode", "MainCircleActive") => "BGTreeActive".to_owned(),
        ("frame", "AscendancyStartNode") => "AscendancyMiddle".to_owned(),
        _ if category.starts_with("class") => frame_name.to_owned(),
        (_, "") => category.to_owned(),
        _ => name.to_owned(),
    }
}

/// Reads the rectangles of the sheets that upstream draws from the export in `export_dir`, keyed
/// by sheet file name.
pub(super) fn read_sheet_coords(export_dir: &Path) -> Result<RawSpriteCoords, String> {
    let data: ExportData = read_json(&export_dir.join("data.json"))?;
    let class_sheets = data
        .classes
        .iter()
        .filter(|class| !class.ascendancies.is_empty())
        .map(|class| format!("background-{}.json", class.name.to_lowercase()));
    let sheet_files = TREE_SHEETS
        .iter()
        .map(|&name| name.to_owned())
        .chain(class_sheets);
    let assets_dir = export_dir.join("assets");
    let mut coords = RawSpriteCoords::new();
    for file in sheet_files {
        let sheet: SheetFile = read_json(&assets_dir.join(&file))?;
        let rects = sheet
            .frames
            .into_iter()
            .map(|(name, frame)| (sprite_name(&name), frame.frame))
            .collect();
        if coords.insert(sheet.meta.image.clone(), rects).is_some() {
            return Err(format!(
                "{file}: sheet '{}' is listed twice",
                sheet.meta.image
            ));
        }
    }
    Ok(coords)
}

#[cfg(test)]
mod tests {
    use super::sprite_name;

    #[test]
    fn frames_take_the_sprite_names_of_upstream() {
        assert_eq!(sprite_name("startNode:MainCircle"), "BGTree");
        assert_eq!(sprite_name("startNode:MainCircleActive"), "BGTreeActive");
        assert_eq!(sprite_name("frame:AscendancyStartNode"), "AscendancyMiddle");
        assert_eq!(sprite_name("classWitch:Class0"), "classWitch:Class0");
        assert_eq!(sprite_name("frame:PSSkillFrame"), "PSSkillFrame");
        assert_eq!(sprite_name("Background2"), "Background2");
    }
}
