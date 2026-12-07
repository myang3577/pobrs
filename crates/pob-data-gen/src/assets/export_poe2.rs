//! `PoE 2` visual asset exporter (transcodes `.dds.zst` atlases to `PNG`, copies UI/orbit art).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

use super::atlas::{DEFAULT_MAX_SHEET_DIM, pack_slices_grid, remap_dds_rect};
use super::dds::{RawDdsArray, RgbaImage, crop_rgba, downscale_box, write_png};
use super::export::{copy_dir_images, copy_file};
use super::manifest::{GameAssetManifest, SpriteRect};
use super::parallel::par_try_map;

#[derive(Deserialize)]
struct RawDdsCoord {
    /// 1-based slice index into the `.dds.zst` texture array.
    slice: u32,
    /// Optional `[x, y, w, h]` sub-rectangle inside that slice.
    #[serde(default)]
    rect: Option<[u32; 4]>,
}

#[derive(Deserialize)]
struct RawPoe2Assets {
    tree_version: String,
    upstream_commit: String,
    #[serde(default)]
    tree_dds_coords: BTreeMap<String, BTreeMap<String, RawDdsCoord>>,
    #[serde(default)]
    tree_assets: BTreeMap<String, String>,
    #[serde(default)]
    skill_dds_coords: BTreeMap<String, BTreeMap<String, RawDdsCoord>>,
    #[serde(default)]
    ui_dds_coords: BTreeMap<String, BTreeMap<String, RawDdsCoord>>,
    /// Granted effect id to upstream skill icon path (`skills[id].icon`).
    #[serde(default)]
    skill_icons: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
enum AtlasTarget {
    Tree {
        category: &'static str,
        export_portraits: bool,
    },
    GemIcons,
    GemBackgrounds,
    MonsterCategories,
}

impl AtlasTarget {
    const fn rel_subdir(self) -> &'static str {
        match self {
            Self::Tree { .. } => "tree",
            Self::GemIcons | Self::GemBackgrounds => "gems",
            Self::MonsterCategories => "ui/monstercategory",
        }
    }
}

struct AtlasSpec<'a> {
    dds_path: PathBuf,
    file_name: &'a str,
    coords: &'a BTreeMap<String, RawDdsCoord>,
    target: AtlasTarget,
}

struct SliceJob {
    atlas_idx: usize,
    slice_idx: usize,
    factor: u32,
}

struct DecodedAtlas {
    orig_dims: (u32, u32),
    factor: u32,
    slices: Vec<RgbaImage>,
}

struct PngWriteJob {
    path: PathBuf,
    image: RgbaImage,
}

struct PackedAtlas {
    png_jobs: Vec<PngWriteJob>,
    sprites: Vec<(String, SpriteRect)>,
    portraits: Vec<(String, String)>,
    ui_icons: Vec<(String, String)>,
}

/// Maps an upstream `PoE 2` tree `.dds.zst` filename to its normalized manifest category.
fn normalize_poe2_tree_category(file_name: &str) -> Result<&'static str, String> {
    if file_name.starts_with("skills-disabled_") {
        Ok("skillsDisabled")
    } else if file_name.starts_with("skills_") {
        Ok("skills")
    } else if file_name.starts_with("group-background_") {
        Ok("groupBackground")
    } else if file_name.starts_with("jewel-sockets_") {
        Ok("jewelSockets")
    } else if file_name.starts_with("ascendancy-background_") {
        Ok("ascendancyBackground")
    } else if file_name.starts_with("mastery-active-effect_") {
        Ok("masteryActiveEffect")
    } else if file_name.starts_with("legion_") {
        Ok("legion")
    } else if file_name.starts_with("oils_") {
        Ok("oils")
    } else {
        Err(format!("unrecognized PoE 2 tree atlas '{file_name}'"))
    }
}

/// Chooses an integer box-filter downscale factor for a `PoE 2` `.dds.zst` atlas.
///
/// Large decorative textures (`ascendancy-background`, `mastery-active-effect`, `gem-backgrounds`)
/// are downscaled cleanly while preserving `orig_w`/`orig_h` in `SpriteRect`.
fn downscale_factor_for(file_name: &str, slice_w: u32, slice_h: u32) -> u32 {
    if file_name.starts_with("ascendancy-background_")
        || file_name.starts_with("gem-backgrounds_")
        || slice_w >= 1500
        || slice_h >= 1500
    {
        4
    } else if file_name.starts_with("mastery-active-effect_")
        || (file_name.starts_with("legion_") && (slice_w >= 1024 || slice_h >= 1024))
    {
        2
    } else {
        1
    }
}

