//! Tests for `.dds.zst` decoding, box downscaling, atlas packing, and manifest round-trip.

mod support;

use std::collections::BTreeMap;
use std::fs;

use pob_core::Game;
use pob_data_gen::assets::atlas::{pack_slices_grid, remap_dds_rect};
use pob_data_gen::assets::dds::{
    DxgiFormat, RgbaImage, decode_dds_array, decompress_zst_bytes, downscale_box, write_png,
};
use pob_data_gen::assets::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeVersionArt};
use support::{build_dx10_dds, fresh_temp_dir, read_png_rgba};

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
    assert_eq!(DxgiFormat::Bc1.mip_byte_size(64, 64), Some(2048));
    Ok(())
}

#[test]
fn rejects_overflowing_dimensions_and_excessive_mipmaps() {
    assert_eq!(DxgiFormat::Rgba8.mip_byte_size(u32::MAX, u32::MAX), None);
    let huge = build_dx10_dds(u32::MAX, u32::MAX, 1, 28, u32::MAX, &[0u8; 64]);
    let huge_err = decode_dds_array(&huge).err();
    assert!(
        huge_err
            .as_deref()
            .is_some_and(|err| err.contains("overflow")),
        "unexpected result: {huge_err:?}"
    );

    let full_chain = build_dx10_dds(u32::MAX, u32::MAX, 32, 28, 1, &[]);
    assert!(decode_dds_array(&full_chain).is_err());
    let too_many_mips = build_dx10_dds(4, 4, 4, 28, 1, &[0u8; 4096]);
    let mips_err = decode_dds_array(&too_many_mips).err();
    assert!(
        mips_err
            .as_deref()
            .is_some_and(|err| err.contains("mipmap count 4")),
        "unexpected result: {mips_err:?}"
    );
    let excessive = build_dx10_dds(4, 4, u32::MAX, 28, 1, &[]);
    assert!(decode_dds_array(&excessive).is_err());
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

#[test]
fn manifest_json_round_trips() -> Result<(), String> {
    let sample = GameAssetManifest {
        game: Game::Poe1,
        upstream_commit: "abc123".to_owned(),
        trees: BTreeMap::from([(
            "3_30".to_owned(),
            TreeVersionArt {
                sprites: BTreeMap::from([(
                    "normalActive".to_owned(),
                    BTreeMap::from([(
                        "Art/test.png".to_owned(),
                        SpriteRect {
                            sheet: "tree/3_30/skills-3.jpg".to_owned(),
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
                images: BTreeMap::new(),
                connection_art: BTreeMap::new(),
            },
        )]),
        atlas_trees: BTreeMap::new(),
        ui_icons: BTreeMap::from([("icon_helmet".to_owned(), "ui/icon_helmet.png".to_owned())]),
        ascendancy_portraits: BTreeMap::from([(
            "slayer".to_owned(),
            "ascendants/slayer.jpeg".to_owned(),
        )]),
        gem_icons: BTreeMap::new(),
        gem_backgrounds: BTreeMap::new(),
        skill_icons: BTreeMap::from([(
            "ArcPlayer".to_owned(),
            "Art/2DArt/SkillIcons/SorceressArc.dds".to_owned(),
        )]),
        export_hash: Some("0123456789abcdef".to_owned()),
    };
    let json = serde_json::to_string(&sample).map_err(|err| err.to_string())?;
    let decoded: GameAssetManifest = serde_json::from_str(&json).map_err(|err| err.to_string())?;
    assert_eq!(decoded, sample);
    Ok(())
}
