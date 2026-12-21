//! The art of the `PoE 2` Atlas passive tree. GGG publishes no export of it, so the newest pinned
//! version comes from the game client: the node icons, the node frames, the start node of each
//! tree, the group and sub-tree backgrounds, the connection textures, and the Atlas Master
//! keystone icons. Older versions stay frozen in `data/assets/poe2/`.

mod sheets;
mod sources;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;

use self::sheets::{decode, pack_category, write_webp_files};
use self::sources::{Source, atlas_art_sources, file_name};
use crate::assets::export::ExportAssetsConfig;
use crate::assets::export::frozen::{FrozenCopier, preserve_frozen_atlas_tree};
use crate::assets::game_files::{OpenInstall, UiImages};
use crate::assets::manifest::{GameAssetManifest, TreeVersionArt};
use crate::assets::parallel::par_try_map;
use crate::assets::required::{TreeArtFormat, check_tree_sprites};
use crate::tree::export::build_poe2_atlas_tree;

/// Exports the art of every pinned `PoE 2` Atlas tree version.
pub(super) fn export_poe2_atlas_trees(
    config: &ExportAssetsConfig,
    frozen: &GameAssetManifest,
    install: &OpenInstall,
    ui: &UiImages,
    copier: &mut FrozenCopier<'_>,
    out_dir: &Path,
) -> Result<BTreeMap<String, TreeVersionArt>, String> {
    if !config.atlas_tree_art.is_empty() {
        return Err("the PoE 2 Atlas tree art comes from the game client, not a GGG export".into());
    }
    let newest = config.atlas_tree_versions.last();
    let mut atlas_trees = BTreeMap::new();
    for version in &config.atlas_tree_versions {
        let art = if Some(version) == newest {
            let source = config.install.client_build.to_string();
            export_client_atlas_tree(version, &source, install, ui, out_dir)?
        } else {
            preserve_frozen_atlas_tree(version, frozen, copier)?
        };
        check_tree_sprites(Game::Poe2, version, TreeArtFormat::Poe2Atlas, &art.sprites)?;
        if atlas_trees.insert(version.clone(), art).is_some() {
            return Err(format!("duplicate PoE 2 atlas tree version '{version}'"));
        }
    }
    Ok(atlas_trees)
}

/// Packs the art of the Atlas tree `version` that the client build `source` holds.
fn export_client_atlas_tree(
    version: &str,
    source: &str,
    install: &OpenInstall,
    ui: &UiImages,
    out_dir: &Path,
) -> Result<TreeVersionArt, String> {
    let atlas = build_poe2_atlas_tree(version, source, install)?;
    let sources = atlas_art_sources(install, &atlas)?;
    let rel_dir = format!("atlas/{version}");
    let mut sprites = BTreeMap::new();
    let mut files = Vec::new();
    for (category, category_sources) in &sources.sprites {
        let packed = pack_category(install, ui, &rel_dir, category, category_sources)?;
        if *category == "skills" {
            let gray = packed.half_gray();
            sprites.insert("skillsDisabled".to_owned(), gray.sprites);
            files.extend(gray.sheets);
        }
        sprites.insert((*category).to_owned(), packed.sprites);
        files.extend(packed.sheets);
    }

    // Several fields of the connection art can name one texture.
    let textures: Vec<&String> = sources
        .connections
        .values()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let decoded = par_try_map(&textures, |_, texture| {
        decode(install, ui, &Source::Texture((*texture).clone()))
    })?;
    let mut paths = BTreeMap::new();
    for (texture, image) in textures.into_iter().zip(decoded) {
        let rel_path = format!("{rel_dir}/connections/{}.webp", texture_stem(texture));
        paths.insert(texture, rel_path.clone());
        files.push((rel_path, image));
    }
    write_webp_files(&files, out_dir)?;
    let images = sources
        .connections
        .iter()
        .map(|(key, texture)| {
            paths
                .get(texture)
                .map(|path| (key.clone(), path.clone()))
                .ok_or_else(|| format!("atlas connection texture {texture} was not written"))
        })
        .collect::<Result<_, String>>()?;
    Ok(TreeVersionArt {
        sprites,
        extra_images: Vec::new(),
        images,
        connection_art: BTreeMap::from([("default".to_owned(), sources.connection_art)]),
    })
}

/// The file name of a texture without its `.dds` extension.
fn texture_stem(texture: &str) -> String {
    let name = file_name(texture);
    name.strip_suffix(".dds").unwrap_or(&name).to_owned()
}
