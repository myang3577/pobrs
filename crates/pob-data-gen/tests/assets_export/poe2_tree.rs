//! `PoE 2` passive tree sheets of 1.0 from GGG's `poe2-skilltree-export`, and the check that the
//! tree view gets every category it draws with.

use std::fs;
use std::path::PathBuf;

use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, SpriteRect, export_assets};

use crate::fixtures::{
    POE2_TREE_SHEETS, gradient_img_4x4, poe2_sheet_json, tree_rect, write_file, write_poe2_fixture,
    write_poe2_tree_art,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

/// The `assets/` folder of the `1_0` GGG export.
fn export_assets_dir(config: &ExportAssetsConfig) -> Result<PathBuf, String> {
    let dir = config.tree_art.get("1_0").ok_or("no 1_0 tree art")?;
    Ok(dir.join("assets"))
}

/// Replaces the frames of the sheet `JSON` file `json` of the `1_0` GGG export.
fn write_sheet_frames(config: &ExportAssetsConfig, json: &str, frames: &str) -> Result<(), String> {
    let (_, image, _) = POE2_TREE_SHEETS
        .iter()
        .find(|(name, _, _)| *name == json)
        .ok_or_else(|| format!("no sheet {json}"))?;
    let text = poe2_sheet_json(image, frames);
    write_file(&export_assets_dir(config)?.join(json), text.as_bytes())
}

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

    // The tree renderer loads the GGG sheets as they are.
    for sheet in ["skills.webp", "background-witch.webp"] {
        let ggg = fs::read(export_assets_dir(&config)?.join(sheet));
        let exported = fs::read(out.join("tree/1_0").join(sheet));
        assert_eq!(ggg.ok(), exported.ok(), "{sheet}");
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
    for (json, _, _) in POE2_TREE_SHEETS {
        write_sheet_frames(&config, json, "")?;
    }
    let err = export_assets(&config)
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
    write_sheet_frames(
        &config,
        "skills.json",
        r#""skills:Art/b.png": { "frame": { "x": 3, "y": 2, "w": 2, "h": 2 } }"#,
    )?;
    let err = export_assets(&config)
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
    let frame_json = poe2_sheet_json("oils.webp", "");
    write_file(
        &export_assets_dir(&config)?.join("frame.json"),
        frame_json.as_bytes(),
    )?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected an unknown sheet error")?;
    assert!(
        err.contains("unrecognized PoE 2 tree sheet 'oils.webp'"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn classes_without_ascendancies_have_no_class_sheet() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-classes")?;
    let config = write_poe2_fixture(&root)?;
    // The fixture has no `background-marauder.json`; the export does not read it.
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let art = manifest.trees.get("1_0").ok_or("no 1_0 art")?;
    let classes = art
        .sprites
        .get("ascendancyBackground")
        .ok_or("no class art")?;
    assert_eq!(classes.keys().collect::<Vec<_>>(), ["classWitch:Class0"]);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn new_poe2_tree_version_exports_without_frozen_manifest_entry() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-new-version")?;
    let mut config = write_poe2_fixture(&root)?;
    let tree_1_1_dir = root.join("poe2_tree_art/1_1");
    write_poe2_tree_art(&tree_1_1_dir)?;
    config.tree_versions.push("1_1".to_owned());
    config.tree_art.insert("1_1".to_owned(), tree_1_1_dir);

    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let art = manifest.trees.get("1_1").ok_or("missing exported 1_1")?;
    assert_eq!(
        art.connection_art.get("default").map(String::as_str),
        Some("Character")
    );
    assert_eq!(
        art.connection_art.get("ascendancy").map(String::as_str),
        Some("CharacterAscendancy")
    );
    assert_eq!(
        art.images.get("CharacterOrbit0Normal").map(String::as_str),
        Some("tree/0_5/orbits/Character_orbit_normal0.png")
    );

    fs::remove_file(
        config
            .data_src
            .join("poe2/tree/orbits/Character_orbit_normal0.png"),
    )
    .map_err(|e| e.to_string())?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected missing orbit image error")?;
    assert!(
        err.contains("missing PoE 2 orbit image") && err.contains("Character_orbit_normal0.png"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
