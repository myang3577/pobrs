//! Tests for `.dds.zst` decoding, atlas packing, manifest round-trip, and asset export.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::assets::atlas::{pack_slices_grid, remap_dds_rect};
use pob_data_gen::assets::dds::{
    DxgiFormat, RgbaImage, decode_dds_array, decompress_zst_bytes, downscale_box, write_png,
};
use pob_data_gen::assets::{
    ExportAssetsConfig, ExtraTreeImage, GameAssetManifest, SpriteRect, export_assets,
};

/// Wraps raw bytes in a valid RFC 8878 `zstd` frame using uncompressed raw blocks.
fn wrap_zstd_raw(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 32);
    // Zstandard magic number (0xFD2FB528 LE).
    out.extend_from_slice(&[0x28, 0xB5, 0x2F, 0xFD]);
    // Frame Header Descriptor: Single_Segment_Flag=1 (bit 5),
    // FCS_Field_Size=2 (4-byte u32 content size).
    out.push(0xA0);
    let len_u32 = u32::try_from(payload.len()).unwrap_or(0);
    out.extend_from_slice(&len_u32.to_le_bytes());

    let chunk_max = 65_536usize;
    if payload.is_empty() {
        out.extend_from_slice(&[1, 0, 0]);
        return out;
    }
    let chunks: Vec<&[u8]> = payload.chunks(chunk_max).collect();
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last = u32::from(idx + 1 == chunks.len());
        let size = u32::try_from(chunk.len()).unwrap_or(0);
        let header = (size << 3) | is_last;
        out.push((header & 0xFF) as u8);
        out.push(((header >> 8) & 0xFF) as u8);
        out.push(((header >> 16) & 0xFF) as u8);
        out.extend_from_slice(chunk);
    }
    out
}

/// Builds a valid 148-byte `DX10` `DDS` header followed by caller-supplied slice data.
fn build_dx10_dds(
    width: u32,
    height: u32,
    mipmap_count: u32,
    dxgi_code: u32,
    array_size: u32,
    body: &[u8],
) -> Vec<u8> {
    let mut dds = vec![0u8; 148];
    dds[0..4].copy_from_slice(b"DDS ");
    dds[4..8].copy_from_slice(&124u32.to_le_bytes());
    dds[12..16].copy_from_slice(&height.to_le_bytes());
    dds[16..20].copy_from_slice(&width.to_le_bytes());
    dds[28..32].copy_from_slice(&mipmap_count.to_le_bytes());
    dds[76..80].copy_from_slice(&32u32.to_le_bytes());
    dds[80..84].copy_from_slice(&0x04u32.to_le_bytes());
    dds[84..88].copy_from_slice(b"DX10");
    dds[128..132].copy_from_slice(&dxgi_code.to_le_bytes());
    dds[132..136].copy_from_slice(&3u32.to_le_bytes()); // D3D10_RESOURCE_DIMENSION_TEXTURE2D
    dds[140..144].copy_from_slice(&array_size.to_le_bytes());
    dds.extend_from_slice(body);
    dds
}

fn read_png_rgba(path: &Path) -> Result<RgbaImage, String> {
    let file = File::open(path).map_err(|err| err.to_string())?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().map_err(|err| err.to_string())?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or("missing PNG output size")?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).map_err(|err| err.to_string())?;
    buf.truncate(info.buffer_size());
    Ok(RgbaImage {
        width: info.width,
        height: info.height,
        pixels: buf,
    })
}

fn fresh_temp_dir(label: &str) -> Result<PathBuf, String> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pob-assets-{label}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|err| err.to_string())?;
    }
    fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}

