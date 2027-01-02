//! The item art export from a synthetic game install.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use image_webp::WebPDecoder;
use pob_core::Game;
use pob_data_gen::assets::export_assets;
use pob_data_gen::assets::game_files::GameInstall;
use pob_data_gen::item_art::{ItemArtConfig, ItemArtManifest, ItemCells, export_item_art};
use pob_game_files::testing::{Layout, datc64, write_install};
use pob_game_files::{ColumnType, DatColumn, SpecSchema, Value};

use crate::fixtures::{write_file, write_poe1_fixture};
use crate::support::{build_dx10_dds, fresh_temp_dir};

const CLIENT_BUILD: u32 = 333_804;
const RED: [u8; 4] = [220, 20, 20, 255];
const BLUE: [u8; 4] = [20, 20, 220, 255];
const GREEN: [u8; 4] = [20, 220, 20, 255];
const CLEAR: [u8; 4] = [0; 4];

fn column(name: &str, ty: ColumnType) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list: false,
    }
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

/// A `4x4` `RGBA8` `DDS` file of one color.
fn solid_dds(rgba: [u8; 4]) -> Vec<u8> {
    build_dx10_dds(4, 4, 1, 28, 1, &rgba.repeat(16))
}

/// The tables of a `PoE 1` install: three bases share the ring art (one names it in lower case), a
/// unique has a base art and an alternate art, a unique has a row for each of two variants (and a
/// second row of the first variant), and one base and one unique name art that the install does
/// not hold. The art of a map is a clear symbol over the map of the last version of the Atlas.
type TableFiles = Vec<(String, Vec<u8>)>;

/// The ID and the art of each visual identity.
const VISUALS: [(&str, &str); 8] = [
    ("Ring", "Art/2DItems/Rings/IronRing.dds"),
    ("Bramble", "Art/2DItems/Armours/Uniques/Bramblejack.dds"),
    ("Gone", "Art/2DItems/Gone.dds"),
    ("None", ""),
    ("RingLower", "art/2ditems/rings/ironring.dds"),
    ("SpectrumRuby", "Art/2DItems/Jewels/GrandSpectrumRuby.dds"),
    (
        "SpectrumEmerald",
        "Art/2DItems/Jewels/GrandSpectrumEmerald.dds",
    ),
    ("Map", "Art/2DItems/Maps/Atlas2Maps/New/Symbol.dds"),
];

