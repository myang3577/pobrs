//! `PoE 2` visual asset exporter (transcodes `.dds.zst` atlases to `PNG`, copies UI/orbit art).

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use super::atlas::{DEFAULT_MAX_SHEET_DIM, pack_slices_grid, remap_dds_rect};
use super::dds::{RgbaImage, crop_rgba, decode_dds_zst_file, downscale_box, write_png};
use super::export::{copy_dir_images, copy_file};
use super::manifest::{GameAssetManifest, SpriteRect};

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

/// Decodes one `.dds.zst` array, optionally downscales, packs into `PNG` sheet(s), and maps coords.
fn transcode_dds_atlas(
    dds_path: &Path,
    file_name: &str,
    coords: &BTreeMap<String, RawDdsCoord>,
    out_dir: &Path,
    rel_subdir: &str,
    target: &mut BTreeMap<String, SpriteRect>,
) -> Result<Vec<RgbaImage>, String> {
    let raw_slices = decode_dds_zst_file(dds_path)?;
    let first = raw_slices
        .first()
        .ok_or_else(|| format!("{} contains zero slices", dds_path.display()))?;
    let orig_dims = (first.width, first.height);
    let factor = downscale_factor_for(file_name, orig_dims.0, orig_dims.1);
    let processed: Vec<RgbaImage> = if factor > 1 {
        raw_slices
            .iter()
            .map(|slice| downscale_box(slice, factor))
            .collect()
    } else {
        raw_slices
    };

    let atlas = pack_slices_grid(&processed, DEFAULT_MAX_SHEET_DIM)
        .map_err(|err| format!("{file_name}: {err}"))?;
    let stem = atlas_output_stem(file_name);
    let single_page = atlas.sheets.len() == 1;
    let mut sheet_paths = Vec::with_capacity(atlas.sheets.len());

    for (page_idx, sheet_img) in atlas.sheets.iter().enumerate() {
        let png_name = if single_page {
            format!("{stem}.png")
        } else {
            format!("{stem}_{page_idx}.png")
        };
        let rel_path = format!("{rel_subdir}/{png_name}");
        write_png(&out_dir.join(&rel_path), sheet_img)?;
        sheet_paths.push(rel_path);
    }

    for (name, coord) in coords {
        let idx = coord
            .slice
            .checked_sub(1)
            .ok_or_else(|| format!("{file_name}: invalid 0 slice index for '{name}'"))?
            as usize;
        let placement = *atlas.placements.get(idx).ok_or_else(|| {
            format!(
                "{file_name}: slice index {} out of range ({} slices) for '{name}'",
                coord.slice,
                atlas.placements.len()
            )
        })?;
        let sheet_rel = sheet_paths[placement.sheet_index].clone();
        let rect = remap_dds_rect(placement, orig_dims, coord.rect, factor, sheet_rel);
        // Several atlases merge into one category map; a repeated key would silently pick one.
        if let Some(existing) = target.insert(name.clone(), rect) {
            return Err(format!(
                "{file_name}: sprite '{name}' collides with an entry on sheet '{}'",
                existing.sheet
            ));
        }
    }
    Ok(processed)
}

fn export_poe2_portraits(
    coords: &BTreeMap<String, RawDdsCoord>,
    slices: &[RgbaImage],
    out_dir: &Path,
    portraits: &mut BTreeMap<String, String>,
) -> Result<(), String> {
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
        write_png(&out_dir.join(&rel_path), &portrait)?;
        portraits.insert(slug, rel_path);
    }
    Ok(())
}

fn export_poe2_monster_categories(
    ui_dds_coords: &BTreeMap<String, BTreeMap<String, RawDdsCoord>>,
    pob_src: &Path,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let assets_src = pob_src.join("Assets");
    for (file_name, entries) in ui_dds_coords {
        let dds_path = assets_src.join(file_name);
        let slices = decode_dds_zst_file(&dds_path)?;
        for (name, coord) in entries {
            let idx = coord
                .slice
                .checked_sub(1)
                .ok_or_else(|| format!("{file_name}: invalid 0 slice index for '{name}'"))?
                as usize;
            let slice = slices
                .get(idx)
                .ok_or_else(|| format!("{file_name}: slice {} out of range", coord.slice))?;
            let cropped = match coord.rect {
                Some([x, y, w, h]) => crop_rgba(slice, x, y, w, h)?,
                None => slice.clone(),
            };
            let slug = slugify_name(name);
            let rel_path = format!("ui/monstercategory/{slug}.png");
            write_png(&out_dir.join(&rel_path), &cropped)?;
            ui_icons.insert(format!("monstercategory/{slug}"), rel_path);
        }
    }
    Ok(())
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

    let mut tree_sprites: BTreeMap<String, BTreeMap<String, SpriteRect>> = BTreeMap::new();
    let mut ascendancy_portraits = BTreeMap::new();

    for (file_name, coords) in &raw.tree_dds_coords {
        let category = normalize_poe2_tree_category(file_name)?;
        let cat_map = tree_sprites.entry(category.to_owned()).or_default();
        let dds_path = tree_dir.join(file_name);
        let slices = transcode_dds_atlas(&dds_path, file_name, coords, out_dir, "tree", cat_map)?;
        if file_name.starts_with("ascendancy-background_1500_") {
            export_poe2_portraits(coords, &slices, out_dir, &mut ascendancy_portraits)?;
        }
    }

    let mut ui_icons = BTreeMap::new();
    copy_dir_images(
        &pob_src.join("Assets"),
        &out_dir.join("ui"),
        "ui",
        None,
        false,
        &mut ui_icons,
    )?;
    export_poe2_orbit_connectors(&raw.tree_assets, &tree_dir, out_dir, &mut ui_icons)?;
    export_poe2_monster_categories(&raw.ui_dds_coords, pob_src, out_dir, &mut ui_icons)?;

    let mut gem_icons = BTreeMap::new();
    let mut gem_backgrounds = BTreeMap::new();
    for (file_name, coords) in &raw.skill_dds_coords {
        let dds_path = skills_dir.join(file_name);
        let target = if file_name.starts_with("gem-backgrounds_") {
            &mut gem_backgrounds
        } else {
            &mut gem_icons
        };
        transcode_dds_atlas(&dds_path, file_name, coords, out_dir, "gems", target)?;
    }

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
