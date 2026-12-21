//! Packs texture arrays from the `PoE 2` game files (passive tree sheets, gem icons, and hover
//! backgrounds) into `PNG` or lossy `WebP` sprite sheets.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use super::atlas::{DEFAULT_MAX_SHEET_DIM, pack_slices_grid, remap_dds_rect};
use super::dds::{RgbaImage, downscale_box, write_png};
use super::manifest::SpriteRect;
use super::parallel::par_try_map;
use super::poe2::naming::{atlas_output_stem, downscale_factor_for};
use super::poe2::tree::write_lossy_webp;

/// The file format of a packed sprite sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SheetFormat {
    /// Lossless `PNG` for icons, frames, and small art.
    Png,
    /// Lossy `WebP` for large painted art (class/ascendancy backgrounds and mastery effects).
    LossyWebp,
}

impl SheetFormat {
    const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::LossyWebp => "webp",
        }
    }
}

/// The position of a sprite in a texture array.
pub(crate) struct RawDdsCoord {
    /// 1-based slice index into the texture array.
    pub(crate) slice: u32,
    /// Optional `[x, y, w, h]` sub-rectangle inside that slice.
    pub(crate) rect: Option<[u32; 4]>,
}

/// One texture array and where its sheets go.
pub(crate) struct AtlasSpec<'a, T> {
    /// The array name, such as `gem-icons_64_64`. Its stem names the sheets
    /// ([`atlas_output_stem`]).
    pub(crate) file_name: &'a str,
    pub(crate) coords: &'a BTreeMap<String, RawDdsCoord>,
    /// Directory of the sheets, relative to the asset directory.
    pub(crate) rel_subdir: String,
    /// Sheet output format (`PNG` or lossy `WebP`).
    pub(crate) format: SheetFormat,
    /// What the caller does with the sprites.
    pub(crate) target: T,
}

/// The decoded slices of one texture array.
pub(crate) struct DecodedAtlas {
    orig_dims: (u32, u32),
    factor: u32,
    pub(crate) slices: Vec<RgbaImage>,
}

impl DecodedAtlas {
    /// The decoded textures of the array `file_name`, which all have one size. Large gem
    /// backgrounds are downscaled ([`downscale_factor_for`]).
    pub(crate) fn from_textures(file_name: &str, textures: Vec<RgbaImage>) -> Result<Self, String> {
        Self::build(file_name, textures, true)
    }

    /// The decoded textures of the array `file_name` at full upstream resolution (for `PoE 2`
    /// passive tree art).
    pub(crate) fn from_textures_unscaled(
        file_name: &str,
        textures: Vec<RgbaImage>,
    ) -> Result<Self, String> {
        Self::build(file_name, textures, false)
    }

    fn build(file_name: &str, textures: Vec<RgbaImage>, downscale: bool) -> Result<Self, String> {
        let first = textures
            .first()
            .ok_or_else(|| format!("{file_name} has no texture"))?;
        let orig_dims = (first.width, first.height);
        if textures
            .iter()
            .any(|texture| (texture.width, texture.height) != orig_dims)
        {
            return Err(format!("the textures of {file_name} differ in size"));
        }
        let factor = if downscale {
            downscale_factor_for(file_name, orig_dims.0, orig_dims.1)
        } else {
            1
        };
        let slices = if factor > 1 {
            par_try_map(&textures, |_, texture| Ok(downscale_box(texture, factor)))?
        } else {
            textures
        };
        Ok(Self {
            orig_dims,
            factor,
            slices,
        })
    }
}

/// A sprite sheet image file to write.
pub(crate) struct SheetWriteJob {
    pub(crate) path: PathBuf,
    pub(crate) image: RgbaImage,
    pub(crate) format: SheetFormat,
}

/// The sheets of a group of texture arrays and the sprites of each array on them.
pub(crate) struct PackedGroup {
    pub(crate) sheet_jobs: Vec<SheetWriteJob>,
    /// The sprites of each array of the group, in group order.
    pub(crate) sprites: Vec<Vec<(String, SpriteRect)>>,
}

/// The 0-based slice index of a 1-based slice number.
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

/// Groups the arrays whose sheets share a directory and a name stem. Returns spec indexes, in
/// spec order.
fn grid_groups<T>(specs: &[AtlasSpec<'_, T>]) -> Vec<Vec<usize>> {
    let mut groups: Vec<((&str, String), Vec<usize>)> = Vec::new();
    for (idx, spec) in specs.iter().enumerate() {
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

/// Packs a group of texture arrays ([`grid_groups`]) into one set of `PNG` or `WebP` grid sheets.
/// A slice that several arrays have with the same pixels is packed once.
fn pack_grid_group<T>(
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
    let mut sheet_jobs = Vec::with_capacity(atlas.sheets.len());
    let ext = first.format.extension();
    for (page_idx, sheet_img) in atlas.sheets.into_iter().enumerate() {
        let file_name = if single_page {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}_{page_idx}.{ext}")
        };
        let rel_path = format!("{}/{file_name}", first.rel_subdir);
        sheet_jobs.push(SheetWriteJob {
            path: out_dir.join(&rel_path),
            image: sheet_img,
            format: first.format,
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
    Ok(PackedGroup {
        sheet_jobs,
        sprites,
    })
}

/// The packed sheets and per-spec sprite rectangles of a batch of texture arrays.
pub(crate) type PackedSpecs = (Vec<SheetWriteJob>, Vec<(usize, Vec<(String, SpriteRect)>)>);

/// Packs every texture array in `specs` by grid group in parallel.
pub(crate) fn pack_atlas_specs<T: Sync>(
    specs: &[AtlasSpec<'_, T>],
    atlases: &[&DecodedAtlas],
    out_dir: &Path,
) -> Result<PackedSpecs, String> {
    let groups = grid_groups(specs);
    let packed_groups = par_try_map(&groups, |_, group| {
        let members: Vec<_> = group.iter().map(|&idx| &specs[idx]).collect();
        let decoded: Vec<_> = group.iter().map(|&idx| atlases[idx]).collect();
        pack_grid_group(&members, &decoded, out_dir)
    })?;
    let mut sheet_jobs = Vec::new();
    let mut packed_sprites = Vec::with_capacity(specs.len());
    for (group, packed) in groups.iter().zip(packed_groups) {
        sheet_jobs.extend(packed.sheet_jobs);
        for (&idx, sprites) in group.iter().zip(packed.sprites) {
            packed_sprites.push((idx, sprites));
        }
    }
    Ok((sheet_jobs, packed_sprites))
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

/// Writes the sheets in parallel. Two jobs with one path are an error.
pub(crate) fn write_sheet_batch(sheet_jobs: &[SheetWriteJob]) -> Result<(), String> {
    let mut seen_paths = BTreeSet::new();
    for job in sheet_jobs {
        // Parallel writes to the same output path would race and depend on thread scheduling.
        if !seen_paths.insert(job.path.as_path()) {
            return Err(format!(
                "duplicate output sheet path '{}'",
                job.path.display()
            ));
        }
    }
    let parents: BTreeSet<&Path> = sheet_jobs
        .iter()
        .filter_map(|job| job.path.parent())
        .collect();
    for parent in parents {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    par_try_map(sheet_jobs, |_, job| match job.format {
        SheetFormat::Png => write_png(&job.path, &job.image),
        SheetFormat::LossyWebp => write_lossy_webp(&job.path, &job.image),
    })?;
    Ok(())
}
