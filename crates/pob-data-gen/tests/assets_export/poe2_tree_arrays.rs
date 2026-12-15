//! `PoE 2` passive tree art before 1.0 from the upstream `ddsCoords` texture arrays.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use image_webp::WebPDecoder;
use pob_data_gen::assets::dds::RgbaImage;
use pob_data_gen::assets::{GameAssetManifest, SpriteRect, export_assets};

use crate::fixtures::{
    POE2_ARRAY_COLORS, POE2_RAW_JSON, POE2_TREE_ARRAYS, multi_slice_rgba_zst, tree_rect,
    with_raw_json, write_file, write_poe2_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

/// The color of the top left pixel of `rect`.
fn pixel(out: &Path, rect: &SpriteRect) -> Result<[u8; 4], String> {
    let sheet: RgbaImage = read_png_rgba(&out.join(&rect.sheet))?;
    let off = ((rect.y * sheet.width + rect.x) as usize) * 4;
    sheet
        .pixels
        .get(off..off + 4)
        .and_then(|px| <[u8; 4]>::try_from(px).ok())
        .ok_or_else(|| format!("{} is outside {}", rect.x, rect.sheet))
}

/// The color of the top left pixel of `rect` on a lossy `WebP` sheet.
fn webp_pixel(out: &Path, rect: &SpriteRect) -> Result<[u8; 4], String> {
    let file = File::open(out.join(&rect.sheet)).map_err(|err| err.to_string())?;
    let mut decoder = WebPDecoder::new(BufReader::new(file)).map_err(|err| err.to_string())?;
    let (width, _) = decoder.dimensions();
    let size = decoder.output_buffer_size().ok_or("sheet is too large")?;
    let mut buf = vec![0; size];
    decoder
        .read_image(&mut buf)
        .map_err(|err| err.to_string())?;
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    let off = ((rect.y * width + rect.x) as usize) * channels;
    let px = buf
        .get(off..off + channels)
        .ok_or("pixel is outside the sheet")?;
    Ok([px[0], px[1], px[2], px.get(3).copied().unwrap_or(u8::MAX)])
}

/// Whether two colors differ by at most the error of the lossy encoding.
fn close(actual: [u8; 4], expected: [u8; 4]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(&got, want)| got.abs_diff(want) <= 4)
}

