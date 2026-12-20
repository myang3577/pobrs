//! Synthetic upstream source trees and intermediate JSON for the asset export tests.

mod game_install;
mod poe1_install;
mod poe1_raw;
mod poe2_install;
mod tree_art;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image_webp::{ColorType, WebPEncoder};
use pob_core::Game;
use pob_data_gen::assets::dds::{RgbaImage, write_png};
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, SpriteRect};

use crate::support::{build_dx10_dds, read_png_rgba, wrap_zstd_raw};

pub(crate) use self::poe1_install::write_poe1_install;
pub(crate) use self::poe1_raw::poe1_raw_json;
pub(crate) use self::poe2_install::{GEM_COLOR, Poe2GameFiles, solid_dds, write_poe2_install};
pub(crate) use self::tree_art::{
    POE1_OTHER_TREE_CATEGORIES, POE2_TREE_SHEETS, poe1_export_json, poe2_sheet_json,
    write_poe1_tree_art, write_poe2_tree_art,
};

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
      "assets": { "CharacterOrbit0Normal": "Character_orbit_normal0.png" },
      "connection_art": { "ascendancy": "CharacterAscendancy", "default": "Character" }
    }
  },
  "skill_icons": {
    "ArcPlayer": "art/GEM.dds", "FireballPlayer": "Art/gem.dds", "MissingPlayer": "Art/x.dds"
  }
}"#;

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

/// Writes a `PoE 1` source tree and the GGG exports of trees `3_29` and `3_30`, and returns its
/// export config. The trees differ only in their `skills-3.png`.
/// Writes a `PoE 1` source tree with two tree versions: `3_29` takes its sheets from upstream
/// `TreeData/`, and `3_30` from its GGG export.
///
/// The `jewel-3.png` of `3_29` is only in plain `3_28`. Newer `3_31` (wrong size) and
/// `3_31_ruthless` (variant tree) have a sheet of the same name that the export must not take.
pub(crate) fn write_poe1_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let src = root.join("poe1_src");
    let img_2x2 = sample_img_2x2();
    write_png(&src.join("TreeData/3_29/skills-3.png"), &poe1_3_29_skills())?;
    write_png(&src.join("TreeData/3_28/jewel-3.png"), &img_2x2)?;
    write_png(
        &src.join("TreeData/3_31/jewel-3.png"),
        &solid_img(1, 1, [1, 2, 3, 255]),
    )?;
    write_png(
        &src.join("TreeData/3_31_ruthless/jewel-3.png"),
        &solid_img(2, 2, [9, 9, 9, 255]),
    )?;
    let ggg_export = root.join("poe1_tree_art/3_30");
    write_poe1_tree_art(&ggg_export, &img_2x2)?;
    let tree_art = BTreeMap::from([("3_30".to_owned(), ggg_export)]);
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
    // Upstream's copy of a UI image of the game: the export reads the game image instead.
    write_png(&src.join("Assets/crusadericon.png"), &img_2x2)?;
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
        install: write_poe1_install(&root.join("poe1_install"))?,
        tree_art,
        out_dir: root.join("out/assets/poe1"),
    })
}

/// Writes a `PoE 2` source tree with two-slice `4x4` `0_5` tree arrays, a GGG export of `1_0` with
/// `4x4` sheets, and the game install of [`Poe2GameFiles::sample`], and returns its export config.
pub(crate) fn write_poe2_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let src = root.join("poe2_src");
    let tree_art_dir = root.join("poe2_tree_art/1_0");
    write_poe2_tree_art(&tree_art_dir)?;
    for array in POE2_TREE_ARRAYS {
        let array_bytes = multi_slice_rgba_zst(4, 4, &POE2_ARRAY_COLORS);
        write_file(&src.join("TreeData/0_5").join(array), &array_bytes)?;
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
    // Upstream's copy of a UI image of the game: the export reads the game image instead.
    write_png(&src.join("Assets/vaalitemicon.png"), &sample_img_2x2())?;
    let install = write_poe2_install(&root.join("poe2_install"), &Poe2GameFiles::sample())?;
    let raw_json = root.join("raw_poe2.json");
    write_file(&raw_json, POE2_RAW_JSON.as_bytes())?;
    Ok(ExportAssetsConfig {
        game: Game::Poe2,
        pob_src: src,
        raw_json,
        install,
        tree_art: BTreeMap::from([("1_0".to_owned(), tree_art_dir)]),
        out_dir: root.join("out/assets/poe2"),
    })
}

/// Checks the UI images of an export of a fixture: `ui/<from_game>.png` is the `1 1 2 2` rectangle
/// of the `4x4` UI texture, whose pixel `i` is `[i, 2i, 3i, 255]`, and the export keeps upstream's
/// `ui/icon_helmet.png` (the game has no slot icons). `ui_icons` names both and `header`.
pub(crate) fn assert_ui_files(out: &Path, from_game: &str, header: &str) -> Result<(), String> {
    let manifest = GameAssetManifest::from_path(&out.join("manifest.json"))?;
    let image = read_png_rgba(&out.join(format!("ui/{from_game}.png")))?;
    let expected: Vec<u8> = [5u8, 6, 9, 10]
        .iter()
        .flat_map(|&i| [i, 2 * i, 3 * i, 255])
        .collect();
    assert_eq!((image.width, image.height, image.pixels), (2, 2, expected));
    assert_eq!(
        read_png_rgba(&out.join("ui/icon_helmet.png"))?,
        sample_img_2x2()
    );
    for key in [from_game, header, "icon_helmet"] {
        assert_eq!(
            manifest.ui_icons.get(key),
            Some(&format!("ui/{key}.png")),
            "{key}"
        );
    }
    Ok(())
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
