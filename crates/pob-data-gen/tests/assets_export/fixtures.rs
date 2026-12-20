//! Synthetic upstream source trees and intermediate JSON for the asset export tests.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image_webp::{ColorType, WebPEncoder};
use pob_core::Game;
use pob_data_gen::assets::dds::{RgbaImage, write_png};
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, SpriteRect};

use crate::support::{build_dx10_dds, wrap_zstd_raw};

/// The `sprites.lua` art of one `PoE 1` tree version. The sheets are `skills-3.png` of the version
/// and `jewel-3.png`, which only plain `3_29` has. It names no standalone images.
const POE1_TREE_JSON: &str = r#"{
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
  "assets": []
}"#;

/// The other `PoE 1` categories that the tree view needs. The fixture puts them on `skills-3.png`.
pub(crate) const POE1_OTHER_TREE_CATEGORIES: &[&str] = &[
    "ascendancy",
    "background",
    "frame",
    "groupBackground",
    "keystoneActive",
    "keystoneInactive",
    "line",
    "mastery",
    "masteryActiveEffect",
    "masteryActiveSelected",
    "masteryConnected",
    "masteryInactive",
    "normalInactive",
    "notableActive",
    "notableInactive",
    "startNode",
];

pub(crate) const POE2_RAW_JSON: &str = r#"{
  "game": "poe2",
  "upstream_commit": "pin2",
  "trees": {
    "0_5": {
      "dds_coords": {
        "skills_4_4_RGBA.dds.zst": { "Art/a.dds": { "slice": 1 }, "Art/b.dds": { "slice": 2 } },
        "skills-disabled_4_4_RGBA.dds.zst": { "Art/a.dds": { "slice": 1 } },
        "group-background_4_4_RGBA.dds.zst": {
          "PSSkillFrame": { "slice": 1 }, "PSGroupBackground1": { "slice": 2 }
        },
        "ascendancy-background_4_4_RGBA.dds.zst": {
          "ClassesDeadeye": { "slice": 1 }, "BGTree": { "slice": 2 }
        },
        "mastery-active-effect_4_4_RGBA.dds.zst": { "Art/effect": { "slice": 1 } },
        "jewel-sockets_4_4_RGBA.dds.zst": { "Ruby": { "slice": 1 } },
        "oils_4_4_RGBA.dds.zst": { "Fear": { "slice": 2 } },
        "legion_4_4_RGBA.dds.zst": {
          "art/textures/interface/2d/2dart/uiimages/ingame/abyss/abysspassiveskillscreenjewelcircle1.dds": {
            "slice": 2, "rect": [0, 0, 3, 3]
          }
        }
      },
      "assets": { "CharacterOrbit0Normal": "Character_orbit_normal0.png" },
      "connection_art": { "ascendancy": "CharacterAscendancy", "default": "Character" }
    },
    "1_0": {
      "sprite_coords": {
        "background-witch.webp": { "classWitch:Class0": { "x": 0, "y": 0, "w": 4, "h": 4 } },
        "background.webp": { "Background2": { "x": 0, "y": 0, "w": 4, "h": 4 } },
        "frame.webp": { "PSSkillFrame": { "x": 0, "y": 0, "w": 2, "h": 2 } },
        "group-background.webp": { "BGTree": { "x": 0, "y": 0, "w": 4, "h": 4 } },
        "mastery-effect-active.webp": { "Art/effect.png": { "x": 0, "y": 0, "w": 4, "h": 4 } },
        "skills.webp": {
          "Art/a.png": { "x": 0, "y": 0, "w": 2, "h": 2 }, "Art/b.png": { "x": 2, "y": 2, "w": 2, "h": 2 }
        }
      },
      "assets": { "CharacterOrbit0Normal": "Character_orbit_normal0.png" },
      "connection_art": { "ascendancy": "CharacterAscendancy", "default": "Character" }
    }
  },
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

/// The `PoE 2` `1_0` tree sheets of [`POE2_RAW_JSON`].
pub(crate) const POE2_TREE_SHEETS: &[&str] = &[
    "background-witch.webp",
    "background.webp",
    "frame.webp",
    "group-background.webp",
    "mastery-effect-active.webp",
    "skills.webp",
];