#[test]
fn decodes_bc1_bc7_rgba8_and_bgra8_arrays_with_mipmaps() -> Result<(), String> {
    // 1) BC1 2-slice 4x4 array with 3 mip levels (4x4, 2x2, 1x1 -> 8 + 8 + 8 = 24 bytes/slice).
    // Block 0: pure red (0xF800), Block 1: pure blue (0x001F).
    let bc1_red = [0x00u8, 0xF8, 0x1F, 0x00, 0, 0, 0, 0];
    let bc1_blue = [0x1Fu8, 0x00, 0x00, 0x00, 0, 0, 0, 0];
    let mut bc1_body = Vec::new();
    bc1_body.extend_from_slice(&bc1_red);
    bc1_body.extend_from_slice(&[0u8; 16]); // mip 1 (2x2 -> 8B) + mip 2 (1x1 -> 8B)
    bc1_body.extend_from_slice(&bc1_blue);
    bc1_body.extend_from_slice(&[0u8; 16]);
    let bc1_dds = build_dx10_dds(4, 4, 3, 71, 2, &bc1_body);
    let bc1_zst = wrap_zstd_raw(&bc1_dds);
    let bc1_slices = decode_dds_array(&decompress_zst_bytes(&bc1_zst)?)?;
    assert_eq!(bc1_slices.len(), 2);
    assert_eq!(&bc1_slices[0].pixels[0..4], &[255, 0, 0, 255]);
    assert_eq!(&bc1_slices[1].pixels[0..4], &[0, 0, 255, 255]);

    // 2) BC7 2-slice 4x4 array with 2 mip levels (4x4 -> 16B, 2x2 -> 16B).
    // Mode 6 block (bit 6 = 1 -> byte 0 = 0x40) decodes cleanly for every bit pattern.
    let mut bc7_block_a = [0u8; 16];
    bc7_block_a[0] = 0x40;
    let mut bc7_block_b = [0xFFu8; 16];
    bc7_block_b[0] = 0xC0; // mode 6 with high endpoint bits set
    let mut bc7_body = Vec::new();
    bc7_body.extend_from_slice(&bc7_block_a);
    bc7_body.extend_from_slice(&[0u8; 16]); // mip 1
    bc7_body.extend_from_slice(&bc7_block_b);
    bc7_body.extend_from_slice(&[0u8; 16]); // mip 1
    let bc7_dds = build_dx10_dds(4, 4, 2, 98, 2, &bc7_body);
    let bc7_slices = decode_dds_array(&bc7_dds)?;
    assert_eq!(bc7_slices.len(), 2);
    assert_eq!(bc7_slices[0].pixels.len(), 64);
    assert_ne!(bc7_slices[0].pixels, bc7_slices[1].pixels);

    // 3) RGBA8 2x2 with 2 mip levels (16B + 4B = 20B/slice).
    let mut rgba_body = Vec::new();
    for _ in 0..4 {
        rgba_body.extend_from_slice(&[10, 20, 30, 255]);
    }
    rgba_body.extend_from_slice(&[0, 0, 0, 0]); // mip 1 (1x1)
    for _ in 0..4 {
        rgba_body.extend_from_slice(&[40, 50, 60, 128]);
    }
    rgba_body.extend_from_slice(&[0, 0, 0, 0]);
    let rgba_dds = build_dx10_dds(2, 2, 2, 28, 2, &rgba_body);
    let rgba_slices = decode_dds_array(&rgba_dds)?;
    assert_eq!(&rgba_slices[0].pixels[0..4], &[10, 20, 30, 255]);
    assert_eq!(&rgba_slices[1].pixels[0..4], &[40, 50, 60, 128]);

    // 4) BGRA8 channel swap check.
    let bgra_dds = build_dx10_dds(1, 1, 1, 87, 1, &[12, 34, 56, 200]);
    let bgra_slices = decode_dds_array(&bgra_dds)?;
    assert_eq!(&bgra_slices[0].pixels[0..4], &[56, 34, 12, 200]);
    assert_eq!(DxgiFormat::Bc1.mip_byte_size(64, 64), 2048);
    Ok(())
}

