//! Decodes the Atlas art from the client and packs each category into lossy `WebP` sheets, one
//! set of sheets for each sprite size.

use std::collections::BTreeMap;
use std::path::Path;

use super::sources::Source;
use crate::assets::atlas::{DEFAULT_MAX_SHEET_DIM, pack_slices_grid};
use crate::assets::dds::RgbaImage;
use crate::assets::game_files::{OpenInstall, UiImages, read_texture};
use crate::assets::manifest::SpriteRect;
use crate::assets::parallel::par_try_map;
use crate::assets::poe2::tree::{half_gray, write_lossy_webp};

/// Decodes the image of `source`. A texture that UI images crop is cropped the same way.
pub(super) fn decode(
    install: &OpenInstall,
    ui: &UiImages,
    source: &Source,
) -> Result<RgbaImage, String> {
    match source {
        Source::UiImage(name) => ui.read_image(&install.files, name),
        Source::Texture(path) => {
            let texture = read_texture(&install.files, path)?.require(path)?;
            match ui.texture_rect(path) {
                Some(rect) => rect.crop(&texture),
                None => Ok(texture),
            }
        }
    }
}

/// The sprite names and images of one size.
type SizeGroup<'a> = (Vec<&'a String>, Vec<RgbaImage>);

/// The sprites of one category and the sheets that hold them.
pub(super) struct PackedCategory {
    pub(super) sprites: BTreeMap<String, SpriteRect>,
    /// The sheets by path relative to the asset directory.
    pub(super) sheets: Vec<(String, RgbaImage)>,
}

impl PackedCategory {
    /// A copy with each sheet multiplied by half gray, as the tree view draws the icon of an
    /// unallocated node. The copies are `<sheet>-disabled.webp`.
    pub(super) fn half_gray(&self) -> Self {
        let gray_path = |sheet: &str| {
            let stem = sheet.strip_suffix(".webp").unwrap_or(sheet);
            format!("{stem}-disabled.webp")
        };
        let sprites = self
            .sprites
            .iter()
            .map(|(name, rect)| {
                let mut rect = rect.clone();
                rect.sheet = gray_path(&rect.sheet);
                (name.clone(), rect)
            })
            .collect();
        let sheets = self
            .sheets
            .iter()
            .map(|(path, image)| (gray_path(path), half_gray(image)))
            .collect();
        Self { sprites, sheets }
    }
}

/// Decodes the sprites of one category and packs them into `<rel_dir>/<category>_<w>_<h>.webp`
/// sheets (with a page suffix when one size needs several sheets).
pub(super) fn pack_category(
    install: &OpenInstall,
    ui: &UiImages,
    rel_dir: &str,
    category: &str,
    sources: &BTreeMap<String, Source>,
) -> Result<PackedCategory, String> {
    let entries: Vec<(&String, &Source)> = sources.iter().collect();
    let images = par_try_map(&entries, |_, (name, source)| {
        decode(install, ui, source).map_err(|err| format!("atlas {category} '{name}': {err}"))
    })?;
    let mut by_size: BTreeMap<(u32, u32), SizeGroup<'_>> = BTreeMap::new();
    for ((name, _), image) in entries.into_iter().zip(images) {
        let (names, slices) = by_size.entry((image.width, image.height)).or_default();
        names.push(name);
        slices.push(image);
    }
    let mut sprites = BTreeMap::new();
    let mut sheets = Vec::new();
    for ((width, height), (names, slices)) in by_size {
        let packed = pack_slices_grid(&slices, DEFAULT_MAX_SHEET_DIM)
            .map_err(|err| format!("atlas {category}: {err}"))?;
        let single = packed.sheets.len() == 1;
        let paths: Vec<String> = (0..packed.sheets.len())
            .map(|page| {
                let page = if single {
                    String::new()
                } else {
                    format!("_{page}")
                };
                format!("{rel_dir}/{category}_{width}_{height}{page}.webp")
            })
            .collect();
        for (name, placement) in names.into_iter().zip(&packed.placements) {
            let sheet = paths
                .get(placement.sheet_index)
                .cloned()
                .ok_or_else(|| format!("atlas {category}: '{name}' is on no sheet"))?;
            let rect = SpriteRect {
                sheet,
                x: placement.x,
                y: placement.y,
                w: placement.w,
                h: placement.h,
                orig_w: None,
                orig_h: None,
            };
            sprites.insert(name.clone(), rect);
        }
        sheets.extend(paths.into_iter().zip(packed.sheets));
    }
    Ok(PackedCategory { sprites, sheets })
}

/// Writes images to their paths relative to `out_dir`, in parallel.
pub(super) fn write_webp_files(
    files: &[(String, RgbaImage)],
    out_dir: &Path,
) -> Result<(), String> {
    par_try_map(files, |_, (rel_path, image)| {
        write_lossy_webp(&out_dir.join(rel_path), image)
    })?;
    Ok(())
}
