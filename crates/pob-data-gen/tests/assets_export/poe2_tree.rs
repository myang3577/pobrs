//! `PoE 2` target passive tree sheets exported from the local game install (`Art/UIImages1.txt`,
//! `.datc64` tables, `Metadata/PassiveSkillGraph.psg`, and `DDS` textures), and the check that
//! the tree view gets every category it draws with.

use std::fs;
use std::path::PathBuf;

use pob_data_gen::assets::{GameAssetManifest, SpriteRect, export_assets};

use crate::fixtures::{gradient_img_4x4, tree_rect, write_poe2_fixture};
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
fn game_file_tree_sheets_export_into_the_categories_of_the_tree_view() -> Result<(), String> {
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
            "jewelSockets",
            "legion",
            "masteryActiveEffect",
            "oils",
            "skills",
            "skillsDisabled",
        ]
    );

    let skill = rect(&manifest, "skills", "Art/tree_skill.dds")?;
    assert_eq!(skill.sheet, "tree/1_0/skills_4_4.png");
    assert_eq!(
        (skill.w, skill.h, skill.orig_w, skill.orig_h),
        (4, 4, None, None)
    );
    rect(&manifest, "skills", "art/quest_icon.dds")?;
    rect(&manifest, "skills", "Art/tree_variant.dds")?;

    let class_art = rect(&manifest, "ascendancyBackground", "ClassesWitch")?;
    assert!(
        std::path::Path::new(&class_art.sheet)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("webp")),
        "{}",
        class_art.sheet
    );
    rect(&manifest, "ascendancyBackground", "ClassesLich")?;

    assert_eq!(rect(&manifest, "groupBackground", "BGTree")?.w, 4);
    assert_eq!(rect(&manifest, "groupBackground", "BGTreeActive")?.w, 4);
    assert_eq!(
        rect(&manifest, "groupBackground", "PSGroupBackground1")?.w,
        4
    );

    rect(&manifest, "frame", "PSSkillFrame")?;
    rect(&manifest, "frame", "LichFrameSmallAllocated")?;
    rect(&manifest, "frame", "LichFrameLargeNormal")?;
    rect(&manifest, "frame", "art/bonus_frame.dds")?;
    rect(&manifest, "frame", "GoldenNumber1")?;

    let effect = rect(&manifest, "masteryActiveEffect", "Art/UI/Effect")?;
    assert!(
        std::path::Path::new(&effect.sheet)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("webp")),
        "{}",
        effect.sheet
    );
    rect(&manifest, "jewelSockets", "Ruby")?;
    rect(&manifest, "oils", "Fear")?;
    rect(&manifest, "legion", "Art/legion_icon.dds")?;

    let art = manifest.trees.get("1_0").ok_or("no 1_0 art")?;
    assert_eq!(
        art.connection_art.get("default").map(String::as_str),
        Some("Character")
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn unallocated_art_uses_half_gray_copies_of_the_skills_and_frame_sheets() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-disabled")?;
    let config = write_poe2_fixture(&root)?;
    export_assets(&config)?;
    let manifest = GameAssetManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let out = &config.out_dir;

    for (full, gray, key) in [
        ("skills", "skillsDisabled", "Art/tree_skill.dds"),
        ("frame", "frameDisabled", "PSSkillFrame"),
    ] {
        let active = rect(&manifest, full, key)?;
        let disabled = rect(&manifest, gray, key)?;
        assert_eq!(
            (disabled.x, disabled.y, disabled.w, disabled.h),
            (active.x, active.y, active.w, active.h)
        );
        let sheet = read_png_rgba(&out.join(&disabled.sheet))?;
        let source = gradient_img_4x4();
        for row in 0..4u32 {
            for col in 0..4u32 {
                let dst_off =
                    (((disabled.y + row) * sheet.width + (disabled.x + col)) as usize) * 4;
                let src_off = ((row * 4 + col) as usize) * 4;
                let color = &source.pixels[src_off..src_off + 4];
                let expected: Vec<u8> = color[..3]
                    .iter()
                    .map(|&ch| u8::try_from((u32::from(ch) * 128 + 127) / 255).unwrap_or(0))
                    .chain([color[3]])
                    .collect();
                assert_eq!(&sheet.pixels[dst_off..dst_off + 4], expected.as_slice());
            }
        }
    }
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn rejects_ggg_tree_art_for_poe2() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-reject-ggg")?;
    let mut config = write_poe2_fixture(&root)?;
    config
        .tree_art
        .insert("1_0".to_owned(), PathBuf::from("unused"));
    let err = export_assets(&config)
        .err()
        .ok_or("expected GGG tree_art rejection")?;
    assert!(err.contains("local game install"), "{err}");
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn new_poe2_target_tree_version_exports_without_frozen_manifest_entry() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-new-version")?;
    let mut config = write_poe2_fixture(&root)?;
    config.tree_versions = vec!["0_5".to_owned(), "1_1".to_owned()];
    config.target_tree = Some("1_1".to_owned());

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
