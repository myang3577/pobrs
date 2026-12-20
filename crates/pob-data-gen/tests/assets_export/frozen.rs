//! Guarantees that asset exports never delete frozen files or their manifest entries, including
//! repeated in-place exports (`frozen_dir == out_dir`).

use std::fs;

use pob_core::Game;
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};

use crate::fixtures::{
    exported_hash, poe1_3_29_skills, sample_img_2x2, write_manifest, write_poe1_fixture,
    write_poe2_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

#[test]
fn in_place_export_never_deletes_frozen_poe1_files_or_manifest_entries() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-poe1-inplace")?;
    let mut config = write_poe1_fixture(&root)?;
    // Run in-place against `frozen_dir`, just as `export_assets.sh poe1 data ...` does.
    config.out_dir.clone_from(&config.frozen_dir);
    let out = &config.out_dir;

    export_assets(&config)?;
    let first_hash = exported_hash(out)?;
    // Second in-place run must keep every frozen file and manifest entry intact and hash-stable.
    export_assets(&config)?;
    assert_eq!(exported_hash(out)?, first_hash);

    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    assert!(manifest.trees.contains_key("3_29"), "frozen tree kept");
    assert_eq!(
        read_png_rgba(&out.join("tree/3_29/skills-3.png"))?,
        poe1_3_29_skills()
    );
    assert_eq!(
        read_png_rgba(&out.join("tree/legion/legion-art.png"))?,
        sample_img_2x2()
    );
    for (key, rel) in [
        ("GoldenOil", "ui/oils/GoldenOil.png"),
        ("BackgroundStr", "ui/tree/BackgroundStr.png"),
        ("icon_helmet", "ui/icon_helmet.png"),
        (
            "monstercategory/categorybeasts",
            "ui/monstercategory/categorybeasts.png",
        ),
    ] {
        assert_eq!(manifest.ui_icons.get(key).map(String::as_str), Some(rel));
        assert!(out.join(rel).is_file(), "frozen file {rel} kept");
    }
    assert_eq!(
        manifest
            .ascendancy_portraits
            .get("slayer")
            .map(String::as_str),
        Some("ascendants/slayer.jpeg")
    );
    assert_eq!(
        fs::read(out.join("ascendants/slayer.jpeg")).map_err(|e| e.to_string())?,
        b"fakejpg"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn in_place_export_never_deletes_frozen_poe2_files_or_manifest_entries() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-poe2-inplace")?;
    let mut config = write_poe2_fixture(&root)?;
    config.out_dir.clone_from(&config.frozen_dir);
    let out = &config.out_dir;

    export_assets(&config)?;
    let first_hash = exported_hash(out)?;
    export_assets(&config)?;
    assert_eq!(exported_hash(out)?, first_hash);

    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    let frozen_tree = manifest.trees.get("0_5").ok_or("frozen 0_5 tree kept")?;
    assert_eq!(frozen_tree.sprites.len(), 10);
    assert!(out.join("tree/arrays/skills_4_4.png").is_file());
    assert!(
        out.join("tree/0_5/orbits/Character_orbit_normal0.png")
            .is_file()
    );
    assert_eq!(
        manifest.ui_icons.get("icon_helmet").map(String::as_str),
        Some("ui/icon_helmet.png")
    );
    assert!(out.join("ui/icon_helmet.png").is_file());
    // Skill icons come from the raw `skill_icons` input, never carried forward from frozen.
    assert!(manifest.skill_icons.contains_key("FireballPlayer"));
    assert!(!manifest.skill_icons.contains_key("StaleFrozenSkill"));
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn missing_frozen_file_fails_without_clobbering_existing_output() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-missing-file")?;
    let config = write_poe1_fixture(&root)?;
    export_assets(&config)?;
    let prior_hash = exported_hash(&config.out_dir)?;

    fs::remove_file(config.frozen_dir.join("ui/oils/GoldenOil.png")).map_err(|e| e.to_string())?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected missing frozen asset error")?;
    assert!(
        err.contains("missing frozen asset") && err.contains("GoldenOil.png"),
        "{err}"
    );
    assert_eq!(exported_hash(&config.out_dir)?, prior_hash);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn frozen_manifest_wrong_game_is_rejected() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-wrong-game")?;
    let config = write_poe1_fixture(&root)?;
    let mut frozen = GameAssetManifest::from_path(&config.frozen_dir.join("manifest.json"))?;
    frozen.game = Game::Poe2;
    write_manifest(&config.frozen_dir, &frozen)?;

    let err = export_assets(&config)
        .err()
        .ok_or("expected wrong game error")?;
    assert!(
        err.contains("is for poe2, expected poe1"),
        "unexpected error: {err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn invalid_frozen_asset_path_is_rejected() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-bad-path")?;
    let config = write_poe1_fixture(&root)?;
    let mut frozen = GameAssetManifest::from_path(&config.frozen_dir.join("manifest.json"))?;
    frozen
        .ui_icons
        .insert("escape".to_owned(), "../outside.png".to_owned());
    write_manifest(&config.frozen_dir, &frozen)?;

    let err = export_assets(&config)
        .err()
        .ok_or("expected invalid path error")?;
    assert!(err.contains("invalid frozen asset path"), "{err}");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_frozen_tree_missing_required_category_fails() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-poe2-missing-cat")?;
    let config = write_poe2_fixture(&root)?;
    let mut frozen = GameAssetManifest::from_path(&config.frozen_dir.join("manifest.json"))?;
    frozen
        .trees
        .get_mut("0_5")
        .ok_or("missing 0_5")?
        .sprites
        .remove("jewelSockets");
    write_manifest(&config.frozen_dir, &frozen)?;

    let err = export_assets(&config)
        .err()
        .ok_or("expected missing category error")?;
    assert!(
        err.contains("poe2 tree 0_5") && err.ends_with(": jewelSockets"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn missing_frozen_tree_version_fails() -> Result<(), String> {
    let root = fresh_temp_dir("frozen-missing-tree")?;
    let mut config: ExportAssetsConfig = write_poe1_fixture(&root)?;
    config.tree_versions.push("3_20".to_owned());

    let err = export_assets(&config)
        .err()
        .ok_or("expected missing frozen tree error")?;
    assert!(
        err.contains("frozen manifest has no poe1 tree 3_20"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
