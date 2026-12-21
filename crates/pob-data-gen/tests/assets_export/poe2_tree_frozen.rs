//! Frozen `PoE 2` trees keep their own sheets when the target tree is exported again from a later
//! client: the target tree directory holds only files that the live export writes.

use std::fs;
use std::path::Path;

use pob_data_gen::assets::dds::RgbaImage;
use pob_data_gen::assets::{GameAssetManifest, export_assets};

use crate::fixtures::{
    Poe2GameFiles, solid_dds, tree_rect, write_manifest, write_poe2_fixture, write_poe2_install,
};
use crate::support::{fresh_temp_dir, read_png_rgba};

const SKILL: &str = "Art/tree_skill.dds";
/// The skill sheet that frozen `0_5` and target `1_0` have under the same name.
const FROZEN_SKILLS: &str = "tree/arrays/skills_4_4.png";
const LIVE_SKILLS: &str = "tree/1_0/skills_4_4.png";

fn copy(out: &Path, from: &str, to: &str) -> Result<(), String> {
    fs::copy(out.join(from), out.join(to))
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn manifest(out: &Path) -> Result<GameAssetManifest, String> {
    GameAssetManifest::from_path(&out.join("manifest.json"))
}

/// The first pixel of sprite `key` of `category` of tree `version`.
fn first_pixel(out: &Path, version: &str, category: &str, key: &str) -> Result<[u8; 4], String> {
    let manifest = manifest(out)?;
    let rect = tree_rect(&manifest, version, category, key)?;
    let sheet = read_png_rgba(&out.join(&rect.sheet))?;
    let offset = ((rect.y * sheet.width + rect.x) as usize) * 4;
    sheet.pixels[offset..offset + 4]
        .try_into()
        .map_err(|_| format!("{} has no pixel at {},{}", rect.sheet, rect.x, rect.y))
}

fn frozen_skills(out: &Path) -> Result<(String, RgbaImage), String> {
    let manifest = manifest(out)?;
    let sheet = tree_rect(&manifest, "0_5", "skills", "Art/a.dds")?
        .sheet
        .clone();
    let image = read_png_rgba(&out.join(&sheet))?;
    Ok((sheet, image))
}

#[test]
fn frozen_tree_keeps_its_sheet_when_the_target_tree_sheet_changes() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-frozen-shared")?;
    let mut config = write_poe2_fixture(&root)?;
    let out = config.out_dir.clone();
    export_assets(&config)?;

    // Frozen 0_5 has the same skill sheets as 1_0, so the export shares them.
    copy(&out, LIVE_SKILLS, FROZEN_SKILLS)?;
    copy(
        &out,
        "tree/1_0/skills_4_4-disabled.png",
        "tree/arrays/skills_4_4-disabled.png",
    )?;
    config.frozen_dir.clone_from(&out);
    export_assets(&config)?;
    let shared = manifest(&out)?;
    for category in ["skills", "skillsDisabled"] {
        let sheet = &tree_rect(&shared, "1_0", category, SKILL)?.sheet;
        assert!(sheet.starts_with("tree/arrays/"), "{category}: {sheet}");
    }
    for rect in shared.trees["0_5"]
        .sprites
        .values()
        .flat_map(|s| s.values())
    {
        assert!(!rect.sheet.starts_with("tree/1_0/"), "{}", rect.sheet);
    }
    let (frozen_sheet, frozen_image) = frozen_skills(&out)?;
    assert_eq!(frozen_sheet, FROZEN_SKILLS);

    // A later client changes the skill texture of the target tree.
    let mut game = Poe2GameFiles::sample();
    for (path, bytes) in &mut game.textures {
        if path == SKILL {
            *bytes = solid_dds(4, 4, [200, 10, 10, 255]);
        }
    }
    config.install = write_poe2_install(&root.join("poe2_install_patched"), &game)?;
    export_assets(&config)?;

    assert_eq!(frozen_skills(&out)?, (frozen_sheet, frozen_image));
    assert_eq!(
        tree_rect(&manifest(&out)?, "1_0", "skills", SKILL)?.sheet,
        LIVE_SKILLS
    );
    assert_eq!(
        first_pixel(&out, "1_0", "skills", SKILL)?,
        [200, 10, 10, 255]
    );
    assert_eq!(
        first_pixel(&out, "1_0", "skillsDisabled", SKILL)?,
        [100, 5, 5, 255]
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn export_fails_when_a_frozen_tree_references_the_target_tree_directory() -> Result<(), String> {
    let root = fresh_temp_dir("poe2-tree-frozen-in-live")?;
    let mut config = write_poe2_fixture(&root)?;
    let out = config.out_dir.clone();
    export_assets(&config)?;

    let mut frozen = manifest(&out)?;
    let art = frozen.trees.get_mut("0_5").ok_or("no 0_5 art")?;
    for rect in art.sprites.values_mut().flat_map(|s| s.values_mut()) {
        if rect.sheet == FROZEN_SKILLS {
            LIVE_SKILLS.clone_into(&mut rect.sheet);
        }
    }
    write_manifest(&out, &frozen)?;
    config.frozen_dir.clone_from(&out);
    let err = export_assets(&config)
        .err()
        .ok_or("expected an error for a frozen file in the target tree directory")?;
    assert!(
        err.contains("overwrites the frozen file tree/1_0/skills_4_4.png"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
