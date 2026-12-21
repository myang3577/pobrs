//! Half-gray copies of tree sheets. Upstream draws some art with the color `^x808080`
//! (`PassiveTreeView.lua`): the icon of an unallocated node, and the frame of an unallocated
//! ascendancy start or jewel notable. The canvas of the UI cannot tint art cheaply, so the export
//! writes the tinted sheets.

use std::collections::BTreeMap;
use std::path::Path;

use super::sheet_files::decode_sheet;
use crate::assets::dds::{RgbaImage, write_png};
use crate::assets::manifest::TreeSprites;

/// `^x808080` multiplies each color channel by `0x80 / 0xFF`.
const HALF_GRAY: u32 = 0x80;

/// Multiplies the color channels by [`HALF_GRAY`] and keeps the alpha channel.
pub(crate) fn half_gray(image: &RgbaImage) -> RgbaImage {
    let max = u32::from(u8::MAX);
    let pixels = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let dim = |channel: u8| {
                let scaled = (u32::from(channel) * HALF_GRAY + max / 2) / max;
                u8::try_from(scaled).unwrap_or(u8::MAX)
            };
            [dim(r), dim(g), dim(b), a]
        })
        .collect();
    RgbaImage {
        width: image.width,
        height: image.height,
        pixels,
    }
}

/// The path of the half-gray copy of `sheet`: `tree/0_5/skills_64_64.png` becomes
/// `tree/0_5/skills_64_64-disabled.png`.
fn gray_sheet_path(sheet: &str) -> String {
    let stem = sheet.rsplit_once('.').map_or(sheet, |(stem, _)| stem);
    format!("{stem}-disabled.png")
}

/// Writes a half-gray copy of each sheet of the `category` sprites and adds the same sprites on
/// the copies as `gray_category`.
pub(super) fn add_half_gray_copy(
    sprites: &mut TreeSprites,
    category: &str,
    gray_category: &str,
    out_dir: &Path,
) -> Result<(), String> {
    let Some(source) = sprites.get(category) else {
        return Ok(());
    };
    let mut gray_sheets: BTreeMap<&str, String> = BTreeMap::new();
    for rect in source.values() {
        if !gray_sheets.contains_key(rect.sheet.as_str()) {
            let gray = gray_sheet_path(&rect.sheet);
            let gray_path = out_dir.join(&gray);
            // Tree versions share the sheets of their texture arrays, so another version may
            // have written the copy already.
            if !gray_path.is_file() {
                let image = decode_sheet(&out_dir.join(&rect.sheet))?;
                write_png(&gray_path, &half_gray(&image))?;
            }
            gray_sheets.insert(&rect.sheet, gray);
        }
    }
    let gray_sprites = source
        .iter()
        .map(|(name, rect)| {
            let mut gray = rect.clone();
            gray.sheet.clone_from(&gray_sheets[rect.sheet.as_str()]);
            (name.clone(), gray)
        })
        .collect();
    sprites.insert(gray_category.to_owned(), gray_sprites);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{HALF_GRAY, RgbaImage, gray_sheet_path, half_gray};

    #[test]
    fn half_gray_halves_color_and_keeps_alpha() {
        let image = RgbaImage {
            width: 2,
            height: 1,
            pixels: vec![255, 128, 0, 200, 1, 2, 3, 0],
        };
        let full = u8::try_from(HALF_GRAY).unwrap_or_default();
        assert_eq!(half_gray(&image).pixels, vec![full, 64, 0, 200, 1, 1, 2, 0]);
    }

    #[test]
    fn gray_copies_sit_next_to_their_sheet() {
        assert_eq!(
            gray_sheet_path("tree/1_0/skills.webp"),
            "tree/1_0/skills-disabled.png"
        );
        assert_eq!(
            gray_sheet_path("tree/0_5/skills_64_64.png"),
            "tree/0_5/skills_64_64-disabled.png"
        );
    }
}
