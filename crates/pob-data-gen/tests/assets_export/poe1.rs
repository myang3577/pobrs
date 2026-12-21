//! `PoE 1` sprite sheet, frozen legion/historical tree, and UI art export.

use std::fs;
use std::path::{Path, PathBuf};

use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};

use crate::fixtures::{
    POE1_ATLAS_CATEGORIES, POE1_OTHER_TREE_CATEGORIES, POE1_RING_CONQUERORS, assert_ui_files,
    poe1_3_29_skills, poe1_atlas_export_json, poe1_export_json, poe1_ring_img, sample_img_2x2,
    tree_rect, write_file, write_manifest, write_poe1_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

/// The GGG export of tree `version`.
fn tree_art_dir<'a>(config: &'a ExportAssetsConfig, version: &str) -> Result<&'a Path, String> {
    config
        .tree_art
        .get(version)
        .map(PathBuf::as_path)
        .ok_or_else(|| format!("no tree art for {version}"))
}

#[test]
fn exports_synthetic_poe1_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe1")?;
    let config = write_poe1_fixture(&root)?;
    let out = &config.out_dir;
    let summary = export_assets(&config)?;
    assert_eq!(summary.tree_versions, ["3_29", "3_30"]);
    assert_eq!(summary.atlas_tree_versions, ["3_30"]);
    assert_eq!(
        summary.atlas_tree_sprite_count,
        POE1_ATLAS_CATEGORIES.len() + 1
    );
    assert_eq!(summary.portrait_count, 1);
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    assert_eq!(manifest.upstream_commit, "pin1");
    // `normalActive`, `jewel`, and `legion`, the other categories of the tree view, and the
    // `jewelRadius` of the GGG export.
    for (version, categories, images) in [
        ("3_29", 3, &["Art/Str.png"][..]),
        ("3_30", 4, &["Art/Str.png", "Art/Dex.png"][..]),
    ] {
        let art = manifest.trees.get(version).ok_or(version)?;
        assert_eq!(
            art.sprites.len(),
            categories + POE1_OTHER_TREE_CATEGORIES.len(),
            "{version}"
        );
        let names: Vec<_> = art.extra_images.iter().map(|i| i.image.as_str()).collect();
        assert_eq!(names, images, "{version}");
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
fn poe1_ui_images_of_the_game_replace_the_frozen_copies() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-ui-files")?;
    let config = write_poe1_fixture(&root)?;
    export_assets(&config)?;
    assert_ui_files(&config.out_dir, "crusadericon", "itemsheaderrareleft")?;
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn trees_draw_the_tree_zoom_level_of_the_ggg_export() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-zoom")?;
    let config = write_poe1_fixture(&root)?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let icon = tree_rect(&manifest, "3_30", "normalActive", "Art/a.png")?;
    assert_eq!((icon.x, icon.y, icon.w, icon.h), (0, 0, 2, 2));
    // `jewel-radius.png` has one size. A coordinate list takes its last value, as upstream does.
    let radius = tree_rect(&manifest, "3_30", "jewelRadius", "JewelRadius")?;
    assert_eq!(radius.sheet, "tree/3_30/jewel-radius.png");
    assert_eq!((radius.x, radius.y, radius.w, radius.h), (0, 0, 2, 2));
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_variants_share_their_base_ggg_export() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-variants")?;
    let mut config = write_poe1_fixture(&root)?;
    config.tree_versions.push("3_30_ruthless".to_owned());
    let out = &config.out_dir;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    assert_eq!(
        manifest.trees.get("3_30"),
        manifest.trees.get("3_30_ruthless")
    );
    assert!(
        !out.join("tree/3_30_ruthless").exists(),
        "identical variant sheets deduplicate to the base version"
    );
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
    // The equal `jewel-3.png` sheet of the `3_30` GGG export shares frozen `3_29`'s file.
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
fn poe1_export_without_a_sheet_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-missing-sheet")?;
    let config = write_poe1_fixture(&root)?;
    export_assets(&config)?;
    let sheet = tree_art_dir(&config, "3_30")?.join("assets/jewel-3.png");
    fs::remove_file(&sheet).map_err(|err| err.to_string())?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected a missing sheet error")?;
    assert!(
        err.contains("missing PoE 1 tree sheet") && err.contains("jewel-3.png"),
        "{err}"
    );
    assert!(
        config.out_dir.join("manifest.json").is_file(),
        "failed export keeps the old output"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_export_with_unexported_ggg_tree_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-unexported-ggg")?;
    let mut config = write_poe1_fixture(&root)?;
    config
        .tree_art
        .insert("3_31".to_owned(), root.join("poe1_tree_art/3_31"));
    let err = export_assets(&config)
        .err()
        .ok_or("expected an unexported tree error")?;
    assert!(
        err.contains("PoE 1 tree 3_31 has a GGG export but is not exported"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_export_without_a_tree_view_category_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-missing-category")?;
    let config = write_poe1_fixture(&root)?;
    // The GGG export of `3_30` loses its frames.
    let without_frames = poe1_export_json().replacen(r#""frame": {"#, r#""unusedFrame": {"#, 1);
    write_file(
        &tree_art_dir(&config, "3_30")?.join("data.json"),
        without_frames.as_bytes(),
    )?;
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
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_export_without_a_conqueror_ring_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-missing-ring")?;
    let config = write_poe1_fixture(&root)?;
    let mut frozen = GameAssetManifest::from_path(&config.frozen_dir.join("manifest.json"))?;
    frozen.ui_icons.remove("PassiveSkillScreenVaalJewelCircle2");
    write_manifest(&config.frozen_dir, &frozen)?;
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

#[test]
fn exports_poe1_atlas_tree_art_under_atlas_directory_and_preserves_frozen() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-atlas-art")?;
    let mut config = write_poe1_fixture(&root)?;
    let out = config.out_dir.clone();
    export_assets(&config)?;

    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    let atlas_art = manifest
        .atlas_trees
        .get("3_30")
        .ok_or("missing atlas 3_30")?;
    assert_eq!(
        atlas_art.extra_images,
        [] as [pob_data_gen::assets::ExtraTreeImage; 0]
    );
    let wormhole = atlas_art
        .sprites
        .get("wormholeActive")
        .and_then(|cat| cat.get("wormholeActive"))
        .ok_or("missing wormholeActive sprite")?;
    assert_eq!(wormhole.sheet, "atlas/3_30/atlas-skills-3.png");
    assert_eq!(read_png_rgba(&out.join(&wormhole.sheet))?, sample_img_2x2());
    let overlay = atlas_art
        .sprites
        .get("masteryOverlay")
        .and_then(|cat| cat.get("MasteryOverlay"))
        .ok_or("missing masteryOverlay sprite")?;
    assert_eq!(overlay.sheet, "atlas/3_30/atlas-mastery-overlay.png");

    // A second export without live atlas_tree_art preserves the frozen Atlas art from frozen_dir.
    config.frozen_dir = out.clone();
    config.out_dir = root.join("out2/assets/poe1");
    config.atlas_tree_art.clear();
    export_assets(&config)?;
    let preserved = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert_eq!(preserved.atlas_trees.get("3_30"), Some(atlas_art));
    assert!(
        config
            .out_dir
            .join("atlas/3_30/atlas-skills-3.png")
            .is_file()
    );

    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe1_atlas_export_without_required_category_fails() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-atlas-missing-cat")?;
    let config = write_poe1_fixture(&root)?;
    let atlas_dir = config
        .atlas_tree_art
        .get("3_30")
        .ok_or("missing atlas art dir")?;
    let without_wormhole =
        poe1_atlas_export_json().replacen(r#""wormholeActive""#, r#""unusedCat""#, 1);
    write_file(&atlas_dir.join("data.json"), without_wormhole.as_bytes())?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected missing atlas category error")?;
    assert!(err.contains("wormholeActive"), "{err}");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
