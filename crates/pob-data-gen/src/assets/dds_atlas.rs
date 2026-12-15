//! Decodes upstream `PoE 2` `.dds.zst` texture arrays (`ddsCoords`) and packs their slices into
//! `PNG` sheets. Arrays that hold versions of the same art, such as the icons of several tree
//! versions, share their sheets.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::atlas::{DEFAULT_MAX_SHEET_DIM, pack_slices_grid, remap_dds_rect};
use super::dds::{RawDdsArray, RgbaImage, downscale_box, write_png};
use super::manifest::SpriteRect;
use super::parallel::par_try_map;
use super::poe2_naming::{atlas_output_stem, downscale_factor_for};

/// The position of a sprite in an upstream `ddsCoords` texture array.
#[derive(Deserialize)]
pub(crate) struct RawDdsCoord {
    /// 1-based slice index into the `.dds.zst` texture array.
    pub(crate) slice: u32,
    /// Optional `[x, y, w, h]` sub-rectangle inside that slice.
    #[serde(default)]
    pub(crate) rect: Option<[u32; 4]>,
}

/// Upstream `ddsCoords`: texture array file name to sprite name to position.
pub(crate) type RawDdsCoords = BTreeMap<String, BTreeMap<String, RawDdsCoord>>;

/// One texture array to decode, and where its `PNG` sheets go.
pub(crate) struct AtlasSpec<'a, T> {
    pub(crate) dds_path: PathBuf,
    pub(crate) file_name: &'a str,
    pub(crate) coords: &'a BTreeMap<String, RawDdsCoord>,
    /// Directory of the `PNG` sheets, relative to the asset directory.
    pub(crate) rel_subdir: String,
    /// Whether large slices are downscaled ([`downscale_factor_for`]).
    pub(crate) downscale: bool,
    /// What the caller does with the sprites.
    pub(crate) target: T,
}

struct SliceJob {
    atlas_idx: usize,
    slice_idx: usize,
    factor: u32,
}

/// The decoded slices of one texture array.
pub(crate) struct DecodedAtlas {
    orig_dims: (u32, u32),
    factor: u32,
    pub(crate) slices: Vec<RgbaImage>,
}

/// A `PNG` file to write.
pub(crate) struct PngWriteJob {
    pub(crate) path: PathBuf,
    pub(crate) image: RgbaImage,
}

/// The `PNG` sheets of a group of texture arrays and the sprites of each array on them.
pub(crate) struct PackedGroup {
    pub(crate) png_jobs: Vec<PngWriteJob>,
    /// The sprites of each array of the group, in group order.
    pub(crate) sprites: Vec<Vec<(String, SpriteRect)>>,
}

