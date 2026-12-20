//! `PoE 2` visual asset exporter: the gem art, the monster category icons, and the UI images of
//! the game files; the tree art of each tree version; and the other UI art of upstream. It packs
//! the gem art and the tree arrays into `PNG` or lossy `WebP` sheets.

mod game_art;
pub(crate) mod naming;
pub(crate) mod tree;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

pub use self::game_art::POE2_UI_FILES;
use self::game_art::{read_gem_art, read_monster_categories, write_ui_files};
use self::naming::{resolve_skill_icons, slugify_name};
use self::tree::{RawPoe2Tree, TreeArrays, export_poe2_trees};
use super::dds_atlas::{
    AtlasSpec, DecodedAtlas, SheetFormat, SheetWriteJob, decode_dds_arrays, grid_groups,
    insert_unique_sprites, pack_grid_group, write_sheet_batch,
};
use super::export::{copy_file, sorted_dir_images};
use super::manifest::GameAssetManifest;
use super::parallel::par_try_map;
use crate::assets::game_files::{OpenInstall, UiImages};

#[derive(Deserialize)]
struct RawPoe2Assets {
    upstream_commit: String,
    /// The art of each exported tree version, keyed by version.
    trees: BTreeMap<String, RawPoe2Tree>,
    /// Granted effect id to upstream skill icon path (`skills[id].icon`).
    #[serde(default)]
    skill_icons: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
enum AtlasTarget {
    GemIcons,
    GemBackgrounds,
    /// The texture array of the tree version at this index of [`TreeArrays`].
    Tree(usize),
}

/// The `PNG` files of the monster category icons, and their `ui_icons` entries.
type MonsterIcons = (Vec<SheetWriteJob>, Vec<(String, String)>);

/// The monster category icons in `ui/monstercategory/`.
fn monster_icon_jobs(
    install: &OpenInstall,
    ui: &UiImages,
    out_dir: &Path,
) -> Result<MonsterIcons, String> {
    let mut jobs = Vec::new();
    let mut ui_icons = Vec::new();
    for (category, image) in read_monster_categories(install, ui)? {
        let slug = slugify_name(&category);
        let rel_path = format!("ui/monstercategory/{slug}.png");
        jobs.push(SheetWriteJob {
            path: out_dir.join(&rel_path),
            image,
            format: SheetFormat::Png,
        });
        ui_icons.push((format!("monstercategory/{slug}"), rel_path));
    }
    Ok((jobs, ui_icons))
}

/// Writes the UI images of the game, and copies the other images of upstream `src/Assets/`.
fn export_ui_files(
    install: &OpenInstall,
    ui: &UiImages,
    pob_src: &Path,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let ui_dir = out_dir.join("ui");
    write_ui_files(install, ui, &ui_dir)?;
    let from_game: BTreeSet<&str> = POE2_UI_FILES.iter().map(|(file, _)| *file).collect();
    for (src, file_name, _) in sorted_dir_images(&pob_src.join("Assets"))? {
        if !from_game.contains(file_name.as_str()) {
            copy_file(&src, &ui_dir.join(&file_name))?;
        }
    }
    for (_, file_name, stem) in sorted_dir_images(&ui_dir)? {
        ui_icons.insert(stem, format!("ui/{file_name}"));
    }
    Ok(())
}

/// Exports all `PoE 2` visual assets and builds the [`GameAssetManifest`].
///
/// `tree_art` holds the GGG `poe2-skilltree-export` of each tree version from 1.0.
pub(crate) fn export_poe2_assets(
    raw_json: &str,
    pob_src: &Path,
    install: &OpenInstall,
    tree_art: &BTreeMap<String, PathBuf>,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let raw: RawPoe2Assets = serde_json::from_str(raw_json)
        .map_err(|err| format!("failed to parse PoE 2 raw asset metadata: {err}"))?;
    let ui = UiImages::read(&install.files)?;
    let gem_art = read_gem_art(install, &ui)?;
    let tree_arrays = TreeArrays::collect(&raw.trees, pob_src)?;
    let tree_paths: Vec<&Path> = tree_arrays
        .iter()
        .map(|array| array.dds_path.as_path())
        .collect();
    let tree_atlases = decode_dds_arrays(&tree_paths)?;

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
                format: SheetFormat::Png,
                target,
            });
            atlases.push(&array.atlas);
        }
    }
    for (idx, (array, atlas)) in tree_arrays.iter().zip(&tree_atlases).enumerate() {
        specs.push(AtlasSpec {
            file_name: array.file_name,
            coords: array.coords,
            rel_subdir: "tree/arrays".to_owned(),
            format: array.format,
            target: AtlasTarget::Tree(idx),
        });
        atlases.push(atlas);
    }
    let groups = grid_groups(&specs);
    let packed_groups = par_try_map(&groups, |_, group| {
        let members: Vec<_> = group.iter().map(|&idx| &specs[idx]).collect();
        let decoded: Vec<_> = group.iter().map(|&idx| atlases[idx]).collect();
        pack_grid_group(&members, &decoded, out_dir)
    })?;

    let mut ui_icons = BTreeMap::new();
    export_ui_files(install, &ui, pob_src, out_dir, &mut ui_icons)?;
    let (mut sheet_jobs, monster_icons) = monster_icon_jobs(install, &ui, out_dir)?;
    ui_icons.extend(monster_icons);

    let mut gem_icons = BTreeMap::new();
    let mut gem_backgrounds = BTreeMap::new();
    let mut tree_array_sprites = vec![Vec::new(); tree_arrays.len()];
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
                AtlasTarget::Tree(array) => tree_array_sprites[array] = sprites,
            }
        }
    }
    write_sheet_batch(&sheet_jobs)?;
    drop(sheet_jobs);
    let trees = export_poe2_trees(
        &raw.trees,
        &tree_arrays,
        tree_array_sprites,
        pob_src,
        tree_art,
        out_dir,
    )?;

    let skill_icons = resolve_skill_icons(&raw.skill_icons, &gem_icons);
    Ok(GameAssetManifest {
        game: Game::Poe2,
        upstream_commit: raw.upstream_commit,
        trees,
        ui_icons,
        ascendancy_portraits: BTreeMap::new(),
        gem_icons,
        gem_backgrounds,
        skill_icons,
        export_hash: None,
    })
}
