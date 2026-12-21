//! `PoE 2` passive tree art of each tree version: the target version takes its sprite sheets from
//! the local game install (`Art/UIImages1.txt`, `.datc64` tables, `Metadata/PassiveSkillGraph.psg`,
//! and `DDS` textures) and its static orbit connector art from `data-src/poe2/tree/`, while older
//! versions (`0_1`..`0_5`) stay frozen in `data/assets/poe2/`.

mod connectors;
mod game_art;
mod half_gray;
mod sheet_files;

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;

use self::connectors::Poe2Connectors;
use self::game_art::export_game_tree_sprites;
pub(crate) use self::half_gray::half_gray;
pub(crate) use self::sheet_files::write_lossy_webp;
use crate::assets::export::ExportAssetsConfig;
use crate::assets::export::frozen::{FrozenCopier, preserve_frozen_tree};
use crate::assets::game_files::{OpenInstall, UiImages};
use crate::assets::manifest::{GameAssetManifest, TreeVersionArt};
use crate::assets::required::{TreeArtFormat, check_tree_sprites};

/// Exports the art of every `PoE 2` tree version: live game-file sheets plus connector art from
/// `data-src/poe2/tree/` for `target_tree`, and preserved frozen trees for older versions.
pub(crate) fn export_poe2_trees(
    config: &ExportAssetsConfig,
    install: &OpenInstall,
    ui: &UiImages,
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
    out_dir: &Path,
) -> Result<BTreeMap<String, TreeVersionArt>, String> {
    let target_tree = config.target_tree.as_deref();
    if let Some(target) = target_tree
        && !config.tree_versions.iter().any(|v| v == target)
    {
        return Err(format!(
            "PoE 2 target tree {target} is not in the exported tree versions"
        ));
    }
    let connectors = target_tree
        .map(|_| Poe2Connectors::load(&config.data_src))
        .transpose()?;
    let mut exported = BTreeMap::new();
    for version in &config.tree_versions {
        let art = if target_tree == Some(version.as_str()) {
            let sprites = export_game_tree_sprites(version, install, ui, out_dir)?;
            check_tree_sprites(Game::Poe2, version, TreeArtFormat::Poe2, &sprites)?;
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
            check_tree_sprites(Game::Poe2, version, TreeArtFormat::Poe2, &art.sprites)?;
            art
        };
        if exported.insert(version.clone(), art).is_some() {
            return Err(format!("duplicate PoE 2 tree version '{version}'"));
        }
    }
    if let Some(target) = target_tree
        && let Some(art) = exported.get(target)
    {
        check_live_files_not_frozen(target, art, copier)?;
    }
    Ok(exported)
}

/// Fails when the export of the target tree wrote a file that the frozen copier staged for an
/// older tree: the older tree would show the art of the new client.
fn check_live_files_not_frozen(
    target: &str,
    art: &TreeVersionArt,
    copier: &FrozenCopier<'_>,
) -> Result<(), String> {
    let sheets = art.sprites.values().flat_map(BTreeMap::values);
    let files = sheets.map(|rect| &rect.sheet).chain(art.images.values());
    for rel_path in files {
        if copier.staged(rel_path) {
            return Err(format!(
                "PoE 2 tree {target} overwrites the frozen file {rel_path} of an older tree; \
                 frozen trees must not reference files under tree/{target}/"
            ));
        }
    }
    Ok(())
}
