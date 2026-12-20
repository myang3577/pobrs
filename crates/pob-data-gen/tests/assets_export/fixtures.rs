//! Synthetic frozen asset folders, GGG tree exports, and game installs for asset export tests.

mod game_install;
mod poe1_install;
mod poe2_install;
mod tree_art;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use image_webp::{ColorType, WebPEncoder};
use pob_core::Game;
use pob_data_gen::assets::dds::{RgbaImage, write_png};
use pob_data_gen::assets::{
    ExportAssetsConfig, ExtraTreeImage, GameAssetManifest, SpriteRect, TreeSprites, TreeVersionArt,
};

use crate::support::read_png_rgba;

pub(crate) use self::poe1_install::write_poe1_install;
pub(crate) use self::poe2_install::{GEM_COLOR, Poe2GameFiles, solid_dds, write_poe2_install};
pub(crate) use self::tree_art::{
    POE1_ATLAS_CATEGORIES, POE1_OTHER_TREE_CATEGORIES, POE2_TREE_SHEETS, poe1_atlas_export_json,
    poe1_export_json, poe2_sheet_json, write_poe1_atlas_art, write_poe1_tree_art,
    write_poe2_tree_art,
};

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

/// Writes `manifest` as pretty JSON to `<dir>/manifest.json`.
pub(crate) fn write_manifest(dir: &Path, manifest: &GameAssetManifest) -> Result<(), String> {
    let json = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    write_file(&dir.join("manifest.json"), format!("{json}\n").as_bytes())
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

/// The `skills-3.png` sheet of frozen `PoE 1` tree `3_29`. The `3_30` sheet is [`sample_img_2x2`].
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

fn rect(sheet: &str, w: u32, h: u32) -> SpriteRect {
    SpriteRect {
        sheet: sheet.to_owned(),
        x: 0,
        y: 0,
        w,
        h,
        orig_w: None,
        orig_h: None,
    }
}

/// Builds the frozen `PoE 1` `3_29` tree art (sheets plus legion sprite).
fn frozen_poe1_3_29_art() -> TreeVersionArt {
    let mut sprites = TreeSprites::new();
    for &category in POE1_OTHER_TREE_CATEGORIES {
        sprites.insert(
            category.to_owned(),
            BTreeMap::from([(category.to_owned(), rect("tree/3_29/skills-3.png", 1, 1))]),
        );
    }
    sprites.insert(
        "normalActive".to_owned(),
        BTreeMap::from([("Art/a.png".to_owned(), rect("tree/3_29/skills-3.png", 2, 2))]),
    );
    sprites.insert(
        "jewel".to_owned(),
        BTreeMap::from([("JewelBlue".to_owned(), rect("tree/3_29/jewel-3.png", 2, 2))]),
    );
    sprites.insert(
        "legion".to_owned(),
        BTreeMap::from([(
            "AbyssOrbit1".to_owned(),
            rect("tree/legion/legion-art.png", 2, 2),
        )]),
    );
    TreeVersionArt {
        sprites,
        extra_images: vec![ExtraTreeImage {
            x: 1.0,
            y: 2.0,
            image: "Art/Str.png".to_owned(),
        }],
        images: BTreeMap::new(),
        connection_art: BTreeMap::new(),
    }
}

/// Writes a synthetic frozen `PoE 1` assets folder (`3_29` frozen, legion art, oils, portraits,
/// conqueror rings, and non-game UI icons), a GGG export for `3_30`, and a synthetic game install.
pub(crate) fn write_poe1_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let frozen_dir = root.join("poe1_frozen");
    let img_2x2 = sample_img_2x2();
    write_png(
        &frozen_dir.join("tree/3_29/skills-3.png"),
        &poe1_3_29_skills(),
    )?;
    write_png(&frozen_dir.join("tree/3_29/jewel-3.png"), &img_2x2)?;
    write_png(&frozen_dir.join("tree/legion/legion-art.png"), &img_2x2)?;
    write_png(&frozen_dir.join("ui/oils/GoldenOil.png"), &img_2x2)?;
    write_png(&frozen_dir.join("ui/tree/BackgroundStr.png"), &img_2x2)?;
    write_png(&frozen_dir.join("ui/icon_helmet.png"), &img_2x2)?;
    // Stale frozen copy of a game UI image: the export replaces it from the game install.
    write_png(&frozen_dir.join("ui/crusadericon.png"), &img_2x2)?;
    write_png(
        &frozen_dir.join("ui/monstercategory/categorybeasts.png"),
        &img_2x2,
    )?;
    write_file(&frozen_dir.join("ascendants/slayer.jpeg"), b"fakejpg")?;

    let mut ui_icons = BTreeMap::from([
        ("GoldenOil".to_owned(), "ui/oils/GoldenOil.png".to_owned()),
        (
            "BackgroundStr".to_owned(),
            "ui/tree/BackgroundStr.png".to_owned(),
        ),
        ("icon_helmet".to_owned(), "ui/icon_helmet.png".to_owned()),
        ("crusadericon".to_owned(), "ui/crusadericon.png".to_owned()),
        (
            "monstercategory/categorybeasts".to_owned(),
            "ui/monstercategory/categorybeasts.png".to_owned(),
        ),
    ]);
    for (idx, conqueror) in POE1_RING_CONQUERORS.iter().enumerate() {
        for ring in 1..=2 {
            let stem = format!("PassiveSkillScreen{conqueror}JewelCircle{ring}");
            let rel = format!("ui/tree/{stem}.png");
            write_png(&frozen_dir.join(&rel), &poe1_ring_img(idx, ring))?;
            ui_icons.insert(stem, rel);
        }
    }

    let frozen_manifest = GameAssetManifest {
        game: Game::Poe1,
        upstream_commit: "old_pin1".to_owned(),
        trees: BTreeMap::from([("3_29".to_owned(), frozen_poe1_3_29_art())]),
        atlas_trees: BTreeMap::new(),
        ui_icons,
        ascendancy_portraits: BTreeMap::from([(
            "slayer".to_owned(),
            "ascendants/slayer.jpeg".to_owned(),
        )]),
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
        skill_icons: BTreeMap::new(),
        export_hash: None,
    };
    write_manifest(&frozen_dir, &frozen_manifest)?;

    let ggg_export = root.join("poe1_tree_art/3_30");
    write_poe1_tree_art(&ggg_export, &img_2x2)?;
    let atlas_export = root.join("poe1_atlas_art/3_30");
    write_poe1_atlas_art(&atlas_export, &img_2x2)?;

    Ok(ExportAssetsConfig {
        game: Game::Poe1,
        upstream_commit: "pin1".to_owned(),
        tree_versions: vec!["3_29".to_owned(), "3_30".to_owned()],
        atlas_tree_versions: vec!["3_30".to_owned()],
        data_src: root.join("data-src"),
        frozen_dir,
        install: write_poe1_install(&root.join("poe1_install"))?,
        skill_icons: None,
        tree_art: BTreeMap::from([("3_30".to_owned(), ggg_export)]),
        atlas_tree_art: BTreeMap::from([("3_30".to_owned(), atlas_export)]),
        out_dir: root.join("out/assets/poe1"),
    })
}