#[test]
fn downscale_and_grid_atlas_packing_remap_coords_accurately() -> Result<(), String> {
    let dir = fresh_temp_dir("pack")?;
    let mut pixels = Vec::with_capacity(8 * 8 * 4);
    for _ in 0..(8 * 8) {
        pixels.extend_from_slice(&[100, 150, 200, 255]);
    }
    let slice_a = RgbaImage {
        width: 8,
        height: 8,
        pixels: pixels.clone(),
    };
    let slice_b = RgbaImage {
        width: 8,
        height: 8,
        pixels: [20, 40, 60, 255].repeat(64),
    };
    let slice_c = RgbaImage {
        width: 8,
        height: 8,
        pixels: [250, 10, 10, 255].repeat(64),
    };

    let down_a = downscale_box(&slice_a, 2);
    assert_eq!((down_a.width, down_a.height), (4, 4));
    assert_eq!(&down_a.pixels[0..4], &[100, 150, 200, 255]);

    // Max sheet dim = 8 -> 2x2 cells of 4x4 per sheet; 3 slices fit on 1 sheet (8x8).
    let packed = pack_slices_grid(
        &[
            down_a,
            downscale_box(&slice_b, 2),
            downscale_box(&slice_c, 2),
        ],
        8,
    )?;
    assert_eq!(packed.sheets.len(), 1);
    assert_eq!((packed.sheets[0].width, packed.sheets[0].height), (8, 8));
    assert_eq!(packed.placements[0].x, 0);
    assert_eq!(packed.placements[0].y, 0);
    assert_eq!(packed.placements[1].x, 4);
    assert_eq!(packed.placements[1].y, 0);
    assert_eq!(packed.placements[2].x, 0);
    assert_eq!(packed.placements[2].y, 4);

    let rect = remap_dds_rect(
        packed.placements[1],
        (8, 8),
        Some([2, 2, 6, 4]),
        2,
        "tree/test.png".to_owned(),
    );
    assert_eq!(
        rect,
        SpriteRect {
            sheet: "tree/test.png".to_owned(),
            x: 5,
            y: 1,
            w: 3,
            h: 2,
            orig_w: Some(6),
            orig_h: Some(4),
        }
    );

    let png_path = dir.join("packed.png");
    write_png(&png_path, &packed.sheets[0])?;
    let roundtrip = read_png_rgba(&png_path)?;
    assert_eq!(roundtrip, packed.sheets[0]);
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

fn sample_img_2x2() -> RgbaImage {
    RgbaImage {
        width: 2,
        height: 2,
        pixels: [255, 128, 0, 255].repeat(4),
    }
}

#[test]
fn manifest_json_round_trips() -> Result<(), String> {
    let sample = GameAssetManifest {
        game: Game::Poe1,
        tree_version: "3_30".to_owned(),
        upstream_commit: "abc123".to_owned(),
        tree_sprites: BTreeMap::from([(
            "normalActive".to_owned(),
            BTreeMap::from([(
                "Art/test.png".to_owned(),
                SpriteRect {
                    sheet: "tree/skills-3.jpg".to_owned(),
                    x: 10,
                    y: 20,
                    w: 26,
                    h: 26,
                    orig_w: None,
                    orig_h: None,
                },
            )]),
        )]),
        extra_images: vec![ExtraTreeImage {
            x: -100.5,
            y: 42.25,
            image: "Art/2DArt/BaseClassIllustrations/Str.png".to_owned(),
        }],
        ui_icons: BTreeMap::from([("icon_helmet".to_owned(), "ui/icon_helmet.png".to_owned())]),
        ascendancy_portraits: BTreeMap::from([(
            "slayer".to_owned(),
            "ascendants/slayer.jpeg".to_owned(),
        )]),
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
    };
    let json = serde_json::to_string(&sample).map_err(|err| err.to_string())?;
    let decoded: GameAssetManifest = serde_json::from_str(&json).map_err(|err| err.to_string())?;
    assert_eq!(decoded, sample);
    Ok(())
}

#[test]
fn exports_synthetic_poe1_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe1")?;
    let poe1_src = root.join("poe1_src");
    let img_2x2 = sample_img_2x2();
    write_png(&poe1_src.join("TreeData/3_30/skills-3.png"), &img_2x2)?;
    write_png(&poe1_src.join("TreeData/3_29/jewel-3.png"), &img_2x2)?;
    write_png(&poe1_src.join("TreeData/legion/legion-art.png"), &img_2x2)?;
    write_png(&poe1_src.join("TreeData/GoldenOil.png"), &img_2x2)?;
    write_png(&poe1_src.join("TreeData/BackgroundStr.png"), &img_2x2)?;
    write_png(&poe1_src.join("Assets/icon_helmet.png"), &img_2x2)?;
    write_png(
        &poe1_src.join("Assets/monstercategory/categorybeasts.png"),
        &img_2x2,
    )?;
    fs::create_dir_all(poe1_src.join("Assets/ascendants")).map_err(|e| e.to_string())?;
    fs::write(poe1_src.join("Assets/ascendants/slayer.jpeg"), b"fakejpg")
        .map_err(|e| e.to_string())?;

    let poe1_raw = root.join("raw_poe1.json");
    fs::write(
        &poe1_raw,
        r#"{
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
        }"#,
    )
    .map_err(|e| e.to_string())?;

    let poe1_out = root.join("out/assets/poe1");
    let poe1_summary = export_assets(&ExportAssetsConfig {
        game: Game::Poe1,
        pob_src: poe1_src,
        raw_json: poe1_raw,
        out_dir: poe1_out.clone(),
    })?;
    assert_eq!(poe1_summary.tree_sprite_categories, 3);
    assert_eq!(poe1_summary.portrait_count, 1);
    let poe1_manifest = GameAssetManifest::from_path(&poe1_out.join("manifest.json"))?;
    assert!(poe1_out.join("tree/jewel-3.png").is_file());
    assert!(poe1_manifest.ui_icons.contains_key("GoldenOil"));
    assert!(poe1_manifest.ui_icons.contains_key("BackgroundStr"));
    assert!(poe1_manifest.ui_icons.contains_key("icon_helmet"));
    assert!(
        poe1_manifest
            .ui_icons
            .contains_key("monstercategory/categorybeasts")
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn exports_synthetic_poe2_assets() -> Result<(), String> {
    let root = fresh_temp_dir("synth-poe2")?;
    let poe2_src = root.join("poe2_src");
    let img_2x2 = sample_img_2x2();
    fs::create_dir_all(poe2_src.join("TreeData/0_5")).map_err(|e| e.to_string())?;
    fs::create_dir_all(poe2_src.join("Data/Skills")).map_err(|e| e.to_string())?;
    fs::create_dir_all(poe2_src.join("Assets")).map_err(|e| e.to_string())?;

    let rgba_4x4 = [20u8, 200, 40, 255].repeat(16);
    let dds_zst_4x4 = wrap_zstd_raw(&build_dx10_dds(4, 4, 1, 28, 1, &rgba_4x4));
    fs::write(
        poe2_src.join("TreeData/0_5/skills_4_4_RGBA.dds.zst"),
        &dds_zst_4x4,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        poe2_src.join("Data/Skills/gem-icons_4_4_RGBA.dds.zst"),
        &dds_zst_4x4,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        poe2_src.join("Data/Skills/gem-backgrounds_4_4_RGBA.dds.zst"),
        &dds_zst_4x4,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        poe2_src.join("Assets/monster-categories_4_4_RGBA.dds.zst"),
        &dds_zst_4x4,
    )
    .map_err(|e| e.to_string())?;
    write_png(
        &poe2_src.join("TreeData/0_5/Character_orbit_normal0.png"),
        &img_2x2,
    )?;
    write_png(&poe2_src.join("Assets/icon_helmet.png"), &img_2x2)?;

    let poe2_raw = root.join("raw_poe2.json");
    fs::write(
        &poe2_raw,
        r#"{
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
          }
        }"#,
    )
    .map_err(|e| e.to_string())?;

    let poe2_out = root.join("out/assets/poe2");
    let poe2_summary = export_assets(&ExportAssetsConfig {
        game: Game::Poe2,
        pob_src: poe2_src,
        raw_json: poe2_raw,
        out_dir: poe2_out.clone(),
    })?;
    assert_eq!(poe2_summary.tree_sprite_count, 1);
    assert_eq!(poe2_summary.gem_icon_count, 1);
    assert_eq!(poe2_summary.gem_background_count, 1);
    let poe2_manifest = GameAssetManifest::from_path(&poe2_out.join("manifest.json"))?;
    let bg_rect = poe2_manifest
        .gem_backgrounds
        .get("ArcPlayer")
        .ok_or("missing ArcPlayer gem background")?;
    assert_eq!((bg_rect.w, bg_rect.h), (1, 1));
    assert_eq!((bg_rect.orig_w, bg_rect.orig_h), (Some(4), Some(4)));
    assert!(poe2_out.join("ui/monstercategory/beast.png").is_file());
    assert!(
        poe2_out
            .join("tree/orbits/Character_orbit_normal0.png")
            .is_file()
    );

    let _ = fs::remove_dir_all(&root);
    Ok(())
}
