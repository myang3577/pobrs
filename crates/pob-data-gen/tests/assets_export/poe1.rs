//! `PoE 1` sprite sheet, legion, and UI art export.

use std::fs;

use pob_data_gen::assets::{GameAssetManifest, export_assets};

use crate::fixtures::{
    POE1_OTHER_TREE_CATEGORIES, poe1_raw_json, sample_img_2x2, with_raw_json, write_poe1_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

#[test]
fn exports_synthetic_poe1_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe1")?;
    let config = write_poe1_fixture(&root)?;
    let out = &config.out_dir;
    let summary = export_assets(&config)?;
    // `normalActive`, `jewel`, and `legion`, and the other categories of the tree view.
    assert_eq!(
        summary.tree_sprite_categories,
        3 + POE1_OTHER_TREE_CATEGORIES.len()
    );
    assert_eq!(summary.portrait_count, 1);
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    // Newer `3_31` (wrong size) and `3_31_ruthless` (variant tree) sheets are skipped.
    assert_eq!(
        read_png_rgba(&out.join("tree/jewel-3.png"))?,
        sample_img_2x2()
    );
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
fn poe1_sibling_sheet_fallback_requires_exact_dimensions() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-mismatch")?;
    let config = write_poe1_fixture(&root)?;
    export_assets(&config)?;
    // No plain sibling version has a 4x4 `jewel-3.png`, so the fallback fails instead of guessing.
    let mismatched = poe1_raw_json().replacen(r#""w": 2, "h": 2,"#, r#""w": 4, "h": 4,"#, 2);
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

#[test]
fn poe1_export_without_a_tree_view_category_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-missing-category")?;
    let config = write_poe1_fixture(&root)?;
    let without_frames = poe1_raw_json().replacen(r#""frame": {"#, r#""unusedFrame": {"#, 1);
    let config = with_raw_json(&config, "raw_poe1_without_frames.json", &without_frames)?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected a missing category error")?;
    assert!(
        err.contains("poe1 tree 3_30") && err.ends_with(": frame"),
        "{err}"
    );
    assert!(!config.out_dir.exists(), "a failed export writes nothing");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
