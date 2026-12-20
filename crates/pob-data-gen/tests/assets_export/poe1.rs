//! `PoE 1` sprite sheet, legion, and UI art export.

use std::fs;

use pob_data_gen::assets::dds::write_png;
use pob_data_gen::assets::{GameAssetManifest, export_assets};

use crate::fixtures::{
    POE1_OTHER_TREE_CATEGORIES, POE1_RING_CONQUERORS, poe1_3_29_skills, poe1_raw_json,
    poe1_ring_img, sample_img_2x2, solid_img, tree_rect, with_raw_json, write_poe1_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

#[test]
fn exports_synthetic_poe1_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe1")?;
    let config = write_poe1_fixture(&root)?;
    let out = &config.out_dir;
    let summary = export_assets(&config)?;
    assert_eq!(summary.tree_versions, ["3_29", "3_30"]);
    assert_eq!(summary.portrait_count, 1);
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    for (version, art) in &manifest.trees {
        // `normalActive`, `jewel`, and `legion`, and the other categories of the tree view.
        assert_eq!(
            art.sprites.len(),
            3 + POE1_OTHER_TREE_CATEGORIES.len(),
            "{version}"
        );
        assert_eq!(art.extra_images.len(), 1, "{version}");
        let legion = tree_rect(&manifest, version, "legion", "AbyssOrbit1")?;
        assert_eq!(legion.sheet, "tree/legion/legion-art.png");
    }
    for key in [
        "GoldenOil",
        "BackgroundStr",
        "icon_helmet",
        "monstercategory/categorybeasts",
    ] {
        assert!(manifest.ui_icons.contains_key(key), "missing {key}");
    }
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn each_tree_version_draws_its_own_sheets() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-versions")?;
    let config = write_poe1_fixture(&root)?;
    let out = &config.out_dir;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    for (version, skills) in [("3_29", poe1_3_29_skills()), ("3_30", sample_img_2x2())] {
        let icon = tree_rect(&manifest, version, "normalActive", "Art/a.png")?;
        assert_eq!(icon.sheet, format!("tree/{version}/skills-3.png"));
        assert_eq!(read_png_rgba(&out.join(&icon.sheet))?, skills, "{version}");
    }
    // `3_30` has no `jewel-3.png` and loads the equal `3_29` sheet, so it shares that file. Newer
    // `3_31` (wrong size) and `3_31_ruthless` (variant tree) sheets are skipped.
    for version in ["3_29", "3_30"] {
        let jewel = tree_rect(&manifest, version, "jewel", "JewelBlue")?;
        assert_eq!(jewel.sheet, "tree/3_29/jewel-3.png", "{version}");
    }
    assert_eq!(
        read_png_rgba(&out.join("tree/3_29/jewel-3.png"))?,
        sample_img_2x2()
    );
    assert!(!out.join("tree/3_30/jewel-3.png").exists());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_sibling_sheet_fallback_requires_exact_dimensions() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-mismatch")?;
    let config = write_poe1_fixture(&root)?;
    export_assets(&config)?;
    // No plain sibling version has a 4x4 `jewel-3.png`, so the fallback fails instead of guessing.
    let mismatched = poe1_raw_json().replace(r#""w": 2, "h": 2,"#, r#""w": 4, "h": 4,"#);
    let mismatched = with_raw_json(&config, "raw_poe1_mismatched.json", &mismatched)?;
    let err = export_assets(&mismatched)
        .err()
        .ok_or("expected a missing sheet error")?;
    assert!(err.contains("jewel-3.png' (4x4)"), "{err}");
    assert!(
        config.out_dir.join("manifest.json").is_file(),
        "failed export keeps the old output"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

/// A tree without frame sheets, as before 3.19, draws its frames with the standalone images of
/// `TreeData/`. Each image is a sprite of its whole size in the category of the later sheets, and
/// the `PassiveSkillScreen` prefix of trees before 3.10 is dropped.
#[test]
fn poe1_tree_without_frame_sheets_takes_its_standalone_images() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-standalone-art")?;
    let config = write_poe1_fixture(&root)?;
    write_png(
        &config.pob_src.join("TreeData/PSSkillFrame.png"),
        &solid_img(3, 2, [1, 2, 3, 255]),
    )?;
    write_png(
        &config
            .pob_src
            .join("TreeData/PassiveSkillScreenAscendancyMiddle.png"),
        &solid_img(2, 2, [4, 5, 6, 255]),
    )?;
    let raw = poe1_raw_json()
        .replacen(r#""frame": {"#, r#""unusedFrame": {"#, 1)
        .replacen(
            r#""assets": []"#,
            r#""assets": ["PSSkillFrame", "PassiveSkillScreenAscendancyMiddle", "NoFile", "AmberOil"]"#,
            1,
        );
    let config = with_raw_json(&config, "raw_poe1_standalone.json", &raw)?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let sprites = &manifest.trees.get("3_29").ok_or("no 3_29")?.sprites;
    let frame = sprites
        .get("frame")
        .and_then(|frames| frames.get("PSSkillFrame"))
        .ok_or("no PSSkillFrame")?;
    assert_eq!(
        (frame.sheet.as_str(), frame.x, frame.y, frame.w, frame.h),
        ("tree/3_29/PSSkillFrame.png", 0, 0, 3, 2)
    );
    assert!(config.out_dir.join(&frame.sheet).is_file());
    let middle = sprites
        .get("ascendancy")
        .and_then(|art| art.get("AscendancyMiddle"))
        .ok_or("no AscendancyMiddle")?;
    assert_eq!(
        middle.sheet,
        "tree/3_29/PassiveSkillScreenAscendancyMiddle.png"
    );
    assert!(
        sprites.values().all(|art| !art.contains_key("AmberOil")),
        "an oil is not tree art"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_export_without_a_tree_view_category_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-missing-category")?;
    let config = write_poe1_fixture(&root)?;
    // Only the first tree version, `3_29`, loses its frames.
    let without_frames = poe1_raw_json().replacen(r#""frame": {"#, r#""unusedFrame": {"#, 1);
    let config = with_raw_json(&config, "raw_poe1_without_frames.json", &without_frames)?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected a missing category error")?;
    assert!(
        err.contains("poe1 tree 3_29") && err.ends_with(": frame"),
        "{err}"
    );
    assert!(!config.out_dir.exists(), "a failed export writes nothing");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn exports_the_conqueror_rings_of_timeless_jewels() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-conqueror-rings")?;
    let config = write_poe1_fixture(&root)?;
    let out = &config.out_dir;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    for (idx, conqueror) in POE1_RING_CONQUERORS.iter().enumerate() {
        for ring in 1..=2 {
            let stem = format!("PassiveSkillScreen{conqueror}JewelCircle{ring}");
            let path = manifest
                .ui_icons
                .get(&stem)
                .ok_or_else(|| format!("missing {stem}"))?;
            assert_eq!(path, &format!("ui/tree/{stem}.png"));
            assert_eq!(read_png_rgba(&out.join(path))?, poe1_ring_img(idx, ring));
        }
    }
    assert!(
        !manifest
            .ui_icons
            .contains_key("PassiveSkillScreenJewelCircle1")
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_export_without_a_conqueror_ring_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-missing-ring")?;
    let config = write_poe1_fixture(&root)?;
    let ring = config
        .pob_src
        .join("TreeData/PassiveSkillScreenVaalJewelCircle2.png");
    fs::remove_file(&ring).map_err(|err| err.to_string())?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected a missing ring error")?;
    assert!(
        err.contains("missing PoE 1 conqueror ring")
            && err.contains("PassiveSkillScreenVaalJewelCircle2.png"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