/// The schema and the `.datc64` tables of the synthetic `PoE 1` install.
fn tables() -> Result<(SpecSchema, TableFiles), String> {
    let visuals = [
        column("Id", ColumnType::String),
        column("DDSFile", ColumnType::String),
    ];
    let bases = [
        column("Id", ColumnType::String),
        column("Name", ColumnType::String),
        column("ItemVisualIdentityKey", ColumnType::Key),
        column("Width", ColumnType::Int),
        column("Height", ColumnType::Int),
    ];
    let words = [
        column("Wordlist", ColumnType::Int),
        column("Text", ColumnType::String),
    ];
    let layout = [
        column("WordsKey", ColumnType::Key),
        column("ItemVisualIdentity", ColumnType::Key),
        column("IsAlternateArt", ColumnType::Bool),
    ];
    let series = [column("BaseIcon_DDSFile", ColumnType::String)];
    let series_rows = ["Base1", "Base2"]
        .map(|map| vec![text(&format!("Art/2DItems/Maps/Atlas2Maps/New/{map}.dds"))]);
    let visual_rows = VISUALS.map(|(id, file)| vec![text(id), text(file)]);
    let base_rows = [
        ("Metadata/Items/Rings/Ring1", "Iron Ring", Some(0)),
        ("Metadata/Items/Rings/Ring1Copy", "Iron Ring", Some(0)),
        ("Metadata/Items/Rings/Hidden", "", Some(0)),
        ("Metadata/Items/Gone", "Gone", Some(2)),
        ("Metadata/Items/NoArt", "No Art", Some(3)),
        ("Metadata/Items/NoVisual", "No Visual", None),
        ("Metadata/Items/Rings/RingLower", "Iron Ring", Some(4)),
        ("Metadata/Items/Maps/Map1", "Map (Tier 1)", Some(7)),
    ]
    .map(|(id, name, key)| {
        let width = if id.ends_with("Copy") { 2 } else { 1 };
        vec![
            text(id),
            text(name),
            Value::Key(key),
            Value::Int(width),
            Value::Int(1),
        ]
    });
    let word_rows = ["Bramblejack", "Gone Unique", "Grand Spectrum"]
        .map(|word| vec![Value::Int(6), text(word)]);
    let layout_rows = [
        (0, 1, false),
        (0, 0, true),
        (1, 2, false),
        (2, 5, false),
        (2, 6, false),
        (2, 5, false),
    ]
    .map(|(word, visual, alt)| {
        vec![
            Value::Key(Some(word)),
            Value::Key(Some(visual)),
            Value::Bool(alt),
        ]
    });
    let schema = SpecSchema::from_tables(&[
        ("ItemVisualIdentity", &visuals),
        ("BaseItemTypes", &bases),
        ("Words", &words),
        ("UniqueStashLayout", &layout),
        ("MapSeries", &series),
    ]);
    Ok((
        schema,
        vec![
            (
                "Data/ItemVisualIdentity.datc64".to_owned(),
                datc64(&visuals, &visual_rows)?,
            ),
            (
                "Data/BaseItemTypes.datc64".to_owned(),
                datc64(&bases, &base_rows)?,
            ),
            ("Data/Words.datc64".to_owned(), datc64(&words, &word_rows)?),
            (
                "Data/UniqueStashLayout.datc64".to_owned(),
                datc64(&layout, &layout_rows)?,
            ),
            (
                "Data/MapSeries.datc64".to_owned(),
                datc64(&series, &series_rows)?,
            ),
        ],
    ))
}

/// Writes a `PoE 1` install with its client app, and returns the export config and the total
/// uncompressed byte length of its data bundle. `Bramblejack.dds` is placed last so tests can
/// zero out its final bundle block without touching tables or other art.
fn write_poe1_install(root: &Path, layout: Layout) -> Result<(ItemArtConfig, usize), String> {
    let (schema, tables) = tables()?;
    let mut files: Vec<(&str, Vec<u8>)> = tables
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.clone()))
        .collect();
    // The ring art is a link to the file that holds the image.
    files.extend([
        (
            "Art/2DItems/Rings/IronRing.dds",
            b"*Art/2DItems/Rings/IronRingArt.dds".to_vec(),
        ),
        ("Art/2DItems/Rings/IronRingArt.dds", solid_dds(RED)),
        ("Art/2DItems/Jewels/GrandSpectrumRuby.dds", solid_dds(RED)),
        (
            "Art/2DItems/Maps/Atlas2Maps/New/Symbol.dds",
            solid_dds(CLEAR),
        ),
        (
            "Art/2DItems/Maps/Atlas2Maps/New/Base2.dds",
            solid_dds(GREEN),
        ),
        (
            "Art/2DItems/Jewels/GrandSpectrumEmerald.dds",
            solid_dds(GREEN),
        ),
        (
            "Art/2DItems/Armours/Uniques/Bramblejack.dds",
            solid_dds(BLUE),
        ),
    ]);
    let data_len: usize = files.iter().map(|(_, bytes)| bytes.len()).sum();
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (*path, &bytes[..]))
        .collect();
    let install = root.join("install");
    fs::create_dir_all(&install).map_err(|err| err.to_string())?;
    write_install(&install, layout, &files).map_err(|err| err.to_string())?;
    write_file(
        &install.join("Path of Exile.app/Contents/Info.plist"),
        format!("<dict><key>CFBundleVersion</key><string>{CLIENT_BUILD}</string></dict>")
            .as_bytes(),
    )?;
    let install_path = match layout {
        Layout::Folder => install,
        Layout::GgpkV3 | Layout::GgpkV4 => install.join("Content.ggpk"),
    };
    Ok((
        ItemArtConfig {
            game: Game::Poe1,
            install: GameInstall::with_schema(install_path, CLIENT_BUILD, schema),
            out_dir: root.join("out/assets/poe1/items"),
        },
        data_len,
    ))
}

