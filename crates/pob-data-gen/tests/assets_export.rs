//! Tests for `PoE 1` and `PoE 2` visual asset export into `assets/<game>/`.

mod support;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::assets::dds::{RgbaImage, write_png};
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};
use support::{build_dx10_dds, fresh_temp_dir, read_png_rgba, wrap_zstd_raw};

const POE1_RAW_JSON: &str = r#"{
  "game": "poe1",
  "tree_version": "3_30",
  "upstream_commit": "pin1",
  "sprites": {
    "normalActive": {
      "filename": "https://web.poecdn.com/image/passive-skill/skills-3.png?abcd",
      "w": 2, "h": 2,
      "coords": { "Art/a.png": { "x": 0, "y": 0, "w": 2, "h": 2 } }
    },
    "jewel": {
      "filename": "https://web.poecdn.com/image/passive-skill/jewel-3.png?1234",
      "w": 2, "h": 2,
      "coords": { "JewelBlue": { "x": 0, "y": 0, "w": 2, "h": 2 } }
    }
  },
  "extra_images": [{ "x": 1.0, "y": 2.0, "image": "Art/Str.png" }],
  "legion_sprites": {
    "treeAssets": [{
      "filename": "legion-art.png",
      "coords": { "AbyssOrbit1": { "x": 0, "y": 0, "w": 2, "h": 2 } }
    }]
  }
}"#;

const POE2_RAW_JSON: &str = r#"{
  "game": "poe2",
  "tree_version": "0_5",
  "upstream_commit": "pin2",
  "tree_dds_coords": {
    "skills_4_4_RGBA.dds.zst": { "Art/test.dds": { "slice": 1 } }
  },
  "tree_assets": { "CharacterOrbit0Normal": "Character_orbit_normal0.png" },
  "skill_dds_coords": {
    "gem-icons_4_4_RGBA.dds.zst": { "Art/gem.dds": { "slice": 1 } },
    "gem-backgrounds_4_4_RGBA.dds.zst": { "ArcPlayer": { "slice": 1, "rect": [0, 0, 4, 4] } }
  },
  "ui_dds_coords": {
    "monster-categories_4_4_RGBA.dds.zst": { "Beast": { "slice": 1, "rect": [0, 0, 2, 2] } }
  },
  "skill_icons": {
    "ArcPlayer": "art/GEM.dds", "FireballPlayer": "Art/gem.dds", "MissingPlayer": "Art/x.dds"
  }
}"#;

fn sample_img_2x2() -> RgbaImage {
    RgbaImage {
        width: 2,
        height: 2,
        pixels: [255, 128, 0, 255].repeat(4),
    }
}

fn solid_img(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
    RgbaImage {
        width,
        height,
        pixels: rgba.repeat((width * height) as usize),
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, bytes).map_err(|e| e.to_string())
}

/// Writes a `PoE 1` source tree and returns its export config. The `3_30` sprite sheet list
/// references `jewel-3.png`, which only plain `3_29` has at the expected `2x2` size.
fn write_poe1_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let src = root.join("poe1_src");
    let img_2x2 = sample_img_2x2();
    write_png(&src.join("TreeData/3_30/skills-3.png"), &img_2x2)?;
    write_png(&src.join("TreeData/3_29/jewel-3.png"), &img_2x2)?;
    write_png(
        &src.join("TreeData/3_31/jewel-3.png"),
        &solid_img(1, 1, [1, 2, 3, 255]),
    )?;
    write_png(
        &src.join("TreeData/3_31_ruthless/jewel-3.png"),
        &solid_img(2, 2, [9, 9, 9, 255]),
    )?;
    write_png(&src.join("TreeData/legion/legion-art.png"), &img_2x2)?;
    write_png(&src.join("TreeData/GoldenOil.png"), &img_2x2)?;
    write_png(&src.join("TreeData/BackgroundStr.png"), &img_2x2)?;
    write_png(&src.join("Assets/icon_helmet.png"), &img_2x2)?;
    write_png(
        &src.join("Assets/monstercategory/categorybeasts.png"),
        &img_2x2,
    )?;
    write_file(&src.join("Assets/ascendants/slayer.jpeg"), b"fakejpg")?;
    let raw_json = root.join("raw_poe1.json");
    write_file(&raw_json, POE1_RAW_JSON.as_bytes())?;
    Ok(ExportAssetsConfig {
        game: Game::Poe1,
        pob_src: src,
        raw_json,
        out_dir: root.join("out/assets/poe1"),
    })
}

