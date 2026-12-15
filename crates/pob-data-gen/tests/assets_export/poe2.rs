//! `PoE 2` gem, UI, and orbit art export, and the staging, swap, and hash of every export.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;

use pob_data_gen::assets::dds::write_png;
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};

use crate::fixtures::{
    POE2_RAW_JSON, exported_hash, multi_slice_rgba_zst, poe2_atlas_4x4, sample_img_2x2, solid_img,
    with_raw_json, write_file, write_poe2_fixture,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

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
    let bg_rect = manifest
        .gem_backgrounds
        .get("ArcPlayer")
        .ok_or("missing ArcPlayer gem background")?;
    assert_eq!((bg_rect.w, bg_rect.h), (1, 1));
    assert_eq!((bg_rect.orig_w, bg_rect.orig_h), (Some(4), Some(4)));
    assert!(out.join("ui/monstercategory/beast.png").is_file());
    // Exact and case-insensitive icon paths resolve to the exact `gem_icons` key.
    assert_eq!(
        manifest.skill_icons,
        BTreeMap::from([
            ("ArcPlayer".to_owned(), "Art/gem.dds".to_owned()),
            ("FireballPlayer".to_owned(), "Art/gem.dds".to_owned()),
        ])
    );
    // Both tree versions have the same connector art, so they share one file.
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
fn poe2_reexport_replaces_stale_output_and_refreshes_orbits() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-reexport")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    export_assets(&config)?;
    let orbit_v2 = solid_img(1, 1, [7, 7, 7, 255]);
    write_png(
        &config
            .pob_src
            .join("TreeData/1_0/Character_orbit_normal0.png"),
        &orbit_v2,
    )?;
    write_file(&out.join("gems/stale_1.png"), b"stale")?;
    export_assets(&config)?;
    // The `1_0` art now differs from the `0_5` art, so it has its own file.
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    let orbit_out = orbit_path(&manifest, "1_0")?;
    assert_eq!(orbit_out, "tree/1_0/orbits/Character_orbit_normal0.png");
    assert_eq!(read_png_rgba(&out.join(orbit_out))?, orbit_v2);
    let old_orbit = out.join(orbit_path(&manifest, "0_5")?);
    assert_eq!(read_png_rgba(&old_orbit)?, sample_img_2x2());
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

    // Same manifest layout and upstream commit, different image bytes.
    write_png(
        &config
            .pob_src
            .join("TreeData/1_0/Character_orbit_normal0.png"),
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
    write_file(
        &config
            .pob_src
            .join("Data/Skills/gem-icons_8_8_RGBA.dds.zst"),
        &poe2_atlas_4x4(),
    )?;
    let colliding = POE2_RAW_JSON.replace(
        r#""gem-icons_4_4_RGBA.dds.zst": { "Art/gem.dds": { "slice": 1 } },"#,
        r#""gem-icons_4_4_RGBA.dds.zst": { "Art/gem.dds": { "slice": 1 } },
           "gem-icons_8_8_RGBA.dds.zst": { "Art/gem.dds": { "slice": 1 } },"#,
    );
    let colliding = with_raw_json(&config, "raw_poe2_colliding.json", &colliding)?;
    let err = export_assets(&colliding)
        .err()
        .ok_or("expected a collision error")?;
    assert!(err.contains("sprite 'Art/gem.dds' collides"), "{err}");
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert_eq!(manifest.gem_icons.len(), 1, "previous export is intact");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_parallel_multi_slice_export_is_deterministic() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-parallel")?;
    let config = write_poe2_fixture(&root)?;
    let gem_colors: Vec<[u8; 4]> = (0..8u8).map(|i| [i * 30, 255 - i * 20, 40, 255]).collect();
    write_file(
        &config
            .pob_src
            .join("Data/Skills/gem-icons_4_4_RGBA.dds.zst"),
        &multi_slice_rgba_zst(4, 4, &gem_colors),
    )?;
    let raw = POE2_RAW_JSON.replace(
        r#""gem-icons_4_4_RGBA.dds.zst": { "Art/gem.dds": { "slice": 1 } },"#,
        r#""gem-icons_4_4_RGBA.dds.zst": {
             "Art/gem.dds": { "slice": 1 }, "Art/g4.dds": { "slice": 4 }, "Art/g8.dds": { "slice": 8 }
           },"#,
    );
    let config = with_raw_json(&config, "raw_poe2_parallel.json", &raw)?;
    export_assets(&config)?;
    let first_hash = exported_hash(&config.out_dir)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let g8 = manifest
        .gem_icons
        .get("Art/g8.dds")
        .ok_or("missing Art/g8.dds")?;
    let sheet = read_png_rgba(&config.out_dir.join(&g8.sheet))?;
    let off = ((g8.y * sheet.width + g8.x) as usize) * 4;
    assert_eq!(&sheet.pixels[off..off + 4], &gem_colors[7]);

    export_assets(&config)?;
    assert_eq!(exported_hash(&config.out_dir)?, first_hash);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_parallel_export_reports_corrupt_atlas_without_clobbering() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-corrupt")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let prior_hash = exported_hash(&config.out_dir)?;
    write_file(
        &config
            .pob_src
            .join("Data/Skills/gem-backgrounds_4_4_RGBA.dds.zst"),
        b"not valid zstd",
    )?;
    let err = export_assets(&config)
        .err()
        .ok_or("expected corrupt zstd failure")?;
    assert!(
        err.contains("gem-backgrounds_4_4_RGBA.dds.zst"),
        "expected failing atlas path in error: {err}"
    );
    assert_eq!(exported_hash(&config.out_dir)?, prior_hash);
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn poe2_duplicate_sheet_output_paths_are_rejected() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-dup-png")?;
    let config = write_poe2_fixture(&root)?;
    let colliding = POE2_RAW_JSON.replace(
        r#""Beast": { "slice": 1, "rect": [0, 0, 2, 2] }"#,
        r#""Beast": { "slice": 1, "rect": [0, 0, 2, 2] }, "beast": { "slice": 1, "rect": [0, 0, 2, 2] }"#,
    );
    let colliding = with_raw_json(&config, "raw_poe2_dup_png.json", &colliding)?;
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