/// The `PoE 2` pre-1.0 sprite categories in the frozen `0_5` fixture.
const POE2_FROZEN_CATEGORIES: &[(&str, &str, &str)] = &[
    (
        "ascendancyBackground",
        "ClassesDeadeye",
        "tree/arrays/ascendancy-background_4_4.png",
    ),
    ("frame", "PSSkillFrame", "tree/arrays/frame_4_4.png"),
    (
        "frameDisabled",
        "PSSkillFrame",
        "tree/arrays/frame_4_4-disabled.png",
    ),
    (
        "groupBackground",
        "PSGroupBackground1",
        "tree/arrays/group-background_4_4.png",
    ),
    ("jewelSockets", "Ruby", "tree/arrays/jewel-sockets_4_4.png"),
    ("legion", "AbyssRing", "tree/arrays/legion_4_4.png"),
    (
        "masteryActiveEffect",
        "Art/effect",
        "tree/arrays/mastery-active-effect_4_4.png",
    ),
    ("oils", "Fear", "tree/arrays/oils_4_4.png"),
    ("skills", "Art/a.dds", "tree/arrays/skills_4_4.png"),
    (
        "skillsDisabled",
        "Art/a.dds",
        "tree/arrays/skills_4_4-disabled.png",
    ),
];

/// Writes a synthetic frozen `PoE 2` assets folder (`0_5` frozen tree and non-game UI icons),
/// `data-src/poe2/tree/` connector art, a GGG export of `1_0`, raw `skill-icons.json`, and the
/// synthetic game install.
pub(crate) fn write_poe2_fixture(root: &Path) -> Result<ExportAssetsConfig, String> {
    let data_src = root.join("data-src");
    let frozen_dir = root.join("poe2_frozen");
    let tree_art_dir = root.join("poe2_tree_art/1_0");
    write_poe2_tree_art(&tree_art_dir)?;

    let mut sprites_0_5 = TreeSprites::new();
    for &(category, name, sheet) in POE2_FROZEN_CATEGORIES {
        write_png(&frozen_dir.join(sheet), &sample_img_2x2())?;
        sprites_0_5.insert(
            category.to_owned(),
            BTreeMap::from([(name.to_owned(), rect(sheet, 2, 2))]),
        );
    }
    let orbit_rel = "tree/0_5/orbits/Character_orbit_normal0.png";
    write_png(&frozen_dir.join(orbit_rel), &sample_img_2x2())?;
    write_png(&frozen_dir.join("ui/icon_helmet.png"), &sample_img_2x2())?;
    // Stale frozen copies of game-sourced UI images: the export replaces them from the install.
    write_png(&frozen_dir.join("ui/vaalitemicon.png"), &sample_img_2x2())?;
    write_png(
        &frozen_dir.join("ui/monstercategory/stale_cat.png"),
        &sample_img_2x2(),
    )?;

    write_file(
        &data_src.join("poe2/tree/connectors.toml"),
        b"[connection_art]\nascendancy = \"CharacterAscendancy\"\ndefault = \"Character\"\n\n[orbits]\nCharacterOrbit0Normal = \"Character_orbit_normal0.png\"\n",
    )?;
    write_png(
        &data_src.join("poe2/tree/orbits/Character_orbit_normal0.png"),
        &sample_img_2x2(),
    )?;

    let orbit_images = BTreeMap::from([("CharacterOrbit0Normal".to_owned(), orbit_rel.to_owned())]);
    let connection_art = BTreeMap::from([
        ("ascendancy".to_owned(), "CharacterAscendancy".to_owned()),
        ("default".to_owned(), "Character".to_owned()),
    ]);
    let frozen_manifest = GameAssetManifest {
        game: Game::Poe2,
        upstream_commit: "old_pin2".to_owned(),
        trees: BTreeMap::from([(
            "0_5".to_owned(),
            TreeVersionArt {
                sprites: sprites_0_5,
                extra_images: Vec::new(),
                images: orbit_images,
                connection_art,
            },
        )]),
        atlas_trees: BTreeMap::new(),
        ui_icons: BTreeMap::from([
            ("icon_helmet".to_owned(), "ui/icon_helmet.png".to_owned()),
            ("vaalitemicon".to_owned(), "ui/vaalitemicon.png".to_owned()),
            (
                "monstercategory/stale_cat".to_owned(),
                "ui/monstercategory/stale_cat.png".to_owned(),
            ),
        ]),
        ascendancy_portraits: BTreeMap::new(),
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
        // Stale frozen skill icon entry: the export reads raw skill icons from `skill_icons`,
        // never from the frozen manifest.
        skill_icons: BTreeMap::from([("StaleFrozenSkill".to_owned(), "Art/gem.dds".to_owned())]),
        export_hash: None,
    };
    write_manifest(&frozen_dir, &frozen_manifest)?;

    let skill_icons_path = root.join("poe2_skill_icons.json");
    let raw_skill_icons = BTreeMap::from([
        ("ArcPlayer".to_owned(), "art/GEM.dds".to_owned()),
        ("FireballPlayer".to_owned(), "Art/gem.dds".to_owned()),
        // Matches the unshown `[DNT] Test` ActiveSkills row (`Art/test.dds`), which `gem_icons`
        // omits; `resolve_skill_icons` skips it rather than failing.
        ("HiddenSpectre".to_owned(), "Art/test.dds".to_owned()),
    ]);
    let raw_json = serde_json::to_string_pretty(&raw_skill_icons).map_err(|e| e.to_string())?;
    write_file(&skill_icons_path, format!("{raw_json}\n").as_bytes())?;

    let install = write_poe2_install(&root.join("poe2_install"), &Poe2GameFiles::sample())?;
    Ok(ExportAssetsConfig {
        game: Game::Poe2,
        upstream_commit: "pin2".to_owned(),
        tree_versions: vec!["0_5".to_owned(), "1_0".to_owned()],
        atlas_tree_versions: Vec::new(),
        data_src,
        frozen_dir,
        install,
        skill_icons: Some(skill_icons_path),
        tree_art: BTreeMap::from([("1_0".to_owned(), tree_art_dir)]),
        atlas_tree_art: BTreeMap::new(),
        out_dir: root.join("out/assets/poe2"),
    })
}

/// Checks the UI images of an export of a fixture: `ui/<from_game>.png` is the `1 1 2 2` rectangle
/// of the `4x4` UI texture, whose pixel `i` is `[i, 2i, 3i, 255]`, and the export preserves the
/// frozen `ui/icon_helmet.png` (the game has no slot icons). `ui_icons` names both and `header`.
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
