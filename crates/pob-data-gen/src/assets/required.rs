//! The tree sprite categories that the UI draws each passive tree version with. An export without
//! one of them fails, so that the tree never silently falls back to plain shapes.

use std::collections::BTreeMap;

use pob_core::Game;

use super::manifest::TreeSprites;

/// The upstream art format of a tree version. It decides which categories the version has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TreeArtFormat {
    /// `PoE 1` `sprites.lua` sheets.
    Poe1,
    /// `PoE 2` trees before 1.0: `.dds.zst` texture arrays (`ddsCoords`).
    Poe2DdsArrays,
    /// `PoE 2` trees from 1.0: sheets (`spriteCoords`).
    Poe2Sheets,
}

/// The `PoE 1` categories of `sprites.lua` that the tree view reads.
const POE1_TREE_CATEGORIES: &[&str] = &[
    "ascendancy",
    "background",
    "frame",
    "groupBackground",
    "jewel",
    "keystoneActive",
    "keystoneInactive",
    "line",
    "mastery",
    "masteryActiveEffect",
    "masteryActiveSelected",
    "masteryConnected",
    "masteryInactive",
    "normalActive",
    "normalInactive",
    "notableActive",
    "notableInactive",
    "startNode",
];

/// The `PoE 2` categories that the tree view reads for every tree version.
const POE2_TREE_CATEGORIES: &[&str] = &[
    "ascendancyBackground",
    "frame",
    "frameDisabled",
    "groupBackground",
    "masteryActiveEffect",
    "skills",
    "skillsDisabled",
];

/// The `PoE 2` categories that only trees before 1.0 have: the art of socketed jewels, of
/// Distilled Emotions, and of timeless jewels and their rings.
const POE2_DDS_TREE_CATEGORIES: &[&str] = &["jewelSockets", "legion", "oils"];

/// Returns the tree sprite categories that the UI needs for a tree version of `format`.
fn required_tree_categories(format: TreeArtFormat) -> Vec<&'static str> {
    match format {
        TreeArtFormat::Poe1 => POE1_TREE_CATEGORIES.to_vec(),
        TreeArtFormat::Poe2Sheets => POE2_TREE_CATEGORIES.to_vec(),
        TreeArtFormat::Poe2DdsArrays => [POE2_TREE_CATEGORIES, POE2_DDS_TREE_CATEGORIES].concat(),
    }
}

/// Checks that the sprites of tree `version` have every category that the UI needs, each with
/// sprites.
///
/// # Errors
///
/// Returns an error that names the missing or empty categories.
pub(crate) fn check_tree_sprites(
    game: Game,
    version: &str,
    format: TreeArtFormat,
    sprites: &TreeSprites,
) -> Result<(), String> {
    let missing: Vec<&str> = required_tree_categories(format)
        .into_iter()
        .filter(|category| sprites.get(*category).is_none_or(BTreeMap::is_empty))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{game} tree {version} has no sprites in the categories that the tree view needs: {}",
        missing.join(", ")
    ))
}