/// Writes a `PoE 2` source tree with one-slice `4x4` atlases and returns its export config.
fn write_poe2_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let src = root.join("poe2_src");
    let dds_zst_4x4 = poe2_atlas_4x4();
    for atlas in [
        "TreeData/0_5/skills_4_4_RGBA.dds.zst",
        "Data/Skills/gem-icons_4_4_RGBA.dds.zst",
        "Data/Skills/gem-backgrounds_4_4_RGBA.dds.zst",
        "Assets/monster-categories_4_4_RGBA.dds.zst",
    ] {
        write_file(&src.join(atlas), &dds_zst_4x4)?;
    }
    write_png(
        &src.join("TreeData/0_5/Character_orbit_normal0.png"),
        &sample_img_2x2(),
    )?;
    write_png(&src.join("Assets/icon_helmet.png"), &sample_img_2x2())?;
    let raw_json = root.join("raw_poe2.json");
    write_file(&raw_json, POE2_RAW_JSON.as_bytes())?;
    Ok(ExportAssetsConfig {
        game: Game::Poe2,
        pob_src: src,
        raw_json,
        out_dir: root.join("out/assets/poe2"),
    })
}

fn poe2_atlas_4x4() -> Vec<u8> {
    let rgba_4x4 = [20u8, 200, 40, 255].repeat(16);
    wrap_zstd_raw(&build_dx10_dds(4, 4, 1, 28, 1, &rgba_4x4))
}

/// Returns `config` with its intermediate JSON replaced by `raw_text` in a new file.
fn with_raw_json(
    config: &ExportAssetsConfig,
    name: &str,
    raw_text: &str,
) -> Result<ExportAssetsConfig, String> {
    let raw_json: PathBuf = config.raw_json.with_file_name(name);
    write_file(&raw_json, raw_text.as_bytes())?;
    Ok(ExportAssetsConfig {
        raw_json,
        ..config.clone()
    })
}

#[test]
fn exports_synthetic_poe1_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe1")?;
    let config = write_poe1_fixture(&root)?;
    let out = &config.out_dir;
    let summary = export_assets(&config)?;
    assert_eq!(summary.tree_sprite_categories, 3);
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
    let mismatched = POE1_RAW_JSON.replacen(r#""w": 2, "h": 2,"#, r#""w": 4, "h": 4,"#, 2);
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
fn exports_synthetic_poe2_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe2")?;
    let config = write_poe2_fixture(&root)?;
    let out = &config.out_dir;
    let summary = export_assets(&config)?;
    assert_eq!(summary.tree_sprite_count, 1);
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
    assert_eq!(
        read_png_rgba(&out.join("tree/orbits/Character_orbit_normal0.png"))?,
        sample_img_2x2()
    );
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
            .join("TreeData/0_5/Character_orbit_normal0.png"),
        &orbit_v2,
    )?;
    write_file(&out.join("gems/stale_1.png"), b"stale")?;
    export_assets(&config)?;
    let orbit_out = out.join("tree/orbits/Character_orbit_normal0.png");
    assert_eq!(read_png_rgba(&orbit_out)?, orbit_v2);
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

