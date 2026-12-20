//! The standalone images in `TreeData/` that upstream `PoE` 1 draws the frames, the backgrounds,
//! and the orbits of a tree with (`tree.assets`). Later trees have most of this art in their
//! sprite sheets too. Older trees have only the standalone images, so the export makes each image
//! that the sheets do not have a sprite of the category that the sheets of later trees put it in.

use std::collections::BTreeMap;
use std::path::Path;

use super::image_size::image_size;
use crate::assets::export::copy_file;
use crate::assets::manifest::{SpriteRect, TreeSprites};

/// The prefix that trees before 3.10 have on the names of the ascendancy frames and the jewel
/// radius rings (`PassiveTree.lua` `nodeOverlay`).
const LEGACY_PREFIX: &str = "PassiveSkillScreen";

/// The sprite category of a standalone image, as the sheets of later trees group the same art.
/// `None` for an image that is not tree art, such as an oil or a class illustration.
fn category(name: &str) -> Option<&'static str> {
    const BY_PREFIX: [(&str, &str); 14] = [
        ("Ascendancy", "ascendancy"),
        ("Classes", "ascendancy"),
        ("JewelSocketActive", "jewel"),
        ("JewelSocketAlt", "frame"),
        ("JewelSocketCluster", "frame"),
        ("JewelFrame", "frame"),
        ("KeystoneFrame", "frame"),
        ("NotableFrame", "frame"),
        ("BlightedNotableFrame", "frame"),
        ("PSSkillFrame", "frame"),
        ("GroupBackground", "groupBackground"),
        ("PSGroupBackground", "groupBackground"),
        ("PSStartNodeBackground", "startNode"),
        ("center", "startNode"),
    ];
    const LINES: [&str; 3] = ["Orbit", "LineConnector", "PSLineDeco"];
    if matches!(name, "Background1" | "Background2") {
        return Some("background");
    }
    if name.contains("JewelCircle") {
        return Some("jewelRadius");
    }
    if LINES.iter().any(|prefix| name.starts_with(prefix)) {
        return Some("line");
    }
    BY_PREFIX
        .iter()
        .find(|(prefix, _)| name.starts_with(prefix))
        .map(|&(_, category)| category)
}

/// Adds each standalone image of `names` that `sprites` does not have. Each image is copied to
/// `tree/<version>/` and is a sprite of its whole size. An image without a file is left out, as
/// upstream cannot draw it either.
///
/// # Errors
///
/// Returns an error if an image cannot be read or copied.
pub(super) fn add_standalone_art(
    version: &str,
    names: &[String],
    sprites: &mut TreeSprites,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<(), String> {
    let mut added: TreeSprites = BTreeMap::new();
    for name in names {
        let key = name.strip_prefix(LEGACY_PREFIX).unwrap_or(name);
        let Some(category) = category(key) else {
            continue;
        };
        if sprites
            .get(category)
            .is_some_and(|sheet| sheet.contains_key(key))
        {
            continue;
        }
        let src = pob_src.join("TreeData").join(format!("{name}.png"));
        let Some((w, h)) = image_size(&src) else {
            continue;
        };
        let rel = format!("tree/{version}/{name}.png");
        copy_file(&src, &out_dir.join(&rel))?;
        let rect = SpriteRect {
            sheet: rel,
            x: 0,
            y: 0,
            w,
            h,
            orig_w: None,
            orig_h: None,
        };
        added
            .entry(category.to_owned())
            .or_default()
            .insert(key.to_owned(), rect);
    }
    for (category, rects) in added {
        sprites.entry(category).or_default().extend(rects);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::category;

    #[test]
    fn standalone_images_take_the_category_of_the_sheets() {
        let cases = [
            ("PSSkillFrameActive", Some("frame")),
            ("JewelSocketClusterAltNormal1Small", Some("frame")),
            ("JewelSocketActiveBlue", Some("jewel")),
            ("ClassesJuggernaut", Some("ascendancy")),
            ("AscendancyFrameSmallNormal", Some("ascendancy")),
            ("Background1", Some("background")),
            ("PSGroupBackground3", Some("groupBackground")),
            ("Orbit4Active", Some("line")),
            ("centerwitch", Some("startNode")),
            ("KaruiJewelCircle1", Some("jewelRadius")),
            ("BackgroundStr", None),
            ("AmberOil", None),
        ];
        for (name, expected) in cases {
            assert_eq!(category(name), expected, "{name}");
        }
    }
}
