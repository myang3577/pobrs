//! Typed visual asset manifest emitted alongside exported `PoE 1` and `PoE 2` art.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};

/// A sprite rectangle inside a sprite sheet image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteRect {
    /// Relative path to the sheet under `assets/{game}/` (for example `"tree/skills-3.jpg"`).
    pub sheet: String,
    /// Left pixel coordinate inside the sheet.
    pub x: u32,
    /// Top pixel coordinate inside the sheet.
    pub y: u32,
    /// Width in pixels inside the sheet.
    pub w: u32,
    /// Height in pixels inside the sheet.
    pub h: u32,
    /// Pre-downscale width in pixels when the sheet was downscaled during export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig_w: Option<u32>,
    /// Pre-downscale height in pixels when the sheet was downscaled during export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig_h: Option<u32>,
}

/// A class illustration positioned on the passive tree canvas (`PoE 1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtraTreeImage {
    /// World-space X coordinate on the tree canvas.
    pub x: f64,
    /// World-space Y coordinate on the tree canvas.
    pub y: f64,
    /// Upstream image path or asset identifier.
    pub image: String,
}

/// Complete visual asset manifest for one game (`assets/{game}/manifest.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameAssetManifest {
    /// Game this manifest belongs to.
    pub game: Game,
    /// Passive tree version these tree assets match (for example `"3_30"` or `"0_5"`).
    pub tree_version: String,
    /// Upstream `PoB` commit hash used to export these assets.
    pub upstream_commit: String,
    /// Passive tree sprite rectangles grouped by normalized category name.
    pub tree_sprites: BTreeMap<String, BTreeMap<String, SpriteRect>>,
    /// Extra class illustrations positioned around the passive tree (`PoE 1`).
    #[serde(default)]
    pub extra_images: Vec<ExtraTreeImage>,
    /// Standalone UI and tree images keyed by logical name to relative path under `assets/{game}/`.
    pub ui_icons: BTreeMap<String, String>,
    /// Class and ascendancy portraits keyed by lowercase stem to relative path under
    /// `assets/{game}/`.
    pub ascendancy_portraits: BTreeMap<String, String>,
    /// Skill and support gem icon sprite rectangles (`PoE 2`; empty for `PoE 1`).
    #[serde(default)]
    pub gem_icons: BTreeMap<String, SpriteRect>,
    /// Skill gem hover background art sprite rectangles (`PoE 2`; empty for `PoE 1`).
    #[serde(default)]
    pub gem_backgrounds: BTreeMap<String, SpriteRect>,
    /// Granted effect id (for example `"FireballPlayer"`) to its exact key in [`Self::gem_icons`]
    /// (`PoE 2`; empty for `PoE 1`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill_icons: BTreeMap<String, String>,
    /// Content hash of this export (16 hex characters). It changes when exported files change,
    /// also for the same [`Self::upstream_commit`]. `None` for manifests that predate it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_hash: Option<String>,
}

impl GameAssetManifest {
    /// Loads and parses a visual asset manifest from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or is not valid manifest JSON.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let file =
            File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
        serde_json::from_reader(BufReader::new(file))
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))
    }
}
