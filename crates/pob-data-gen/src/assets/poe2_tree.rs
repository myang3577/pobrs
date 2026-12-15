//! `PoE 2` passive tree art of each tree version, as upstream `PassiveTree.lua` loads it from
//! `TreeData/<version>/`: trees before 1.0 in `.dds.zst` texture arrays (`ddsCoords`), 1.0 and
//! later in sheets (`spriteCoords`).

mod dds_arrays;
mod half_gray;
mod sheet_files;
mod sheets;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use self::dds_arrays::{array_art, sprite_category};
use self::half_gray::add_half_gray_copy;
pub(crate) use self::sheet_files::write_lossy_webp;
use self::sheets::{RawSpriteCoords, export_tree_sheets};
use super::dds_atlas::{RawDdsCoord, RawDdsCoords, SheetFormat, insert_unique_sprites};
use super::export::copy_file;
use super::manifest::{SpriteRect, TreeSprites, TreeVersionArt};
use super::required::{TreeArtFormat, check_tree_sprites};
use pob_core::Game;

/// The raw art of one tree version.
#[derive(Deserialize)]
pub(crate) struct RawPoe2Tree {
    /// The sheets of trees from 1.0.
    #[serde(default)]
    sprite_coords: Option<RawSpriteCoords>,
    /// The texture arrays of trees before 1.0.
    #[serde(default)]
    dds_coords: Option<RawDdsCoords>,
    /// Standalone images (connector art) keyed by upstream asset name to file name.
    #[serde(default)]
    assets: BTreeMap<String, String>,
    /// Upstream `connectionArt`.
    #[serde(default)]
    connection_art: BTreeMap<String, String>,
}

impl RawPoe2Tree {
    fn format(&self, version: &str) -> Result<TreeArtFormat, String> {
        match (&self.sprite_coords, &self.dds_coords) {
            (Some(_), None) => Ok(TreeArtFormat::Poe2Sheets),
            (None, Some(_)) => Ok(TreeArtFormat::Poe2DdsArrays),
            _ => Err(format!(
                "PoE 2 tree {version} must have exactly one of sprite coords and DDS coords"
            )),
        }
    }
}

/// A texture array of a tree version that the tree view draws.
pub(crate) struct TreeArray<'a> {
    pub(crate) version: &'a str,
    pub(crate) file_name: &'a str,
    pub(crate) coords: &'a BTreeMap<String, RawDdsCoord>,
    pub(crate) dds_path: PathBuf,
    pub(crate) format: SheetFormat,
}

/// The texture arrays of every tree version before 1.0. The caller decodes and packs them with
/// the other `PoE 2` arrays, in parallel.
pub(crate) struct TreeArrays<'a>(Vec<TreeArray<'a>>);

impl<'a> TreeArrays<'a> {
    pub(crate) fn collect(
        trees: &'a BTreeMap<String, RawPoe2Tree>,
        pob_src: &Path,
    ) -> Result<Self, String> {
        let mut arrays = Vec::new();
        for (version, tree) in trees {
            let tree_dir = pob_src.join("TreeData").join(version);
            for (file_name, coords) in tree.dds_coords.iter().flatten() {
                if let Some(art) = array_art(file_name)? {
                    arrays.push(TreeArray {
                        version,
                        file_name,
                        coords,
                        dds_path: tree_dir.join(file_name),
                        format: art.sheet_format(),
                    });
                }
            }
        }
        Ok(Self(arrays))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &TreeArray<'a>> {
        self.0.iter()
    }

    pub(crate) const fn len(&self) -> usize {
        self.0.len()
    }
}

/// Sorts the packed sprites of the texture arrays of `version` into manifest categories.
fn array_sprites(
    version: &str,
    arrays: &TreeArrays<'_>,
    packed: &mut [Vec<(String, SpriteRect)>],
) -> Result<TreeSprites, String> {
    let mut tree_sprites = TreeSprites::new();
    for (array, sprites) in arrays.iter().zip(packed.iter_mut()) {
        if array.version != version {
            continue;
        }
        let Some(art) = array_art(array.file_name)? else {
            continue;
        };
        for (name, rect) in sprites.drain(..) {
            let target = tree_sprites
                .entry(sprite_category(art, &name).to_owned())
                .or_default();
            insert_unique_sprites(array.file_name, [(name, rect)], target)?;
        }
    }
    Ok(tree_sprites)
}

/// Copies the connector art of `tree_dir` into `<out_dir>/tree/<version>/orbits/` and returns its
/// paths by upstream asset name.
fn export_connector_images(
    version: &str,
    assets: &BTreeMap<String, String>,
    tree_dir: &Path,
    out_dir: &Path,
) -> Result<BTreeMap<String, String>, String> {
    let mut images = BTreeMap::new();
    for (key, file_name) in assets {
        let src = tree_dir.join(file_name);
        if !src.is_file() {
            return Err(format!("missing PoE 2 orbit connector {}", src.display()));
        }
        let rel_path = format!("tree/{version}/orbits/{file_name}");
        copy_file(&src, &out_dir.join(&rel_path))?;
        images.insert(key.clone(), rel_path);
    }
    Ok(images)
}

/// Exports the art of every tree version. `array_packs` holds the packed sprites of each of
/// `arrays`, whose sheets are already written.
pub(crate) fn export_poe2_trees(
    trees: &BTreeMap<String, RawPoe2Tree>,
    arrays: &TreeArrays<'_>,
    mut array_packs: Vec<Vec<(String, SpriteRect)>>,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<BTreeMap<String, TreeVersionArt>, String> {
    let mut exported = BTreeMap::new();
    for (version, tree) in trees {
        let tree_dir = pob_src.join("TreeData").join(version);
        let format = tree.format(version)?;
        let mut sprites = match &tree.sprite_coords {
            Some(coords) => export_tree_sheets(version, coords, &tree_dir, out_dir)?,
            None => array_sprites(version, arrays, &mut array_packs)?,
        };
        add_half_gray_copy(&mut sprites, "skills", "skillsDisabled", out_dir)?;
        add_half_gray_copy(&mut sprites, "frame", "frameDisabled", out_dir)?;
        check_tree_sprites(Game::Poe2, version, format, &sprites)?;
        let art = TreeVersionArt {
            sprites,
            extra_images: Vec::new(),
            images: export_connector_images(version, &tree.assets, &tree_dir, out_dir)?,
            connection_art: tree.connection_art.clone(),
        };
        exported.insert(version.clone(), art);
    }
    Ok(exported)
}
