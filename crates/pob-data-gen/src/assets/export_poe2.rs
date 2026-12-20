//! `PoE 2` visual asset exporter (exports the tree art of each tree version, transcodes gem and UI
//! `.dds.zst` atlases to `PNG` and the large tree art to lossy `WebP`, copies UI art).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

use super::dds::crop_rgba;
use super::dds_atlas::{
    AtlasSpec, DecodedAtlas, RawDdsCoords, SheetFormat, SheetWriteJob, checked_slice_index,
    decode_all_atlases, grid_groups, insert_unique_sprites, pack_grid_group, write_sheet_batch,
};
use super::export::copy_dir_images;
use super::manifest::GameAssetManifest;
use super::parallel::par_try_map;
use super::poe2_naming::{resolve_skill_icons, slugify_name};
use super::poe2_tree::{RawPoe2Tree, TreeArrays, export_poe2_trees};

#[derive(Deserialize)]
struct RawPoe2Assets {
    upstream_commit: String,
    /// The art of each exported tree version, keyed by version.
    trees: BTreeMap<String, RawPoe2Tree>,
    #[serde(default)]
    skill_dds_coords: RawDdsCoords,
    #[serde(default)]
    ui_dds_coords: RawDdsCoords,
    /// Granted effect id to upstream skill icon path (`skills[id].icon`).
    #[serde(default)]
    skill_icons: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
enum AtlasTarget {
    GemIcons,
    GemBackgrounds,
    MonsterCategories,
    /// The texture array of the tree version at this index of [`TreeArrays`].
    Tree(usize),
}

fn collect_atlas_specs<'a>(
    raw: &'a RawPoe2Assets,
    tree_arrays: &TreeArrays<'a>,
    skills_dir: &Path,
    assets_src: &Path,
) -> Vec<AtlasSpec<'a, AtlasTarget>> {
    let mut specs = Vec::new();
    for (file_name, coords) in &raw.skill_dds_coords {
        let target = if file_name.starts_with("gem-backgrounds_") {
            AtlasTarget::GemBackgrounds
        } else {
            AtlasTarget::GemIcons
        };
        specs.push(AtlasSpec {
            dds_path: skills_dir.join(file_name),
            file_name,
            coords,
            rel_subdir: "gems".to_owned(),
            downscale: true,
            format: SheetFormat::Png,
            target,
        });
    }
    for (file_name, coords) in &raw.ui_dds_coords {
        specs.push(AtlasSpec {
            dds_path: assets_src.join(file_name),
            file_name,
            coords,
            rel_subdir: "ui/monstercategory".to_owned(),
            downscale: false,
            format: SheetFormat::Png,
            target: AtlasTarget::MonsterCategories,
        });
    }
    for (idx, array) in tree_arrays.iter().enumerate() {
        specs.push(AtlasSpec {
            dds_path: array.dds_path.clone(),
            file_name: array.file_name,
            coords: array.coords,
            rel_subdir: "tree/arrays".to_owned(),
            downscale: false,
            format: array.format,
            target: AtlasTarget::Tree(idx),
        });
    }
    specs
}

/// The `PNG` files of the monster category icons, and their `ui_icons` entries.
type MonsterIcons = (Vec<SheetWriteJob>, Vec<(String, String)>);

/// Crops each monster category icon out of its slice into its own `PNG`.
fn pack_monster_atlas(
    spec: &AtlasSpec<'_, AtlasTarget>,
    decoded: &DecodedAtlas,
    out_dir: &Path,
) -> Result<MonsterIcons, String> {
    let mut sheet_jobs = Vec::with_capacity(spec.coords.len());
    let mut ui_icons = Vec::with_capacity(spec.coords.len());
    for (name, coord) in spec.coords {
        let idx = checked_slice_index(spec.file_name, name, coord.slice)?;
        let slice = decoded
            .slices
            .get(idx)
            .ok_or_else(|| format!("{}: slice {} out of range", spec.file_name, coord.slice))?;
        let cropped = match coord.rect {
            Some([x, y, w, h]) => crop_rgba(slice, x, y, w, h)?,
            None => slice.clone(),
        };
        let slug = slugify_name(name);
        let rel_path = format!("{}/{slug}.png", spec.rel_subdir);
        sheet_jobs.push(SheetWriteJob {
            path: out_dir.join(&rel_path),
            image: cropped,
            format: SheetFormat::Png,
        });
        ui_icons.push((format!("monstercategory/{slug}"), rel_path));
    }
    Ok((sheet_jobs, ui_icons))
}

/// Exports all `PoE 2` visual assets and builds the [`GameAssetManifest`].
///
/// `tree_art` holds the GGG `poe2-skilltree-export` of each tree version from 1.0.
pub(crate) fn export_poe2_assets(
    raw_json: &str,
    pob_src: &Path,
    tree_art: &BTreeMap<String, PathBuf>,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let raw: RawPoe2Assets = serde_json::from_str(raw_json)
        .map_err(|err| format!("failed to parse PoE 2 raw asset metadata: {err}"))?;
    let skills_dir = pob_src.join("Data").join("Skills");
    let assets_src = pob_src.join("Assets");

    let tree_arrays = TreeArrays::collect(&raw.trees, pob_src)?;
    let specs = collect_atlas_specs(&raw, &tree_arrays, &skills_dir, &assets_src);
    let decoded_atlases = decode_all_atlases(&specs)?;
    let is_grid = |target: &AtlasTarget| !matches!(target, AtlasTarget::MonsterCategories);
    let groups = grid_groups(&specs, is_grid);
    let packed_groups = par_try_map(&groups, |_, group| {
        let members: Vec<_> = group.iter().map(|&idx| &specs[idx]).collect();
        let decoded: Vec<_> = group.iter().map(|&idx| &decoded_atlases[idx]).collect();
        pack_grid_group(&members, &decoded, out_dir)
    })?;
    let monster_specs: Vec<usize> = (0..specs.len())
        .filter(|&idx| !is_grid(&specs[idx].target))
        .collect();
    let packed_monsters = par_try_map(&monster_specs, |_, &idx| {
        pack_monster_atlas(&specs[idx], &decoded_atlases[idx], out_dir)
    })?;
    drop(decoded_atlases);

    let mut ui_icons = BTreeMap::new();
    copy_dir_images(
        &assets_src,
        &out_dir.join("ui"),
        "ui",
        None,
        false,
        &mut ui_icons,
    )?;

    let mut sheet_jobs = Vec::new();
    for (jobs, icons) in packed_monsters {
        sheet_jobs.extend(jobs);
        ui_icons.extend(icons);
    }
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
                AtlasTarget::MonsterCategories => {}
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