/// Strips `.dds.zst` and trailing format suffix (`_BC1`/`_BC7`/`_RGBA`) for clean `PNG` names.
fn atlas_output_stem(file_name: &str) -> String {
    let base = file_name
        .strip_suffix(".dds.zst")
        .or_else(|| file_name.strip_suffix(".dds"))
        .unwrap_or(file_name);
    for suffix in ["_BC1", "_BC7", "_RGBA", "_BGRA"] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            return stripped.to_owned();
        }
    }
    base.to_owned()
}

fn slugify_name(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
    }
    slug.trim_end_matches('_').to_owned()
}

fn collect_atlas_specs<'a>(
    raw: &'a RawPoe2Assets,
    tree_dir: &Path,
    skills_dir: &Path,
    assets_src: &Path,
) -> Result<Vec<AtlasSpec<'a>>, String> {
    let mut specs = Vec::with_capacity(
        raw.tree_dds_coords.len() + raw.skill_dds_coords.len() + raw.ui_dds_coords.len(),
    );
    for (file_name, coords) in &raw.tree_dds_coords {
        let category = normalize_poe2_tree_category(file_name)?;
        specs.push(AtlasSpec {
            dds_path: tree_dir.join(file_name),
            file_name,
            coords,
            target: AtlasTarget::Tree {
                category,
                export_portraits: file_name.starts_with("ascendancy-background_1500_"),
            },
        });
    }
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
            target,
        });
    }
    for (file_name, coords) in &raw.ui_dds_coords {
        specs.push(AtlasSpec {
            dds_path: assets_src.join(file_name),
            file_name,
            coords,
            target: AtlasTarget::MonsterCategories,
        });
    }
    Ok(specs)
}