/// Decodes every slice of every texture array, in parallel.
pub(crate) fn decode_all_atlases<T>(specs: &[AtlasSpec<'_, T>]) -> Result<Vec<DecodedAtlas>, String>
where
    T: Sync,
{
    let raw_arrays = par_try_map(specs, |_, spec| RawDdsArray::from_zst_file(&spec.dds_path))?;

    let mut slice_jobs = Vec::new();
    let mut meta = Vec::with_capacity(specs.len());
    for (atlas_idx, (spec, array)) in specs.iter().zip(&raw_arrays).enumerate() {
        let slice_count = array.slice_count();
        if slice_count == 0 {
            return Err(format!("{} contains zero slices", spec.dds_path.display()));
        }
        let orig_dims = array.orig_dims();
        let factor = if spec.downscale {
            downscale_factor_for(spec.file_name, orig_dims.0, orig_dims.1)
        } else {
            1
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

/// The 0-based slice index of a 1-based upstream slice number.
pub(crate) fn checked_slice_index(
    file_name: &str,
    name: &str,
    slice: u32,
) -> Result<usize, String> {
    slice
        .checked_sub(1)
        .map(|idx| idx as usize)
        .ok_or_else(|| format!("{file_name}: invalid 0 slice index for '{name}'"))
}

/// Groups the arrays whose sheets share a directory and a name stem, such as the
/// `skills_128_128` arrays of several tree versions. Returns spec indexes, in spec order.
pub(crate) fn grid_groups<T>(
    specs: &[AtlasSpec<'_, T>],
    is_grid: impl Fn(&T) -> bool,
) -> Vec<Vec<usize>> {
    let mut groups: Vec<((&str, String), Vec<usize>)> = Vec::new();
    for (idx, spec) in specs.iter().enumerate() {
        if !is_grid(&spec.target) {
            continue;
        }
        let key = (spec.rel_subdir.as_str(), atlas_output_stem(spec.file_name));
        match groups.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, members)) => members.push(idx),
            None => groups.push((key, vec![idx])),
        }
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

/// The unique slices of the arrays, and the index of each slice of each array among them.
fn unique_slices(decoded: &[&DecodedAtlas]) -> (Vec<RgbaImage>, Vec<Vec<usize>>) {
    let mut unique: Vec<RgbaImage> = Vec::new();
    let mut by_hash: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut indexes = Vec::with_capacity(decoded.len());
    for atlas in decoded {
        let mut atlas_indexes = Vec::with_capacity(atlas.slices.len());
        for slice in &atlas.slices {
            let mut hasher = DefaultHasher::new();
            slice.pixels.hash(&mut hasher);
            let candidates = by_hash.entry(hasher.finish()).or_default();
            let idx = if let Some(&idx) = candidates.iter().find(|&&idx| unique[idx] == *slice) {
                idx
            } else {
                unique.push(slice.clone());
                candidates.push(unique.len() - 1);
                unique.len() - 1
            };
            atlas_indexes.push(idx);
        }
        indexes.push(atlas_indexes);
    }
    (unique, indexes)
}

/// Packs a group of texture arrays ([`grid_groups`]) into one set of grid sheets. A slice that
/// several arrays have with the same pixels is packed once.
pub(crate) fn pack_grid_group<T>(
    specs: &[&AtlasSpec<'_, T>],
    decoded: &[&DecodedAtlas],
    out_dir: &Path,
) -> Result<PackedGroup, String> {
    let first = specs.first().ok_or("cannot pack an empty array group")?;
    let first_decoded = decoded.first().ok_or("cannot pack an empty array group")?;
    if decoded.iter().any(|atlas| {
        atlas.orig_dims != first_decoded.orig_dims || atlas.factor != first_decoded.factor
    }) {
        return Err(format!(
            "{}: the arrays of one sheet group differ in size",
            first.file_name
        ));
    }
    let (unique, indexes) = unique_slices(decoded);
    let atlas = pack_slices_grid(&unique, DEFAULT_MAX_SHEET_DIM)
        .map_err(|err| format!("{}: {err}", first.file_name))?;
    let stem = atlas_output_stem(first.file_name);
    let single_page = atlas.sheets.len() == 1;

    let mut sheet_paths = Vec::with_capacity(atlas.sheets.len());
    let mut png_jobs = Vec::with_capacity(atlas.sheets.len());
    for (page_idx, sheet_img) in atlas.sheets.into_iter().enumerate() {
        let png_name = if single_page {
            format!("{stem}.png")
        } else {
            format!("{stem}_{page_idx}.png")
        };
        let rel_path = format!("{}/{png_name}", first.rel_subdir);
        png_jobs.push(PngWriteJob {
            path: out_dir.join(&rel_path),
            image: sheet_img,
        });
        sheet_paths.push(rel_path);
    }

    let mut sprites = Vec::with_capacity(specs.len());
    for (spec, slice_indexes) in specs.iter().zip(&indexes) {
        let mut array_sprites = Vec::with_capacity(spec.coords.len());
        for (name, coord) in spec.coords {
            let idx = checked_slice_index(spec.file_name, name, coord.slice)?;
            let unique_idx = *slice_indexes.get(idx).ok_or_else(|| {
                format!(
                    "{}: slice index {} out of range ({} slices) for '{name}'",
                    spec.file_name,
                    coord.slice,
                    slice_indexes.len()
                )
            })?;
            let placement = atlas.placements[unique_idx];
            let rect = remap_dds_rect(
                placement,
                first_decoded.orig_dims,
                coord.rect,
                first_decoded.factor,
                sheet_paths[placement.sheet_index].clone(),
            );
            array_sprites.push((name.clone(), rect));
        }
        sprites.push(array_sprites);
    }
    Ok(PackedGroup { png_jobs, sprites })
}

/// Adds `sprites` to `target`. A name that `target` already has is an error.
pub(crate) fn insert_unique_sprites(
    file_name: &str,
    sprites: impl IntoIterator<Item = (String, SpriteRect)>,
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

/// Writes the `PNG` files in parallel. Two jobs with one path are an error.
pub(crate) fn write_png_batch(png_jobs: &[PngWriteJob]) -> Result<(), String> {
    let mut seen_paths = BTreeSet::new();
    for job in png_jobs {
        // Parallel writes to the same output path would race and depend on thread scheduling.
        if !seen_paths.insert(job.path.as_path()) {
            return Err(format!(
                "duplicate output PNG path '{}'",
                job.path.display()
            ));
        }
    }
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