/// The `PoE 2` `0_5` tree texture arrays of [`POE2_RAW_JSON`] that the export reads. It skips
/// `skills-disabled`, so the fixture does not write it.
pub(crate) const POE2_TREE_ARRAYS: &[&str] = &[
    "skills_4_4_RGBA.dds.zst",
    "group-background_4_4_RGBA.dds.zst",
    "ascendancy-background_4_4_RGBA.dds.zst",
    "mastery-active-effect_4_4_RGBA.dds.zst",
    "jewel-sockets_4_4_RGBA.dds.zst",
    "oils_4_4_RGBA.dds.zst",
    "legion_4_4_RGBA.dds.zst",
];

/// The colors of the two slices of each `0_5` tree texture array.
pub(crate) const POE2_ARRAY_COLORS: [[u8; 4]; 2] = [[200, 100, 50, 255], [10, 20, 30, 255]];

pub(crate) fn sample_img_2x2() -> RgbaImage {
    RgbaImage {
        width: 2,
        height: 2,
        pixels: [255, 128, 0, 255].repeat(4),
    }
}

pub(crate) fn solid_img(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
    RgbaImage {
        width,
        height,
        pixels: rgba.repeat((width * height) as usize),
    }
}

/// A `4x4` image with a different opaque color in each pixel.
pub(crate) fn gradient_img_4x4() -> RgbaImage {
    let pixels = (0..16u8)
        .flat_map(|idx| [idx * 16, 255 - idx * 8, 40 + idx, 255])
        .collect();
    RgbaImage {
        width: 4,
        height: 4,
        pixels,
    }
}

pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, bytes).map_err(|e| e.to_string())
}

/// Writes `image` as a lossless `WebP` file.
pub(crate) fn write_webp(path: &Path, image: &RgbaImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = File::create(path).map_err(|e| e.to_string())?;
    WebPEncoder::new(BufWriter::new(file))
        .encode(&image.pixels, image.width, image.height, ColorType::Rgba8)
        .map_err(|e| e.to_string())
}

/// The raw `PoE 1` assets: `3_29` and `3_30` with the sprites of [`POE1_TREE_JSON`] and one
/// `skills-3.png` sprite in each of [`POE1_OTHER_TREE_CATEGORIES`].
pub(crate) fn poe1_raw_json() -> String {
    let others: Vec<String> = POE1_OTHER_TREE_CATEGORIES
        .iter()
        .map(|category| {
            format!(
                r#""{category}": {{ "filename": "skills-3.png",
                   "coords": {{ "{category}": {{ "x": 0, "y": 0, "w": 1, "h": 1 }} }} }}"#
            )
        })
        .collect();
    let tree = POE1_TREE_JSON.replacen(
        r#""sprites": {"#,
        &format!(r#""sprites": {{ {},"#, others.join(",")),
        1,
    );
    format!(
        r#"{{
  "game": "poe1",
  "upstream_commit": "pin1",
  "trees": {{ "3_29": {tree}, "3_30": {tree} }},
  "legion_sprites": {{
    "treeAssets": [{{
      "filename": "legion-art.png",
      "coords": {{ "AbyssOrbit1": {{ "x": 0, "y": 0, "w": 2, "h": 2 }} }}
    }}]
  }}
}}"#
    )
}

/// The `skills-3.png` sheet of `PoE 1` tree `3_29`. The `3_30` sheet is [`sample_img_2x2`].
pub(crate) fn poe1_3_29_skills() -> RgbaImage {
    solid_img(2, 2, [5, 6, 7, 255])
}

/// The conquerors of the `PoE 1` timeless jewel ring art, `PassiveSkillScreen<name>JewelCircle<n>`.
pub(crate) const POE1_RING_CONQUERORS: [&str; 6] = [
    "EternalEmpire",
    "Kalguuran",
    "Karui",
    "Maraketh",
    "Templar",
    "Vaal",
];

/// The color of the `PoE 1` ring art of `conqueror`, ring `ring`.
pub(crate) fn poe1_ring_img(conqueror: usize, ring: u8) -> RgbaImage {
    let red = u8::try_from(conqueror * 10).unwrap_or(u8::MAX);
    solid_img(2, 2, [red, ring, 0, 255])
}