fn decode_all_atlases(specs: &[AtlasSpec<'_>]) -> Result<Vec<DecodedAtlas>, String> {
    let raw_arrays = par_try_map(specs, |_, spec| RawDdsArray::from_zst_file(&spec.dds_path))?;

    let mut slice_jobs = Vec::new();
    let mut meta = Vec::with_capacity(specs.len());
    for (atlas_idx, (spec, array)) in specs.iter().zip(&raw_arrays).enumerate() {
        let slice_count = array.slice_count();
        if slice_count == 0 {
            return Err(format!("{} contains zero slices", spec.dds_path.display()));
        }
        let orig_dims = array.orig_dims();
        let factor = match spec.target {
            AtlasTarget::MonsterCategories => 1,
            _ => downscale_factor_for(spec.file_name, orig_dims.0, orig_dims.1),
        };
        meta.push((orig_dims, factor, slice_count));
        for slice_idx in 0..slice_count {
            slice_jobs.push(SliceJob {
                atlas_idx,
                slice_idx,
                factor,
            });
        }
    }

    let decoded_slices = par_try_map(&slice_jobs, |_, job| {
        let slice = raw_arrays[job.atlas_idx]
            .decode_slice(job.slice_idx)
            .map_err(|err| format!("{}: {err}", specs[job.atlas_idx].dds_path.display()))?;
        Ok(if job.factor > 1 {
            downscale_box(&slice, job.factor)
        } else {
            slice
        })
    })?;
    drop(raw_arrays);

    let mut slice_iter = decoded_slices.into_iter();
    let mut atlases = Vec::with_capacity(specs.len());
    for (orig_dims, factor, count) in meta {
        let slices = slice_iter.by_ref().take(count).collect();
        atlases.push(DecodedAtlas {
            orig_dims,
            factor,
            slices,
        });
    }
    Ok(atlases)
}

fn checked_slice_index(file_name: &str, name: &str, slice: u32) -> Result<usize, String> {
    slice
        .checked_sub(1)
        .map(|idx| idx as usize)
        .ok_or_else(|| format!("{file_name}: invalid 0 slice index for '{name}'"))
}

fn pack_grid_atlas(
    spec: &AtlasSpec<'_>,
    decoded: &DecodedAtlas,
    out_dir: &Path,
) -> Result<PackedAtlas, String> {
    let atlas = pack_slices_grid(&decoded.slices, DEFAULT_MAX_SHEET_DIM)
        .map_err(|err| format!("{}: {err}", spec.file_name))?;
    let stem = atlas_output_stem(spec.file_name);
    let rel_subdir = spec.target.rel_subdir();
    let single_page = atlas.sheets.len() == 1;

    let mut sheet_paths = Vec::with_capacity(atlas.sheets.len());
    let mut png_jobs = Vec::with_capacity(atlas.sheets.len());
    for (page_idx, sheet_img) in atlas.sheets.into_iter().enumerate() {
        let png_name = if single_page {
            format!("{stem}.png")
        } else {
            format!("{stem}_{page_idx}.png")
        };
        let rel_path = format!("{rel_subdir}/{png_name}");
        png_jobs.push(PngWriteJob {
            path: out_dir.join(&rel_path),
            image: sheet_img,
        });
        sheet_paths.push(rel_path);
    }

    let mut sprites = Vec::with_capacity(spec.coords.len());
    for (name, coord) in spec.coords {
        let idx = checked_slice_index(spec.file_name, name, coord.slice)?;
        let placement = *atlas.placements.get(idx).ok_or_else(|| {
            format!(
                "{}: slice index {} out of range ({} slices) for '{name}'",
                spec.file_name,
                coord.slice,
                atlas.placements.len()
            )
        })?;
        let sheet_rel = sheet_paths[placement.sheet_index].clone();
        let rect = remap_dds_rect(
            placement,
            decoded.orig_dims,
            coord.rect,
            decoded.factor,
            sheet_rel,
        );
        sprites.push((name.clone(), rect));
    }

    let mut portraits = Vec::new();
    if matches!(
        spec.target,
        AtlasTarget::Tree {
            export_portraits: true,
            ..
        }
    ) {
        collect_poe2_portraits(
            spec.coords,
            &decoded.slices,
            out_dir,
            &mut png_jobs,
            &mut portraits,
        );
    }

    Ok(PackedAtlas {
        png_jobs,
        sprites,
        portraits,
        ui_icons: Vec::new(),
    })
}

fn collect_poe2_portraits(
    coords: &BTreeMap<String, RawDdsCoord>,
    slices: &[RgbaImage],
    out_dir: &Path,
    png_jobs: &mut Vec<PngWriteJob>,
    portraits: &mut Vec<(String, String)>,
) {
    for (name, coord) in coords {
        let Some(class_name) = name.strip_prefix("Classes") else {
            continue;
        };
        let Some(idx) = coord.slice.checked_sub(1).map(|i| i as usize) else {
            continue;
        };
        let Some(slice) = slices.get(idx) else {
            continue;
        };
        let slug = slugify_name(class_name);
        if slug.is_empty() {
            continue;
        }
        // Slices here are already 4x downscaled (375x375); downscale 2x more to 187x187 portraits.
        let portrait = downscale_box(slice, 2);
        let rel_path = format!("ascendants/{slug}.png");
        png_jobs.push(PngWriteJob {
            path: out_dir.join(&rel_path),
            image: portrait,
        });
        portraits.push((slug, rel_path));
    }
}

fn pack_monster_atlas(
    spec: &AtlasSpec<'_>,
    decoded: &DecodedAtlas,
    out_dir: &Path,
) -> Result<PackedAtlas, String> {
    let mut png_jobs = Vec::with_capacity(spec.coords.len());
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
        let rel_path = format!("ui/monstercategory/{slug}.png");
        png_jobs.push(PngWriteJob {
            path: out_dir.join(&rel_path),
            image: cropped,
        });
        ui_icons.push((format!("monstercategory/{slug}"), rel_path));
    }
    Ok(PackedAtlas {
        png_jobs,
        sprites: Vec::new(),
        portraits: Vec::new(),
        ui_icons,
    })
}

fn export_poe2_orbit_connectors(
    tree_assets: &BTreeMap<String, String>,
    tree_dir: &Path,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let dst_orbits = out_dir.join("tree").join("orbits");
    for (key, file_name) in tree_assets {
        let src = tree_dir.join(file_name);
        if !src.is_file() {
            return Err(format!("missing PoE 2 orbit connector {}", src.display()));
        }
        copy_file(&src, &dst_orbits.join(file_name))?;
        ui_icons.insert(key.clone(), format!("tree/orbits/{file_name}"));
    }
    Ok(())
}

