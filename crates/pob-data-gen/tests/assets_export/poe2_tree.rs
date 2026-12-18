//! `PoE 2` passive tree sheets of 1.0 from upstream `spriteCoords`, and the check that the tree
//! view gets every category it draws with.

use std::fs;

use pob_data_gen::assets::{GameAssetManifest, SpriteRect, export_assets};

use crate::fixtures::{
    POE2_RAW_JSON, gradient_img_4x4, tree_rect, with_raw_json, write_file, write_poe2_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

fn rect<'a>(
    manifest: &'a GameAssetManifest,
    category: &str,
    key: &str,
) -> Result<&'a SpriteRect, String> {
    tree_rect(manifest, "1_0", category, key)
}

fn categories(manifest: &GameAssetManifest, version: &str) -> Vec<String> {
    manifest
        .trees
        .get(version)
        .map_or_default(|art| art.sprites.keys().cloned().collect())
}

#[test]
fn tree_sheets_export_into_the_categories_of_the_tree_view() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-sheets")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    assert_eq!(
        categories(&manifest, "1_0"),
        [
            "ascendancyBackground",
            "frame",
            "frameDisabled",
            "groupBackground",
            "masteryActiveEffect",
            "skills",
            "skillsDisabled",
        ]
    );

    let skill = rect(&manifest, "skills", "Art/b.png")?;
    assert_eq!(
        (skill.sheet.as_str(), skill.x, skill.y, skill.w, skill.h),
        ("tree/1_0/skills.webp", 2, 2, 2, 2)
    );
    assert_eq!((skill.orig_w, skill.orig_h), (None, None));
    let class_art = rect(&manifest, "ascendancyBackground", "classWitch:Class0")?;
    assert_eq!(class_art.sheet, "tree/1_0/background-witch.webp");
    assert_eq!(rect(&manifest, "groupBackground", "BGTree")?.w, 4);
    assert_eq!(rect(&manifest, "frame", "PSSkillFrame")?.w, 2);
    rect(&manifest, "masteryActiveEffect", "Art/effect.png")?;

    // The tree renderer loads the upstream sheets as they are.
    for sheet in ["skills.webp", "background-witch.webp"] {
        let upstream = fs::read(config.pob_src.join("TreeData/1_0").join(sheet));
        let exported = fs::read(out.join("tree/1_0").join(sheet));
        assert_eq!(upstream.ok(), exported.ok(), "{sheet}");
    }
    // Upstream draws no `Background2` tile behind the `PoE 2` tree.
    assert!(!out.join("tree/1_0/background.webp").exists());
    let art = manifest.trees.get("1_0").ok_or("no 1_0 art")?;
    assert_eq!(
        art.connection_art.get("default").map(String::as_str),
        Some("Character")
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

/// Checks that `gray` has the rectangle of `full`, on a half-gray copy of the fixture sheet.
fn assert_half_gray_copy(
    manifest: &GameAssetManifest,
    out_dir: &std::path::Path,
    (full, gray, key): (&str, &str, &str),
    gray_sheet: &str,
) -> Result<(), String> {
    let disabled = rect(manifest, gray, key)?;
    let active = rect(manifest, full, key)?;
    assert_eq!(disabled.sheet, gray_sheet);
    assert_eq!(
        (disabled.x, disabled.y, disabled.w, disabled.h),
        (active.x, active.y, active.w, active.h)
    );
    let sheet = read_png_rgba(&out_dir.join(&disabled.sheet))?;
    let source = gradient_img_4x4();
    assert_eq!((sheet.width, sheet.height), (4, 4));
    for (dim, color) in sheet.pixels.chunks(4).zip(source.pixels.chunks(4)) {
        let expected: Vec<u8> = color[..3]
            .iter()
            .map(|&channel| u8::try_from((u32::from(channel) * 128 + 127) / 255).unwrap_or(0))
            .chain([color[3]])
            .collect();
        assert_eq!(dim, expected.as_slice());
    }
    Ok(())
}

#[test]
fn unallocated_art_uses_half_gray_copies_of_the_skills_and_frame_sheets() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-disabled")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let out = &config.out_dir;
    let icons = ("skills", "skillsDisabled", "Art/b.png");
    assert_half_gray_copy(&manifest, out, icons, "tree/1_0/skills-disabled.png")?;
    let frames = ("frame", "frameDisabled", "PSSkillFrame");
    assert_half_gray_copy(&manifest, out, frames, "tree/1_0/frame-disabled.png")?;
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn tree_without_sprites_fails_and_keeps_the_previous_export() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-empty")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let start = POE2_RAW_JSON
        .find(r#""sprite_coords""#)
        .ok_or("no sprite_coords")?;
    let end = start
        + POE2_RAW_JSON[start..]
            .find(r#""assets""#)
            .ok_or("no 1_0 assets")?;
    let empty = format!(
        r#"{}"sprite_coords": {{}}, {}"#,
        &POE2_RAW_JSON[..start],
        &POE2_RAW_JSON[end..]
    );
    let empty = with_raw_json(&config, "raw_poe2_empty_tree.json", &empty)?;
    let err = export_assets(&empty)
        .err()
        .ok_or("expected a missing category error")?;
    assert!(
        err.contains("poe2 tree 1_0")
            && err.ends_with(
                ": ascendancyBackground, frame, frameDisabled, groupBackground, masteryActiveEffect, \
                 skills, skillsDisabled"
            ),
        "{err}"
    );
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert_eq!(
        categories(&manifest, "1_0").len(),
        7,
        "previous export is intact"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn sprite_outside_its_sheet_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-outside")?;
    let config = write_poe2_fixture(&root)?;
    let outside = POE2_RAW_JSON.replace(
        r#""Art/b.png": { "x": 2, "y": 2, "w": 2, "h": 2 }"#,
        r#""Art/b.png": { "x": 3, "y": 2, "w": 2, "h": 2 }"#,
    );
    let outside = with_raw_json(&config, "raw_poe2_outside.json", &outside)?;
    let err = export_assets(&outside)
        .err()
        .ok_or("expected an outside sheet error")?;
    assert!(
        err.contains("skills.webp: sprite 'Art/b.png'") && err.contains("outside the 4x4 sheet"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn unknown_tree_sheet_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-unknown")?;
    let config = write_poe2_fixture(&root)?;
    write_file(&config.pob_src.join("TreeData/1_0/oils.webp"), b"not read")?;
    let unknown = POE2_RAW_JSON.replace(
        r#""sprite_coords": {"#,
        r#""sprite_coords": {
             "oils.webp": { "Oil": { "x": 0, "y": 0, "w": 1, "h": 1 } },"#,
    );
    let unknown = with_raw_json(&config, "raw_poe2_unknown.json", &unknown)?;
    let err = export_assets(&unknown)
        .err()
        .ok_or("expected an unknown sheet error")?;
    assert!(
        err.contains("unrecognized PoE 2 tree sheet 'oils.webp'"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
