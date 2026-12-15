//! The art of `PoE 2` trees from 1.0: copies the `spriteCoords` sheets of upstream
//! `TreeData/<version>/` and writes their rectangles into the manifest categories that the UI
//! reads.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::sheet_files::open_webp;
use crate::assets::export::copy_file;
use crate::assets::manifest::{SpriteRect, TreeSprites};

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

/// Copies the `spriteCoords` sheets of `tree_dir` into `<out_dir>/tree/<version>/` and returns
/// their rectangles by manifest category.
pub(super) fn export_tree_sheets(
    version: &str,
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
        let rel_sheet = format!("tree/{version}/{file_name}");
        copy_file(&src, &out_dir.join(&rel_sheet))?;
        let target = tree_sprites.entry(category.to_owned()).or_default();
        insert_sheet_rects(file_name, &rel_sheet, dims, coords, target)?;
    }
    Ok(tree_sprites)
}

#[cfg(test)]
mod tests {
    use super::sheet_category;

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
}