/// Writes a `PoE 1` source tree and returns its export config. The sprite sheet lists reference
/// `jewel-3.png`, which only plain `3_29` has at the expected `2x2` size.
pub(crate) fn write_poe1_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let src = root.join("poe1_src");
    let img_2x2 = sample_img_2x2();
    write_png(&src.join("TreeData/3_30/skills-3.png"), &img_2x2)?;
    write_png(&src.join("TreeData/3_29/skills-3.png"), &poe1_3_29_skills())?;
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
    for (idx, conqueror) in POE1_RING_CONQUERORS.iter().enumerate() {
        for ring in 1..=2 {
            let file = format!("TreeData/PassiveSkillScreen{conqueror}JewelCircle{ring}.png");
            write_png(&src.join(file), &poe1_ring_img(idx, ring))?;
        }
    }
    // Upstream does not draw the plain circle; the export leaves it out.
    write_png(
        &src.join("TreeData/PassiveSkillScreenJewelCircle1.png"),
        &img_2x2,
    )?;
    write_png(&src.join("Assets/icon_helmet.png"), &img_2x2)?;
    write_png(
        &src.join("Assets/monstercategory/categorybeasts.png"),
        &img_2x2,
    )?;
    write_file(&src.join("Assets/ascendants/slayer.jpeg"), b"fakejpg")?;
    let raw_json = root.join("raw_poe1.json");
    write_file(&raw_json, poe1_raw_json().as_bytes())?;
    Ok(ExportAssetsConfig {
        game: Game::Poe1,
        pob_src: src,
        raw_json,
        out_dir: root.join("out/assets/poe1"),
    })
}

/// Writes a `PoE 2` source tree with `4x4` `1_0` tree sheets, two-slice `4x4` `0_5` tree arrays,
/// and one-slice `4x4` atlases, and returns its export config.
pub(crate) fn write_poe2_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let src = root.join("poe2_src");
    for sheet in POE2_TREE_SHEETS {
        write_webp(&src.join("TreeData/1_0").join(sheet), &gradient_img_4x4())?;
    }
    for array in POE2_TREE_ARRAYS {
        let array_bytes = multi_slice_rgba_zst(4, 4, &POE2_ARRAY_COLORS);
        write_file(&src.join("TreeData/0_5").join(array), &array_bytes)?;
    }
    let dds_zst_4x4 = poe2_atlas_4x4();
    for atlas in [
        "Data/Skills/gem-icons_4_4_RGBA.dds.zst",
        "Data/Skills/gem-backgrounds_4_4_RGBA.dds.zst",
        "Assets/monster-categories_4_4_RGBA.dds.zst",
    ] {
        write_file(&src.join(atlas), &dds_zst_4x4)?;
    }
    for version in ["0_5", "1_0"] {
        write_png(
            &src.join("TreeData")
                .join(version)
                .join("Character_orbit_normal0.png"),
            &sample_img_2x2(),
        )?;
    }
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

/// A `.dds.zst` texture array of one solid `width` by `height` slice for each color.
pub(crate) fn multi_slice_rgba_zst(width: u32, height: u32, colors: &[[u8; 4]]) -> Vec<u8> {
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

pub(crate) fn poe2_atlas_4x4() -> Vec<u8> {
    let rgba_4x4 = [20u8, 200, 40, 255].repeat(16);
    wrap_zstd_raw(&build_dx10_dds(4, 4, 1, 28, 1, &rgba_4x4))
}

/// Returns `config` with its intermediate JSON replaced by `raw_text` in a new file.
pub(crate) fn with_raw_json(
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

pub(crate) fn exported_hash(out: &Path) -> Result<String, String> {
    GameAssetManifest::from_path(&out.join("manifest.json"))?
        .export_hash
        .ok_or_else(|| "manifest has no export_hash".to_owned())
}

/// The sprite `key` of `category` of tree `version`.
pub(crate) fn tree_rect<'a>(
    manifest: &'a GameAssetManifest,
    version: &str,
    category: &str,
    key: &str,
) -> Result<&'a SpriteRect, String> {
    manifest
        .trees
        .get(version)
        .and_then(|art| art.sprites.get(category))
        .and_then(|sprites| sprites.get(key))
        .ok_or_else(|| format!("missing {version} {category}/{key}"))
}
