//! The tree sprite categories that the UI draws the passive tree with. An export without one of
//! them fails, so that the tree never silently falls back to plain shapes.

use std::collections::BTreeMap;

use pob_core::Game;

use super::manifest::GameAssetManifest;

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

/// The `PoE 2` categories that the tree view reads.
const POE2_TREE_CATEGORIES: &[&str] = &[
    "ascendancyBackground",
    "frame",
    "frameDisabled",
    "groupBackground",
    "masteryActiveEffect",
    "skills",
    "skillsDisabled",
];

/// Returns the tree sprite categories that the UI needs for `game`.
const fn required_tree_categories(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => POE1_TREE_CATEGORIES,
        Game::Poe2 => POE2_TREE_CATEGORIES,
    }
}

/// Checks that `manifest` has every tree sprite category that the UI needs, each with sprites.
///
/// # Errors
///
/// Returns an error that names the missing or empty categories.
pub(crate) fn check_tree_sprites(manifest: &GameAssetManifest) -> Result<(), String> {
    let missing: Vec<&str> = required_tree_categories(manifest.game)
        .iter()
        .copied()
        .filter(|category| {
            manifest
                .tree_sprites
                .get(*category)
                .is_none_or(BTreeMap::is_empty)
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} tree {} has no sprites in the categories that the tree view needs: {}",
        manifest.game,
        manifest.tree_version,
        missing.join(", ")
    ))
}
