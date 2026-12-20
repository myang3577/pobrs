//! `PoE 2` gem, UI, and orbit art export from a synthetic game install and frozen assets, and the
//! staging, swap, and hash of every export.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use pob_data_gen::assets::dds::write_png;
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};

use crate::fixtures::{
    GEM_COLOR, Poe2GameFiles, assert_ui_files, exported_hash, sample_img_2x2, solid_dds, solid_img,
    write_file, write_poe2_fixture, write_poe2_install,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

/// `config` with a new game install of `game` in `<root>/<name>`.
fn with_game(
    config: &ExportAssetsConfig,
    root: &Path,
    name: &str,
    game: &Poe2GameFiles,
) -> Result<ExportAssetsConfig, String> {
    Ok(ExportAssetsConfig {
        install: write_poe2_install(&root.join(name), game)?,
        ..config.clone()
    })
}

const ORBIT: &str = "CharacterOrbit0Normal";

/// The exported path of the `CharacterOrbit0Normal` connector art of tree `version`.
fn orbit_path(manifest: &GameAssetManifest, version: &str) -> Result<String, String> {
    manifest
        .trees
        .get(version)
        .and_then(|art| art.images.get(ORBIT))
        .cloned()
        .ok_or_else(|| format!("{version} has no {ORBIT}"))
}

#[test]
fn exports_synthetic_poe2_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe2")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    let summary = export_assets(&config)?;
    assert_eq!(summary.gem_icon_count, 1);
    assert_eq!(summary.gem_background_count, 1);
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    assert_eq!(manifest.upstream_commit, "pin2");
    let icon = manifest
        .gem_icons
        .get("Art/gem.dds")
        .ok_or("missing Art/gem.dds gem icon")?;
    assert_eq!(icon.sheet, "gems/gem-icons_4_4.png");
    // The `4x4` hover texture is downscaled by 4.
    let bg_rect = manifest
        .gem_backgrounds
        .get("ArcPlayer")
        .ok_or("missing ArcPlayer gem background")?;
    assert_eq!(bg_rect.sheet, "gems/gem-backgrounds_4_4.png");
    assert_eq!((bg_rect.w, bg_rect.h), (1, 1));
    assert_eq!((bg_rect.orig_w, bg_rect.orig_h), (Some(4), Some(4)));
    // The UI image rectangle is inclusive: `0 0 1 1` is `2x2`. The test category is skipped, and
    // stale frozen monster category icons are replaced by the game install's icons.
    assert_eq!(
        read_png_rgba(&out.join("ui/monstercategory/beast.png"))?,
        solid_img(2, 2, GEM_COLOR)
    );
    assert!(!out.join("ui/monstercategory/dnt_test.png").exists());
    assert!(!out.join("ui/monstercategory/stale_cat.png").exists());
    assert!(!manifest.ui_icons.contains_key("monstercategory/stale_cat"));
    // Exact and case-insensitive icon paths resolve to the exact `gem_icons` key.
    assert_eq!(
        manifest.skill_icons,
        BTreeMap::from([
            ("ArcPlayer".to_owned(), "Art/gem.dds".to_owned()),
            ("FireballPlayer".to_owned(), "Art/gem.dds".to_owned()),
        ])
    );
    // Both tree versions share the frozen connector art file.
    for version in ["0_5", "1_0"] {
        let orbit = orbit_path(&manifest, version)?;
        assert_eq!(orbit, "tree/0_5/orbits/Character_orbit_normal0.png");
        assert_eq!(read_png_rgba(&out.join(orbit))?, sample_img_2x2());
    }
    assert!(!out.join("tree/1_0/orbits").exists());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn ui_images_of_the_game_replace_the_frozen_copies() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-ui-files")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    assert_ui_files(&config.out_dir, "vaalitemicon", "itemsheaderrareleft")?;
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_reexport_replaces_stale_output_and_keeps_frozen_orbits() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-reexport")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    export_assets(&config)?;
    write_file(&out.join("gems/stale_1.png"), b"stale")?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    let orbit_out = orbit_path(&manifest, "1_0")?;
    assert_eq!(orbit_out, "tree/0_5/orbits/Character_orbit_normal0.png");
    assert_eq!(read_png_rgba(&out.join(orbit_out))?, sample_img_2x2());
    assert!(!out.join("gems/stale_1.png").exists());
    let siblings: Vec<OsString> = fs::read_dir(root.join("out/assets"))
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(
        siblings,
        vec![OsString::from("poe2")],
        "no staging leftovers"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn export_hash_is_stable_and_changes_with_exported_content() -> Result<(), String> {
    let root = fresh_temp_dir("export-hash")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let first = exported_hash(&config.out_dir)?;
    assert_eq!(first.len(), 16);
    assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()), "{first}");

    export_assets(&config)?;
    assert_eq!(exported_hash(&config.out_dir)?, first);

    // Same manifest layout and upstream commit, different frozen orbit image bytes.
    write_png(
        &config
            .frozen_dir
            .join("tree/0_5/orbits/Character_orbit_normal0.png"),
        &solid_img(2, 2, [7, 7, 7, 255]),
    )?;
    export_assets(&config)?;
    assert_ne!(exported_hash(&config.out_dir)?, first);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn concurrent_exports_under_one_parent_do_not_share_staging() -> Result<(), String> {
    let root = fresh_temp_dir("export-concurrent")?;
    let config = write_poe2_fixture(&root)?;
    let configs: Vec<ExportAssetsConfig> = (0..4)
        .map(|index| ExportAssetsConfig {
            out_dir: root.join(format!("out/assets/poe2-{index}")),
            ..config.clone()
        })
        .collect();
    let results: Vec<Result<(), String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = configs
            .iter()
            .map(|config| scope.spawn(move || export_assets(config).map(|_| ())))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("export thread failed".to_owned()))
            })
            .collect()
    });
    for (config, result) in configs.iter().zip(results) {
        result?;
        assert_eq!(exported_hash(&config.out_dir)?.len(), 16);
    }
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_duplicate_atlas_keys_fail_without_touching_previous_output() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-collision")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    // A second `ArcPlayer` gem names an `8x8` texture, so the name is on two sheets.
    let mut game = Poe2GameFiles::sample();
    game.skill_gems
        .push(("ArcPlayer".to_owned(), "Art/hover8.dds".to_owned()));
    game.textures
        .push(("Art/hover8.dds".to_owned(), solid_dds(8, 8, GEM_COLOR)));
    let colliding = with_game(&config, &root, "install-colliding", &game)?;
    let err = export_assets(&colliding)
        .err()
        .ok_or("expected a collision error")?;
    assert!(err.contains("sprite 'ArcPlayer' collides"), "{err}");
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert_eq!(
        manifest.gem_backgrounds.len(),
        1,
        "previous export is intact"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_parallel_multi_slice_export_is_deterministic() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-parallel")?;
    let config = write_poe2_fixture(&root)?;
    let gem_colors: Vec<[u8; 4]> = (0..8u8).map(|i| [i * 30, 255 - i * 20, 40, 255]).collect();
    let mut game = Poe2GameFiles::sample();
    for (idx, color) in gem_colors.iter().enumerate() {
        let icon = format!("Art/g{idx}.dds");
        game.active_skills
            .push((format!("Skill {idx}"), icon.clone()));
        game.textures.push((icon, solid_dds(4, 4, *color)));
    }
    let config = with_game(&config, &root, "install-parallel", &game)?;
    export_assets(&config)?;
    let first_hash = exported_hash(&config.out_dir)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert_eq!(manifest.gem_icons.len(), 9);
    let g7 = manifest
        .gem_icons
        .get("Art/g7.dds")
        .ok_or("missing Art/g7.dds")?;
    let sheet = read_png_rgba(&config.out_dir.join(&g7.sheet))?;
    let off = ((g7.y * sheet.width + g7.x) as usize) * 4;
    assert_eq!(&sheet.pixels[off..off + 4], &gem_colors[7]);

    export_assets(&config)?;
    assert_eq!(exported_hash(&config.out_dir)?, first_hash);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_export_reports_a_corrupt_texture_without_clobbering() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-corrupt")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let prior_hash = exported_hash(&config.out_dir)?;
    let mut game = Poe2GameFiles::sample();
    for (path, bytes) in &mut game.textures {
        if path == "Art/hover.dds" {
            *bytes = b"not a DDS file".to_vec();
        }
    }
    let corrupt = with_game(&config, &root, "install-corrupt", &game)?;
    let err = export_assets(&corrupt)
        .err()
        .ok_or("expected a corrupt texture failure")?;
    assert!(
        err.to_ascii_lowercase().contains("art/hover.dds"),
        "expected the failing texture in the error: {err}"
    );
    assert_eq!(exported_hash(&config.out_dir)?, prior_hash);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_duplicate_sheet_output_paths_are_rejected() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-dup-png")?;
    let config = write_poe2_fixture(&root)?;
    let mut game = Poe2GameFiles::sample();
    game.monster_categories
        .push(("beast".to_owned(), "Art/UI/MonsterBeast".to_owned()));
    let colliding = with_game(&config, &root, "install-dup-png", &game)?;
    let err = export_assets(&colliding)
        .err()
        .ok_or("expected duplicate sheet output path error")?;
    assert!(
        err.contains("duplicate output sheet path") && err.contains("beast.png"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_unknown_skill_icon_fails_without_clobbering_previous_output() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-missing-skill-icon")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let prior_hash = exported_hash(&config.out_dir)?;

    let bad_icons = root.join("bad_skill_icons.json");
    write_file(
        &bad_icons,
        br#"{"ArcPlayer": "Art/gem.dds", "AncestralCryPlayer": "Art/RenamedByPatch.dds"}"#,
    )?;
    let mut bad_config = config.clone();
    bad_config.skill_icons = Some(bad_icons);
    let err = export_assets(&bad_config)
        .err()
        .ok_or("expected missing skill icon error")?;
    assert!(
        err.contains("AncestralCryPlayer") && err.contains("Art/RenamedByPatch.dds"),
        "{err}"
    );
    assert_eq!(exported_hash(&config.out_dir)?, prior_hash);

    bad_config.skill_icons = None;
    let missing_err = export_assets(&bad_config)
        .err()
        .ok_or("expected missing skill-icons.json path error")?;
    assert!(missing_err.contains("skill-icons.json"), "{missing_err}");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_frozen_skill_icons_are_not_carried_forward() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-no-frozen-skill-icons")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert!(!manifest.skill_icons.contains_key("StaleFrozenSkill"));
    assert_eq!(
        manifest.skill_icons.keys().collect::<Vec<_>>(),
        ["ArcPlayer", "FireballPlayer"]
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