const fn cells(width: u8, height: u8) -> ItemCells {
    ItemCells { width, height }
}

fn decode_webp(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut decoder = WebPDecoder::new(BufReader::new(file)).map_err(|err| err.to_string())?;
    let (width, height) = decoder.dimensions();
    let mut pixels = vec![0; decoder.output_buffer_size().ok_or("no size")?];
    decoder
        .read_image(&mut pixels)
        .map_err(|err| err.to_string())?;
    Ok((width, height, pixels))
}

/// Whether every pixel is within a lossy encoding error of `rgba`.
fn near(pixels: &[u8], channels: usize, rgba: [u8; 4]) -> bool {
    pixels
        .chunks(channels)
        .all(|pixel| pixel.iter().zip(rgba).all(|(a, b)| a.abs_diff(b) <= 24))
}

#[test]
fn exports_base_and_unique_art() -> Result<(), String> {
    let root = fresh_temp_dir("item-art")?;
    let (config, _) = write_poe1_install(&root, Layout::GgpkV3)?;
    let summary = export_item_art(&config)?;
    assert_eq!(
        (
            summary.base_count,
            summary.unique_count,
            summary.image_count
        ),
        (4, 2, 5)
    );
    assert_eq!(summary.multi_art_uniques, ["Grand Spectrum"]);
    assert_eq!(summary.missing, ["Art/2DItems/Gone.dds"]);
    assert_eq!(summary.not_downloaded, Vec::<String>::new());

    let manifest = ItemArtManifest::from_path(&config.out_dir.join("manifest.json"))?;
    let ring = "items/Rings/IronRing.webp".to_owned();
    let bramblejack = "items/Armours/Uniques/Bramblejack.webp".to_owned();
    let ruby = "items/Jewels/GrandSpectrumRuby.webp".to_owned();
    let emerald = "items/Jewels/GrandSpectrumEmerald.webp".to_owned();
    let map = "items/Maps/Atlas2Maps/New/Symbol.webp".to_owned();
    assert_eq!(
        manifest,
        ItemArtManifest {
            game: Game::Poe1,
            client_build: CLIENT_BUILD,
            bases: BTreeMap::from([
                ("Metadata/Items/Rings/Ring1".to_owned(), ring.clone()),
                ("Metadata/Items/Rings/Ring1Copy".to_owned(), ring.clone()),
                ("Metadata/Items/Rings/RingLower".to_owned(), ring.clone()),
                ("Metadata/Items/Maps/Map1".to_owned(), map.clone()),
            ]),
            cells: BTreeMap::from([
                ("Metadata/Items/Rings/Ring1".to_owned(), cells(1, 1)),
                ("Metadata/Items/Rings/Ring1Copy".to_owned(), cells(2, 1)),
                ("Metadata/Items/Rings/RingLower".to_owned(), cells(1, 1)),
                ("Metadata/Items/Maps/Map1".to_owned(), cells(1, 1)),
            ]),
            uniques: BTreeMap::from([
                ("Bramblejack".to_owned(), vec![bramblejack.clone()]),
                (
                    "Grand Spectrum".to_owned(),
                    vec![ruby.clone(), emerald.clone()]
                ),
            ]),
        }
    );
    let assets = config.out_dir.parent().ok_or("no assets folder")?;
    for (file, rgba) in [
        (ring, RED),
        (bramblejack, BLUE),
        (ruby, RED),
        (emerald, GREEN),
        (map, GREEN),
    ] {
        let (width, height, pixels) = decode_webp(&assets.join(&file))?;
        let channels = pixels.len() / 16;
        assert_eq!((width, height), (4, 4), "{file}");
        assert!(near(&pixels, channels, rgba), "{file}: {pixels:?}");
    }
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn client_build_must_match_the_pin() -> Result<(), String> {
    let root = fresh_temp_dir("item-art-build")?;
    let (mut config, _) = write_poe1_install(&root, Layout::GgpkV3)?;
    config.install.client_build = CLIENT_BUILD + 1;
    let err = export_item_art(&config).err().unwrap_or_default();
    assert!(err.contains("build 333804"), "{err}");
    assert!(!config.out_dir.exists());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn skips_not_downloaded_art_and_records_it() -> Result<(), String> {
    let root = fresh_temp_dir("item-art-not-downloaded")?;
    let (config, data_len) = write_poe1_install(&root, Layout::Folder)?;
    let bundle_path = config
        .install
        .install
        .join("Bundles2/Folders/Data.bundle.bin");
    let mut bundle = fs::read(&bundle_path).map_err(|err| err.to_string())?;
    // Stored blocks in `write_install` are 64 bytes plus a 2-byte header.
    let last_block_len = ((data_len - 1) % 64) + 1 + 2;
    let start = bundle.len() - last_block_len;
    bundle[start..].fill(0);
    fs::write(&bundle_path, bundle).map_err(|err| err.to_string())?;

    let summary = export_item_art(&config)?;
    assert_eq!(
        (
            summary.base_count,
            summary.unique_count,
            summary.image_count
        ),
        (4, 1, 4)
    );
    assert_eq!(summary.missing, ["Art/2DItems/Gone.dds"]);
    assert_eq!(
        summary.not_downloaded,
        ["Art/2DItems/Armours/Uniques/Bramblejack.dds"]
    );

    let manifest = ItemArtManifest::from_path(&config.out_dir.join("manifest.json"))?;
    assert!(!manifest.uniques.contains_key("Bramblejack"));
    assert!(manifest.uniques.contains_key("Grand Spectrum"));
    assert_eq!(manifest.bases.len(), 4);
    assert!(
        !config
            .out_dir
            .join("Armours/Uniques/Bramblejack.webp")
            .exists()
    );
    assert!(config.out_dir.join("Rings/IronRing.webp").is_file());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn not_downloaded_table_still_fails() -> Result<(), String> {
    let root = fresh_temp_dir("item-art-table-not-downloaded")?;
    let (config, _) = write_poe1_install(&root, Layout::Folder)?;
    let bundle_path = config
        .install
        .install
        .join("Bundles2/Folders/Data.bundle.bin");
    let len = fs::metadata(&bundle_path)
        .map_err(|err| err.to_string())?
        .len();
    let zeros = vec![0u8; usize::try_from(len).map_err(|err| err.to_string())?];
    fs::write(&bundle_path, zeros).map_err(|err| err.to_string())?;

    let err = export_item_art(&config).err().unwrap_or_default();
    assert!(err.contains("has not finished its update"), "{err}");
    assert!(!config.out_dir.exists());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn asset_export_keeps_the_item_art() -> Result<(), String> {
    let root = fresh_temp_dir("item-art-kept")?;
    let config = write_poe1_fixture(&root)?;
    write_file(&config.out_dir.join("items/manifest.json"), b"{}")?;
    write_file(&config.out_dir.join("items/Rings/IronRing.webp"), b"webp")?;
    export_assets(&config)?;
    assert_eq!(
        fs::read(config.out_dir.join("items/Rings/IronRing.webp")).map_err(|e| e.to_string())?,
        b"webp"
    );
    assert!(config.out_dir.join("items/manifest.json").is_file());
    assert!(config.out_dir.join("manifest.json").is_file());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
