//! Shared helpers for visual asset decoding and export integration tests.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pob_data_gen::assets::dds::RgbaImage;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Builds a valid 148-byte `DX10` `DDS` header followed by caller-supplied slice data.
pub(crate) fn build_dx10_dds(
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

/// Decodes a `PNG` file into an `RGBA8` image.
pub(crate) fn read_png_rgba(path: &Path) -> Result<RgbaImage, String> {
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

/// Returns a new empty temporary directory under the Cargo target directory for each call.
pub(crate) fn fresh_temp_dir(label: &str) -> Result<PathBuf, String> {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pob-assets-{label}-{}-{id}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|err| err.to_string())?;
    }
    fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}
