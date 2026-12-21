//! `PoE 2` passive tree art of each tree version: versions from 1.0 take their sprite sheets from
//! GGG's `poe2-skilltree-export` and their static orbit connector art from `data-src/poe2/tree/`,
//! while older versions (`0_1`..`0_5`) stay frozen in `data/assets/poe2/`.

mod connectors;
mod ggg_export;
mod half_gray;
mod sheet_files;
mod sheets;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pob_core::Game;

use self::connectors::Poe2Connectors;
use self::ggg_export::read_sheet_coords;
use self::half_gray::add_half_gray_copy;
pub(crate) use self::half_gray::half_gray;
pub(crate) use self::sheet_files::write_lossy_webp;
use self::sheets::export_tree_sheets;
use crate::assets::export::frozen::{FrozenCopier, preserve_frozen_tree};
use crate::assets::manifest::{GameAssetManifest, TreeVersionArt};
use crate::assets::required::{TreeArtFormat, check_tree_sprites};

/// Exports the art of every `PoE 2` tree version: GGG sheets plus connector art from
/// `data-src/poe2/tree/` for versions in `tree_art`, and preserved frozen trees for older versions.
pub(crate) fn export_poe2_trees(
    tree_versions: &[String],
    tree_art: &BTreeMap<String, PathBuf>,
    data_src: &Path,
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
    out_dir: &Path,
) -> Result<BTreeMap<String, TreeVersionArt>, String> {
    if let Some(version) = tree_art
        .keys()
        .find(|version| !tree_versions.iter().any(|v| v == *version))
    {
        return Err(format!(
            "PoE 2 tree {version} has a GGG export but is not exported"
        ));
    }
    let connectors = (!tree_art.is_empty())
        .then(|| Poe2Connectors::load(data_src))
        .transpose()?;
    let mut exported = BTreeMap::new();
    for version in tree_versions {
        let art = if let Some(export_dir) = tree_art.get(version) {
            let coords = read_sheet_coords(export_dir)?;
            let mut sprites =
                export_tree_sheets(version, &coords, &export_dir.join("assets"), out_dir)?;
            add_half_gray_copy(&mut sprites, "skills", "skillsDisabled", out_dir)?;
            add_half_gray_copy(&mut sprites, "frame", "frameDisabled", out_dir)?;
            check_tree_sprites(Game::Poe2, version, TreeArtFormat::Poe2Sheets, &sprites)?;
            let connectors = connectors
                .as_ref()
                .ok_or_else(|| "PoE 2 tree connectors not loaded".to_owned())?
                .export_version(version, out_dir)?;
            TreeVersionArt {
                sprites,
                extra_images: Vec::new(),
                images: connectors.images,
                connection_art: connectors.connection_art,
            }
        } else {
            let art = preserve_frozen_tree(Game::Poe2, version, frozen, copier)?;
            check_tree_sprites(
                Game::Poe2,
                version,
                TreeArtFormat::Poe2DdsArrays,
                &art.sprites,
            )?;
            art
        };
        if exported.insert(version.clone(), art).is_some() {
            return Err(format!("duplicate PoE 2 tree version '{version}'"));
        }
    }
    Ok(exported)
}