fn insert_unique_sprites(
    file_name: &str,
    sprites: Vec<(String, SpriteRect)>,
    target: &mut BTreeMap<String, SpriteRect>,
) -> Result<(), String> {
    for (name, rect) in sprites {
        // Several atlases merge into one category map; a repeated key would silently pick one.
        if let Some(existing) = target.insert(name.clone(), rect) {
            return Err(format!(
                "{file_name}: sprite '{name}' collides with an entry on sheet '{}'",
                existing.sheet
            ));
        }
    }
    Ok(())
}

fn write_png_batch(png_jobs: &[PngWriteJob]) -> Result<(), String> {
    let parents: BTreeSet<&Path> = png_jobs
        .iter()
        .filter_map(|job| job.path.parent())
        .collect();
    for parent in parents {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    par_try_map(png_jobs, |_, job| write_png(&job.path, &job.image))?;
    Ok(())
}

/// Maps each granted effect id to its exact `gem_icons` key. Matches the icon path exactly, then
/// ASCII case-insensitively. Skills whose icon is not in any gem icon atlas are dropped.
fn resolve_skill_icons(
    skill_icons: &BTreeMap<String, String>,
    gem_icons: &BTreeMap<String, SpriteRect>,
) -> BTreeMap<String, String> {
    let by_lowercase: BTreeMap<String, &String> = gem_icons
        .keys()
        .map(|key| (key.to_ascii_lowercase(), key))
        .collect();
    skill_icons
        .iter()
        .filter_map(|(skill_id, icon)| {
            let key = if gem_icons.contains_key(icon) {
                icon
            } else {
                by_lowercase.get(&icon.to_ascii_lowercase()).copied()?
            };
            Some((skill_id.clone(), key.clone()))
        })
        .collect()
}

/// Exports all `PoE 2` visual assets and builds the [`GameAssetManifest`].
pub(crate) fn export_poe2_assets(
    raw_json: &str,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<GameAssetManifest, String> {
    let raw: RawPoe2Assets = serde_json::from_str(raw_json)
        .map_err(|err| format!("failed to parse PoE 2 raw asset metadata: {err}"))?;
    let tree_dir = pob_src.join("TreeData").join(&raw.tree_version);
    let skills_dir = pob_src.join("Data").join("Skills");
    let assets_src = pob_src.join("Assets");

    let specs = collect_atlas_specs(&raw, &tree_dir, &skills_dir, &assets_src)?;
    let decoded_atlases = decode_all_atlases(&specs)?;
    let packed_atlases = par_try_map(&specs, |idx, spec| match spec.target {
        AtlasTarget::MonsterCategories => pack_monster_atlas(spec, &decoded_atlases[idx], out_dir),
        _ => pack_grid_atlas(spec, &decoded_atlases[idx], out_dir),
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
    export_poe2_orbit_connectors(&raw.tree_assets, &tree_dir, out_dir, &mut ui_icons)?;

    let mut png_jobs = Vec::new();
    let mut tree_sprites: BTreeMap<String, BTreeMap<String, SpriteRect>> = BTreeMap::new();
    let mut ascendancy_portraits = BTreeMap::new();
    let mut gem_icons = BTreeMap::new();
    let mut gem_backgrounds = BTreeMap::new();

    for (spec, packed) in specs.iter().zip(packed_atlases) {
        png_jobs.extend(packed.png_jobs);
        ascendancy_portraits.extend(packed.portraits);
        ui_icons.extend(packed.ui_icons);
        match spec.target {
            AtlasTarget::Tree { category, .. } => {
                let target = tree_sprites.entry(category.to_owned()).or_default();
                insert_unique_sprites(spec.file_name, packed.sprites, target)?;
            }
            AtlasTarget::GemIcons => {
                insert_unique_sprites(spec.file_name, packed.sprites, &mut gem_icons)?;
            }
            AtlasTarget::GemBackgrounds => {
                insert_unique_sprites(spec.file_name, packed.sprites, &mut gem_backgrounds)?;
            }
            AtlasTarget::MonsterCategories => {}
        }
    }
    write_png_batch(&png_jobs)?;

    let skill_icons = resolve_skill_icons(&raw.skill_icons, &gem_icons);
    Ok(GameAssetManifest {
        game: Game::Poe2,
        tree_version: raw.tree_version,
        upstream_commit: raw.upstream_commit,
        tree_sprites,
        extra_images: Vec::new(),
        ui_icons,
        ascendancy_portraits,
        gem_icons,
        gem_backgrounds,
        skill_icons,
        export_hash: None,
    })
}