/// [`POE2_RAW_JSON`] with a `0_4` tree that has the arrays of `0_5`.
fn raw_json_with_0_4() -> Result<String, String> {
    let start = POE2_RAW_JSON.find(r#""0_5": {"#).ok_or("no 0_5 tree")?;
    let end = POE2_RAW_JSON.find(r#""1_0": {"#).ok_or("no 1_0 tree")?;
    let tree_0_5 = &POE2_RAW_JSON[start..end];
    let tree_0_4 = tree_0_5.replacen(r#""0_5""#, r#""0_4""#, 1);
    Ok(format!(
        "{}{tree_0_4}{}",
        &POE2_RAW_JSON[..start],
        &POE2_RAW_JSON[start..]
    ))
}

#[test]
fn tree_arrays_export_into_the_categories_of_the_sheets() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-arrays")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    // The fixture has no `skills-disabled` array: the export does not read it.
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    let art = manifest.trees.get("0_5").ok_or("no 0_5 art")?;
    let categories: Vec<&str> = art.sprites.keys().map(String::as_str).collect();
    assert_eq!(
        categories,
        [
            "ascendancyBackground",
            "frame",
            "frameDisabled",
            "groupBackground",
            "jewelSockets",
            "legion",
            "masteryActiveEffect",
            "oils",
            "skills",
            "skillsDisabled",
        ]
    );
    // The frames and the group backgrounds share upstream arrays, as do the class art and the
    // tree wheel. They take the categories of the 1.0 sheets.
    tree_rect(&manifest, "0_5", "frame", "PSSkillFrame")?;
    tree_rect(&manifest, "0_5", "groupBackground", "PSGroupBackground1")?;
    tree_rect(&manifest, "0_5", "groupBackground", "BGTree")?;
    tree_rect(&manifest, "0_5", "jewelSockets", "Ruby")?;

    let icon = tree_rect(&manifest, "0_5", "skills", "Art/b.dds")?;
    assert_eq!(icon.sheet, "tree/arrays/skills_4_4.png");
    assert_eq!((icon.w, icon.h, icon.orig_w), (4, 4, None));
    assert_eq!(pixel(out, icon)?, POE2_ARRAY_COLORS[1]);
    let oil = tree_rect(&manifest, "0_5", "oils", "Fear")?;
    assert_eq!(pixel(out, oil)?, POE2_ARRAY_COLORS[1]);

    // The painted art keeps the upstream resolution, on lossy `WebP` sheets.
    let class_art = tree_rect(&manifest, "0_5", "ascendancyBackground", "ClassesDeadeye")?;
    assert_eq!(
        class_art.sheet,
        "tree/arrays/ascendancy-background_4_4.webp"
    );
    assert_eq!((class_art.w, class_art.orig_w), (4, None));
    let class_color = webp_pixel(out, class_art)?;
    assert!(close(class_color, POE2_ARRAY_COLORS[0]), "{class_color:?}");
    let wheel = tree_rect(&manifest, "0_5", "groupBackground", "BGTree")?;
    assert_eq!(
        (wheel.sheet.as_str(), wheel.w),
        (class_art.sheet.as_str(), 4)
    );
    let effect = tree_rect(&manifest, "0_5", "masteryActiveEffect", "Art/effect")?;
    assert_eq!(effect.sheet, "tree/arrays/mastery-active-effect_4_4.webp");
    assert_eq!((effect.w, effect.orig_w), (4, None));
    // The ring art of the timeless jewels stays lossless.
    let ring = tree_rect(
        &manifest,
        "0_5",
        "legion",
        "art/textures/interface/2d/2dart/uiimages/ingame/abyss/abysspassiveskillscreenjewelcircle1.dds",
    )?;
    assert_eq!(ring.sheet, "tree/arrays/legion_4_4.png");
    assert_eq!((ring.w, ring.h, ring.orig_w), (3, 3, None));
    assert_eq!(pixel(out, ring)?, POE2_ARRAY_COLORS[1]);

    let gray = tree_rect(&manifest, "0_5", "skillsDisabled", "Art/b.dds")?;
    assert_eq!(gray.sheet, "tree/arrays/skills_4_4-disabled.png");
    assert_eq!((gray.x, gray.y), (icon.x, icon.y));
    let [r, g, b, a] = POE2_ARRAY_COLORS[1];
    let half = |channel: u8| u8::try_from((u32::from(channel) * 128 + 127) / 255).unwrap_or(0);
    assert_eq!(pixel(out, gray)?, [half(r), half(g), half(b), a]);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn tree_versions_share_identical_slices() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-shared-slices")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    let tree_0_4 = config.pob_src.join("TreeData/0_4");
    for file in POE2_TREE_ARRAYS
        .iter()
        .chain(&["Character_orbit_normal0.png"])
    {
        let bytes = fs::read(config.pob_src.join("TreeData/0_5").join(file));
        write_file(&tree_0_4.join(file), &bytes.map_err(|e| e.to_string())?)?;
    }
    // `0_4` has the first icon of `0_5` and another second icon.
    let other = [90, 0, 90, 255];
    write_file(
        &tree_0_4.join("skills_4_4_RGBA.dds.zst"),
        &multi_slice_rgba_zst(4, 4, &[POE2_ARRAY_COLORS[0], other]),
    )?;
    let config = with_raw_json(&config, "raw_poe2_0_4.json", &raw_json_with_0_4()?)?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;

    let same_0_4 = tree_rect(&manifest, "0_4", "skills", "Art/a.dds")?;
    let same_0_5 = tree_rect(&manifest, "0_5", "skills", "Art/a.dds")?;
    assert_eq!(same_0_4, same_0_5);
    let changed_0_4 = tree_rect(&manifest, "0_4", "skills", "Art/b.dds")?;
    let changed_0_5 = tree_rect(&manifest, "0_5", "skills", "Art/b.dds")?;
    assert_eq!(changed_0_4.sheet, changed_0_5.sheet);
    assert_ne!(
        (changed_0_4.x, changed_0_4.y),
        (changed_0_5.x, changed_0_5.y)
    );
    assert_eq!(pixel(out, changed_0_4)?, other);
    assert_eq!(pixel(out, changed_0_5)?, POE2_ARRAY_COLORS[1]);
    // Three different icons of `4x4` pixels.
    let sheet = read_png_rgba(&out.join(&same_0_4.sheet))?;
    assert_eq!(sheet.width * sheet.height, 3 * 16);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn tree_arrays_without_jewel_art_fail() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-arrays-no-jewels")?;
    let config = write_poe2_fixture(&root)?;
    let without_jewels = POE2_RAW_JSON.replace(
        r#""jewel-sockets_4_4_RGBA.dds.zst": { "Ruby": { "slice": 1 } },"#,
        "",
    );
    let config = with_raw_json(&config, "raw_poe2_no_jewels.json", &without_jewels)?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected a missing category error")?;
    assert!(
        err.contains("poe2 tree 0_5") && err.ends_with(": jewelSockets"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn unknown_tree_array_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-arrays-unknown")?;
    let config = write_poe2_fixture(&root)?;
    let unknown = POE2_RAW_JSON.replace(
        r#""dds_coords": {"#,
        r#""dds_coords": { "portraits_4_4_RGBA.dds.zst": { "Witch": { "slice": 1 } },"#,
    );
    let config = with_raw_json(&config, "raw_poe2_unknown_array.json", &unknown)?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected an unknown array error")?;
    assert!(
        err.contains("unrecognized PoE 2 tree texture array 'portraits_4_4_RGBA.dds.zst'"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
