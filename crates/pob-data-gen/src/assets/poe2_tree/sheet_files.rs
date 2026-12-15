//! Reads the exported `WebP` and `PNG` tree sheets, and writes the lossy `WebP` sheets. Upstream
//! ships the class art and the tree wheel of 1.0 as lossy `WebP`; the same format keeps the
//! full-resolution painted art of the trees before 1.0 small.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use image_webp::WebPDecoder;
use png::{ColorType, Decoder, Transformations};

use crate::assets::dds::RgbaImage;

/// Opens a still `WebP` image.
pub(super) fn open_webp(path: &Path) -> Result<WebPDecoder<BufReader<File>>, String> {
    let file =
        File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
    let decoder = WebPDecoder::new(BufReader::new(file))
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    if decoder.is_animated() {
        return Err(format!("{} is an animated WebP image", path.display()));
    }
    Ok(decoder)
}

/// Adds an opaque alpha channel to `RGB8` pixels.
fn rgb_to_rgba(rgb: &[u8]) -> Vec<u8> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
        .collect()
}

fn decode_webp(path: &Path) -> Result<RgbaImage, String> {
    let mut decoder = open_webp(path)?;
    let (width, height) = decoder.dimensions();
    let size = decoder
        .output_buffer_size()
        .ok_or_else(|| format!("{} is too large to decode", path.display()))?;
    let mut buf = vec![0; size];
    decoder
        .read_image(&mut buf)
        .map_err(|err| format!("failed to decode {}: {err}", path.display()))?;
    let pixels = if decoder.has_alpha() {
        buf
    } else {
        rgb_to_rgba(&buf)
    };
    Ok(RgbaImage {
        width,
        height,
        pixels,
    })
}

fn decode_png(path: &Path) -> Result<RgbaImage, String> {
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

/// Decodes an exported `.webp` or `.png` sheet.
pub(super) fn decode_sheet(path: &Path) -> Result<RgbaImage, String> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("webp") => decode_webp(path),
        Some("png") => decode_png(path),
        _ => Err(format!("{} is not a WebP or PNG sheet", path.display())),
    }
}

/// The `libwebp` quality, 0 to 100: its default. The size per pixel is close to that of the
/// upstream 1.0 sheets.
#[cfg(feature = "webp-encoder")]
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

#[cfg(feature = "webp-encoder")]
fn encode_lossy_webp(img: &RgbaImage) -> Result<Vec<u8>, String> {
    webp::Encoder::from_rgba(&img.pixels, img.width, img.height)
        .encode_simple(false, QUALITY)
        .map(|encoded| encoded.to_vec())
        .map_err(|err| format!("{err:?}"))
}

/// Without the encoder, only the crates that read the exported data use this crate.
#[cfg(not(feature = "webp-encoder"))]
fn encode_lossy_webp(_img: &RgbaImage) -> Result<Vec<u8>, String> {
    Err("pob-data-gen was built without the `webp-encoder` feature".to_owned())
}
