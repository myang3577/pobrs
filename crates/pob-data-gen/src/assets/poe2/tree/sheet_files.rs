//! Reads exported `PNG` tree sheets and writes lossy `WebP` sheets for painted `PoE 2` tree and
//! item art.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use png::{ColorType, Decoder, Transformations};

use crate::assets::dds::RgbaImage;

/// Adds an opaque alpha channel to `RGB8` pixels.
fn rgb_to_rgba(rgb: &[u8]) -> Vec<u8> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
        .collect()
}

/// Decodes an exported `.png` sheet.
pub(super) fn decode_png(path: &Path) -> Result<RgbaImage, String> {
    let file =
        File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
    let mut decoder = Decoder::new(BufReader::new(file));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{} is too large to decode", path.display()))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|err| format!("failed to decode {}: {err}", path.display()))?;
    buf.truncate(info.buffer_size());
    let pixels = match info.color_type {
        ColorType::Rgba => buf,
        ColorType::Rgb => rgb_to_rgba(&buf),
        other => {
            return Err(format!(
                "{} has the unsupported PNG color type {other:?}",
                path.display()
            ));
        }
    };
    Ok(RgbaImage {
        width: info.width,
        height: info.height,
        pixels,
    })
}

/// The `libwebp` quality, 0 to 100: its default. The size per pixel is close to that of the
/// upstream 1.0 sheets.
const QUALITY: f32 = 75.0;

/// Writes `img` as a lossy `WebP` file with a lossless alpha channel.
pub(crate) fn write_lossy_webp(path: &Path, img: &RgbaImage) -> Result<(), String> {
    let expected = (img.width as usize) * (img.height as usize) * 4;
    if img.width == 0 || img.height == 0 || img.pixels.len() != expected {
        return Err(format!(
            "cannot encode {}: {}x{} image with {} bytes",
            path.display(),
            img.width,
            img.height,
            img.pixels.len()
        ));
    }
    let encoded = encode_lossy_webp(img)
        .map_err(|err| format!("failed to encode {}: {err}", path.display()))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    fs::write(path, &encoded).map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn encode_lossy_webp(img: &RgbaImage) -> Result<Vec<u8>, String> {
    webp::Encoder::from_rgba(&img.pixels, img.width, img.height)
        .encode_simple(false, QUALITY)
        .map(|encoded| encoded.to_vec())
        .map_err(|err| format!("{err:?}"))
}
