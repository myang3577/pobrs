//! `PoE 2` passive tree art: copies the `spriteCoords` sheets of upstream `TreeData/<version>/`
//! and writes their rectangles into the manifest categories that the UI reads.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use image_webp::WebPDecoder;
use serde::Deserialize;

use super::dds::{RgbaImage, write_png};
use super::export::copy_file;
use super::manifest::SpriteRect;

/// A rectangle of upstream `spriteCoords`, in sheet pixels.
#[derive(Deserialize)]
pub(crate) struct RawSpriteCoord {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// Upstream `spriteCoords`: sheet file name to sprite name to rectangle.
pub(crate) type RawSpriteCoords = BTreeMap<String, BTreeMap<String, RawSpriteCoord>>;

/// Manifest `tree_sprites`: category to sprite name to rectangle.
pub(crate) type TreeSprites = BTreeMap<String, BTreeMap<String, SpriteRect>>;

/// Upstream draws some art with the color `^x808080` (`PassiveTreeView.lua`), which multiplies
/// each color channel by `0x80 / 0xFF`: the icon of an unallocated node, and the frame of an
/// unallocated ascendancy start or jewel notable.
const HALF_GRAY: u32 = 0x80;

/// The category and the sheet, relative to the asset directory, of the half-gray copy of a
/// category. `None` for a category that upstream never draws half gray.
fn half_gray_copy(category: &str) -> Option<(&'static str, &'static str)> {
    match category {
        "skills" => Some(("skillsDisabled", "tree/skills-disabled.png")),
        "frame" => Some(("frameDisabled", "tree/frame-disabled.png")),
        _ => None,
    }
}

/// Whether `file_name` is the class and ascendancy art sheet of one class, such as
/// `background-witch.webp`.
fn is_class_sheet(file_name: &str) -> bool {
    file_name
        .strip_prefix("background-")
        .and_then(|rest| rest.strip_suffix(".webp"))
        .is_some_and(|class| !class.is_empty())
}

/// The manifest category of an upstream sheet. `None` for a sheet that upstream does not draw.
fn sheet_category(file_name: &str) -> Result<Option<&'static str>, String> {
    let category = match file_name {
        "skills.webp" => "skills",
        "frame.webp" => "frame",
        "group-background.webp" => "groupBackground",
        "mastery-effect-active.webp" => "masteryActiveEffect",
        // Upstream fills the view with a plain color and never draws `Background2`.
        "background.webp" => return Ok(None),
        _ if is_class_sheet(file_name) => "ascendancyBackground",
        _ => return Err(format!("unrecognized PoE 2 tree sheet '{file_name}'")),
    };
    Ok(Some(category))
}

fn open_webp(path: &Path) -> Result<WebPDecoder<BufReader<File>>, String> {
    let file =
        File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
    let decoder = WebPDecoder::new(BufReader::new(file))
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    if decoder.is_animated() {
        return Err(format!("{} is an animated WebP image", path.display()));
    }
    Ok(decoder)
}

fn decode_webp(path: &Path) -> Result<RgbaImage, String> {
    let mut decoder = open_webp(path)?;
    let (width, height) = decoder.dimensions();
    let size = decoder
        .output_buffer_size()
        .ok_or_else(|| format!("{} is too large to decode", path.display()))?;
    let mut buf = vec![0; size];
    decoder
        .read_image(&mut buf)
        .map_err(|err| format!("failed to decode {}: {err}", path.display()))?;
    let pixels = if decoder.has_alpha() {
        buf
    } else {
        buf.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
            .collect()
    };
    Ok(RgbaImage {
        width,
        height,
        pixels,
    })
}

/// Multiplies the color channels by [`HALF_GRAY`] and keeps the alpha channel.
fn half_gray(image: &RgbaImage) -> RgbaImage {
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

/// Adds the rectangles of one sheet to `target`. A rectangle outside the sheet or a name that
/// another sheet of the category has is an error.
fn insert_sheet_rects(
    file_name: &str,
    rel_sheet: &str,
    (sheet_w, sheet_h): (u32, u32),
    coords: &BTreeMap<String, RawSpriteCoord>,
    target: &mut BTreeMap<String, SpriteRect>,
) -> Result<(), String> {
    for (name, c) in coords {
        let fits = c.w > 0
            && c.h > 0
            && c.x.checked_add(c.w).is_some_and(|right| right <= sheet_w)
            && c.y.checked_add(c.h).is_some_and(|bottom| bottom <= sheet_h);
        if !fits {
            return Err(format!(
                "{file_name}: sprite '{name}' ({}x{} at {},{}) is outside the {sheet_w}x{sheet_h} sheet",
                c.w, c.h, c.x, c.y
            ));
        }
        let rect = SpriteRect {
            sheet: rel_sheet.to_owned(),
            x: c.x,
            y: c.y,
            w: c.w,
            h: c.h,
            orig_w: None,
            orig_h: None,
        };
        if let Some(existing) = target.insert(name.clone(), rect) {
            return Err(format!(
                "{file_name}: sprite '{name}' collides with an entry on sheet '{}'",
                existing.sheet
            ));
        }
    }
    Ok(())
}

/// Copies the `spriteCoords` sheets of `tree_dir` into `<out_dir>/tree/` and returns their
/// rectangles by manifest category. The icons and the frames also get a half-gray sheet, in the
/// `skillsDisabled` and `frameDisabled` categories.
pub(crate) fn export_poe2_tree_sprites(
    sprite_coords: &RawSpriteCoords,
    tree_dir: &Path,
    out_dir: &Path,
) -> Result<TreeSprites, String> {
    let mut tree_sprites = TreeSprites::new();
    for (file_name, coords) in sprite_coords {
        let Some(category) = sheet_category(file_name)? else {
            continue;
        };
        let src = tree_dir.join(file_name);
        let dims = open_webp(&src)?.dimensions();
        let rel_sheet = format!("tree/{file_name}");
        copy_file(&src, &out_dir.join(&rel_sheet))?;
        let target = tree_sprites.entry(category.to_owned()).or_default();
        insert_sheet_rects(file_name, &rel_sheet, dims, coords, target)?;
        if let Some((gray_category, gray_sheet)) = half_gray_copy(category) {
            write_png(&out_dir.join(gray_sheet), &half_gray(&decode_webp(&src)?))?;
            let target = tree_sprites.entry(gray_category.to_owned()).or_default();
            insert_sheet_rects(file_name, gray_sheet, dims, coords, target)?;
        }
    }
    Ok(tree_sprites)
}

#[cfg(test)]
mod tests {
    use super::{HALF_GRAY, RgbaImage, half_gray, sheet_category};

    #[test]
    fn sheets_map_to_the_categories_of_the_ui() -> Result<(), String> {
        assert_eq!(sheet_category("skills.webp")?, Some("skills"));
        assert_eq!(sheet_category("frame.webp")?, Some("frame"));
        assert_eq!(
            sheet_category("group-background.webp")?,
            Some("groupBackground")
        );
        assert_eq!(
            sheet_category("mastery-effect-active.webp")?,
            Some("masteryActiveEffect")
        );
        assert_eq!(
            sheet_category("background-witch.webp")?,
            Some("ascendancyBackground")
        );
        assert_eq!(sheet_category("background.webp")?, None);
        let err = sheet_category("legion.webp")
            .err()
            .ok_or("expected an error")?;
        assert!(err.contains("legion.webp"), "{err}");
        Ok(())
    }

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
}
