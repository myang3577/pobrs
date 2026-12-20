//! `PoE 2` visual asset exporter: gem art, monster category icons, and UI images from the local
//! game install; passive tree sheets from GGG's `poe2-skilltree-export` for tagged versions; and
//! frozen pre-1.0 trees, connector art, and non-game UI icons preserved from `data/assets/poe2/`.

mod game_art;
pub(crate) mod naming;
pub(crate) mod tree;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use pob_core::Game;

pub use self::game_art::poe2_ui_files;
use self::game_art::{read_gem_art, read_monster_categories};
use self::naming::{resolve_skill_icons, slugify_name};
use self::tree::export_poe2_trees;
use super::dds_atlas::{
    AtlasSpec, DecodedAtlas, SheetWriteJob, grid_groups, insert_unique_sprites, pack_grid_group,
    write_sheet_batch,
};
use super::export::ExportAssetsConfig;
use super::export::frozen::FrozenCopier;
use super::manifest::GameAssetManifest;
use super::parallel::par_try_map;
use crate::assets::game_files::{OpenInstall, UiImages, export_ui_files};

#[derive(Clone, Copy)]
enum AtlasTarget {
    GemIcons,
    GemBackgrounds,
}

/// The `ui_icons` entries of the UI art, and the `PNG` files of the monster category icons.
type UiArt = (BTreeMap<String, String>, Vec<SheetWriteJob>);

/// Loads `PoE 2` granted-effect icon paths (`skills[id].icon`) from the `skill-icons.json` file
/// written by `prepare-extracted-skills`.
fn load_poe2_skill_icons(path: Option<&Path>) -> Result<BTreeMap<String, String>, String> {
    let path =
        path.ok_or_else(|| "PoE 2 asset export requires a skill-icons.json path".to_owned())?;
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let icons: BTreeMap<String, String> = serde_json::from_slice(&bytes)
        .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;
    if icons.is_empty() {
        return Err(format!("{} has no skill icons", path.display()));
    }
    Ok(icons)
}

/// Writes the UI images of the game, preserves the frozen non-game UI images, and returns the
/// `PNG` jobs for the monster category icons in `ui/monstercategory/`.
fn ui_art(
    install: &OpenInstall,
    ui: &UiImages,
    frozen: &GameAssetManifest,
    copier: &mut FrozenCopier<'_>,
    out_dir: &Path,
) -> Result<UiArt, String> {
    let mut ui_icons = BTreeMap::new();
    let game_ui_files = poe2_ui_files();
    let generated_ui: BTreeSet<&str> = game_ui_files.iter().map(|f| f.file.as_str()).collect();
    export_ui_files(install, ui, &game_ui_files, out_dir, &mut ui_icons)?;
    copier.preserve_ui_icons(
        frozen,
        &generated_ui,
        &["ui/monstercategory/"],
        &mut ui_icons,
    )?;
    let mut jobs = Vec::new();
    for (category, image) in read_monster_categories(install, ui)? {
        let slug = slugify_name(&category);
        let rel_path = format!("ui/monstercategory/{slug}.png");
        jobs.push(SheetWriteJob {
            path: out_dir.join(&rel_path),
            image,
        });
        ui_icons.insert(format!("monstercategory/{slug}"), rel_path);
    }
    Ok((ui_icons, jobs))
}

/// Exports all `PoE 2` visual assets and builds the [`GameAssetManifest`].
pub(crate) fn export_poe2_assets(
    config: &ExportAssetsConfig,
    frozen: &GameAssetManifest,
    install: &OpenInstall,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    if !config.atlas_tree_versions.is_empty() || !config.atlas_tree_art.is_empty() {
        return Err("PoE 2 asset export does not support Atlas trees".to_owned());
    }
    let ui = UiImages::read(&install.files)?;
    let gem_art = read_gem_art(install, &ui)?;

    let mut specs = Vec::new();
    let mut atlases: Vec<&DecodedAtlas> = Vec::new();
    let gem_arrays = [
        (&gem_art.icons, AtlasTarget::GemIcons),
        (&gem_art.backgrounds, AtlasTarget::GemBackgrounds),
    ];
    for (arrays, target) in gem_arrays {
        for array in arrays {
            specs.push(AtlasSpec {
                file_name: &array.file_name,
                coords: &array.coords,
                rel_subdir: "gems".to_owned(),
                target,
            });
            atlases.push(&array.atlas);
        }
    }
    let groups = grid_groups(&specs);
    let packed_groups = par_try_map(&groups, |_, group| {
        let members: Vec<_> = group.iter().map(|&idx| &specs[idx]).collect();
        let decoded: Vec<_> = group.iter().map(|&idx| atlases[idx]).collect();
        pack_grid_group(&members, &decoded, out_dir)
    })?;

    let mut copier = FrozenCopier::new(&config.frozen_dir, out_dir);
    let (ui_icons, mut sheet_jobs) = ui_art(install, &ui, frozen, &mut copier, out_dir)?;

    let mut gem_icons = BTreeMap::new();
    let mut gem_backgrounds = BTreeMap::new();
    for (group, packed) in groups.iter().zip(packed_groups) {
        sheet_jobs.extend(packed.sheet_jobs);
        for (&idx, sprites) in group.iter().zip(packed.sprites) {
            let spec = &specs[idx];
            match spec.target {
                AtlasTarget::GemIcons => {
                    insert_unique_sprites(spec.file_name, sprites, &mut gem_icons)?;
                }
                AtlasTarget::GemBackgrounds => {
                    insert_unique_sprites(spec.file_name, sprites, &mut gem_backgrounds)?;
                }
            }
        }
    }
    write_sheet_batch(&sheet_jobs)?;
    drop(sheet_jobs);

    let trees = export_poe2_trees(
        &config.tree_versions,
        &config.tree_art,
        &config.data_src,
        frozen,
        &mut copier,
        out_dir,
    )?;

    let mut ascendancy_portraits = BTreeMap::new();
    copier.preserve_portraits(frozen, &mut ascendancy_portraits)?;

    let raw_skill_icons = load_poe2_skill_icons(config.skill_icons.as_deref())?;
    let skill_icons = resolve_skill_icons(&raw_skill_icons, &gem_icons, &gem_art.unshown_icons)?;

    Ok(GameAssetManifest {
        game: Game::Poe2,
        upstream_commit: config.upstream_commit.clone(),
        trees,
        atlas_trees: BTreeMap::new(),
        ui_icons,
        ascendancy_portraits,
        gem_icons,
        gem_backgrounds,
        skill_icons,
        export_hash: None,
    })
}