fn exported_hash(out: &Path) -> Result<String, String> {
    GameAssetManifest::from_path(&out.join("manifest.json"))?
        .export_hash
        .ok_or_else(|| "manifest has no export_hash".to_owned())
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
            .join("TreeData/0_5/Character_orbit_normal0.png"),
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

fn multi_slice_rgba_zst(width: u32, height: u32, colors: &[[u8; 4]]) -> Vec<u8> {
    let pixels_per_slice = (width as usize) * (height as usize);
    let mut payload = Vec::with_capacity(colors.len() * pixels_per_slice * 4);
    for &rgba in colors {
        for _ in 0..pixels_per_slice {
            payload.extend_from_slice(&rgba);
        }
    }
    let slice_count = u32::try_from(colors.len()).unwrap_or(1);
    wrap_zstd_raw(&build_dx10_dds(width, height, 1, 28, slice_count, &payload))
}

#[test]
fn poe2_parallel_multi_slice_export_is_deterministic() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-parallel")?;
    let config = write_poe2_fixture(&root)?;
    let skill_colors: Vec<[u8; 4]> = (0..8u8).map(|i| [i * 30, 255 - i * 20, 40, 255]).collect();
    write_file(
        &config.pob_src.join("TreeData/0_5/skills_4_4_RGBA.dds.zst"),
        &multi_slice_rgba_zst(4, 4, &skill_colors),
    )?;
    let asc_colors = [[10, 20, 30, 255], [40, 50, 60, 255], [70, 80, 90, 255]];
    write_file(
        &config
            .pob_src
            .join("TreeData/0_5/ascendancy-background_1500_RGBA.dds.zst"),
        &multi_slice_rgba_zst(8, 8, &asc_colors),
    )?;
    let raw = r#"{
      "game": "poe2",
      "tree_version": "0_5",
      "upstream_commit": "pin2",
      "tree_dds_coords": {
        "skills_4_4_RGBA.dds.zst": {
          "Art/s1.dds": { "slice": 1 }, "Art/s4.dds": { "slice": 4 }, "Art/s8.dds": { "slice": 8 }
        },
        "ascendancy-background_1500_RGBA.dds.zst": {
          "ClassesTitan": { "slice": 1 }, "ClassesStormweaver": { "slice": 3 }
        }
      },
      "tree_assets": { "CharacterOrbit0Normal": "Character_orbit_normal0.png" },
      "skill_dds_coords": {
        "gem-icons_4_4_RGBA.dds.zst": { "Art/gem.dds": { "slice": 1 } }
      },
      "ui_dds_coords": {
        "monster-categories_4_4_RGBA.dds.zst": { "Beast": { "slice": 1, "rect": [0, 0, 2, 2] } }
      }
    }"#;
    let config = with_raw_json(&config, "raw_poe2_parallel.json", raw)?;
    export_assets(&config)?;
    let first_hash = exported_hash(&config.out_dir)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert_eq!(manifest.ascendancy_portraits.len(), 2);
    assert!(config.out_dir.join("ascendants/titan.png").is_file());
    assert!(config.out_dir.join("ascendants/stormweaver.png").is_file());

    let sheet = read_png_rgba(&config.out_dir.join("tree/skills_4_4.png"))?;
    let s8 = manifest
        .tree_sprites
        .get("skills")
        .and_then(|map| map.get("Art/s8.dds"))
        .ok_or("missing Art/s8.dds")?;
    let off = ((s8.y * sheet.width + s8.x) as usize) * 4;
    assert_eq!(&sheet.pixels[off..off + 4], &skill_colors[7]);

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
fn poe2_duplicate_png_output_paths_are_rejected() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-dup-png")?;
    let config = write_poe2_fixture(&root)?;
    let colliding = POE2_RAW_JSON.replace(
        r#""Beast": { "slice": 1, "rect": [0, 0, 2, 2] }"#,
        r#""Beast": { "slice": 1, "rect": [0, 0, 2, 2] }, "beast": { "slice": 1, "rect": [0, 0, 2, 2] }"#,
    );
    let colliding = with_raw_json(&config, "raw_poe2_dup_png.json", &colliding)?;
    let err = export_assets(&colliding)
        .err()
        .ok_or("expected duplicate PNG output path error")?;
    assert!(
        err.contains("duplicate output PNG path") && err.contains("beast.png"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
