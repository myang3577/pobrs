//! Pure-Rust `.dds.zst` (`DX10` 2D texture array) decoder, box downscaler, and `PNG` writer.

use std::fs::{self, File};
use std::io::{BufWriter, Read};
use std::path::Path;

use dds::{ColorFormat, DecodeOptions, Format, ImageViewMut, Size, decode};
use png::{BitDepth, ColorType, Compression, Encoder};
use ruzstd::decoding::StreamingDecoder;

const DDS_MAGIC: &[u8; 4] = b"DDS ";
const DX10_FOURCC: &[u8; 4] = b"DX10";
const DDS_HEADER_LEN: usize = 128;
const DX10_HEADER_LEN: usize = 20;
const TOTAL_DX10_HEADER_LEN: usize = DDS_HEADER_LEN + DX10_HEADER_LEN;

/// Supported `DXGI` pixel formats for `PoE 2` texture arrays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxgiFormat {
    /// `DXGI_FORMAT_BC1_UNORM` (71) or `DXGI_FORMAT_BC1_UNORM_SRGB` (72).
    Bc1,
    /// `DXGI_FORMAT_BC7_UNORM` (98) or `DXGI_FORMAT_BC7_UNORM_SRGB` (99).
    Bc7,
    /// `DXGI_FORMAT_R8G8B8A8_UNORM` (28) or `DXGI_FORMAT_R8G8B8A8_UNORM_SRGB` (29).
    Rgba8,
    /// `DXGI_FORMAT_B8G8R8A8_UNORM` (87) or `DXGI_FORMAT_B8G8R8A8_UNORM_SRGB` (91).
    Bgra8,
}

impl DxgiFormat {
    /// Maps a numeric `DXGI_FORMAT` code to a supported format variant.
    ///
    /// # Errors
    ///
    /// Returns an error if the `DXGI` format code is unsupported.
    pub fn from_code(code: u32) -> Result<Self, String> {
        match code {
            71 | 72 => Ok(Self::Bc1),
            98 | 99 => Ok(Self::Bc7),
            28 | 29 => Ok(Self::Rgba8),
            87 | 91 => Ok(Self::Bgra8),
            other => Err(format!("unsupported DXGI format code {other}")),
        }
    }

    /// The `dds` format that decodes the pixels of this format.
    const fn surface_format(self) -> Format {
        match self {
            Self::Bc1 => Format::BC1_UNORM,
            Self::Bc7 => Format::BC7_UNORM,
            Self::Rgba8 => Format::R8G8B8A8_UNORM,
            Self::Bgra8 => Format::B8G8R8A8_UNORM,
        }
    }

    /// Byte size of one 2D mip level of dimensions `(width, height)`, or `None` on overflow.
    #[must_use]
    pub const fn mip_byte_size(self, width: u32, height: u32) -> Option<usize> {
        let w = width as usize;
        let h = height as usize;
        let (units, unit_bytes) = match self {
            Self::Bc1 => (w.div_ceil(4).checked_mul(h.div_ceil(4)), 8),
            Self::Bc7 => (w.div_ceil(4).checked_mul(h.div_ceil(4)), 16),
            Self::Rgba8 | Self::Bgra8 => (w.checked_mul(h), 4),
        };
        match units {
            Some(units) => units.checked_mul(unit_bytes),
            None => None,
        }
    }
}

/// Parsed `DX10` `DDS` 2D texture array header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DdsHeader {
    /// Texture width in pixels (mip level 0).
    pub width: u32,
    /// Texture height in pixels (mip level 0).
    pub height: u32,
    /// Number of mip levels stored per array slice (at least 1).
    pub mipmap_count: u32,
    /// Number of 2D texture slices in the array (at least 1).
    pub array_size: u32,
    /// Pixel format of every slice.
    pub format: DxgiFormat,
}

/// An uncompressed 8-bit `RGBA` image buffer in row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Tightly packed `width * height * 4` `RGBA8` bytes.
    pub pixels: Vec<u8>,
}

fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, String> {
    let slice = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("unexpected EOF reading u32 at offset {offset}"))?;
    let bytes: [u8; 4] = slice
        .try_into()
        .map_err(|_| format!("invalid u32 slice at offset {offset}"))?;
    Ok(u32::from_le_bytes(bytes))
}

/// Decompresses a `zstd`-compressed byte slice into memory.
///
/// # Errors
///
/// Returns an error if the `zstd` stream is malformed.
pub fn decompress_zst_bytes(compressed: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = StreamingDecoder::new(compressed)
        .map_err(|err| format!("failed to initialize zstd decoder: {err}"))?;
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|err| format!("failed to decompress zstd payload: {err}"))?;
    Ok(out)
}

/// Reads and decompresses a `.dds.zst` file from disk.
///
/// # Errors
///
/// Returns an error if the file cannot be read or `zstd` decompression fails.
pub fn decompress_zst_file(path: &Path) -> Result<Vec<u8>, String> {
    let file =
        File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
    let mut decoder = StreamingDecoder::new(file).map_err(|err| {
        format!(
            "failed to initialize zstd decoder for {}: {err}",
            path.display()
        )
    })?;
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|err| format!("failed to decompress {}: {err}", path.display()))?;
    Ok(out)
}

/// Parses a `DX10` `DDS` header from raw uncompressed `DDS` bytes.
///
/// # Errors
///
/// Returns an error if the header is truncated, lacks the `"DDS "` magic or `"DX10"` `FourCC`,
/// has zero dimensions, or uses an unsupported `DXGI` format.
pub fn parse_dds_header(data: &[u8]) -> Result<DdsHeader, String> {
    if data.len() < TOTAL_DX10_HEADER_LEN {
        return Err(format!(
            "DDS payload too short ({} bytes, need at least {TOTAL_DX10_HEADER_LEN})",
            data.len()
        ));
    }
    if &data[0..4] != DDS_MAGIC {
        return Err("missing DDS magic header".to_owned());
    }
    let header_size = read_u32_le(data, 4)?;
    if header_size != 124 {
        return Err(format!(
            "unexpected DDS header size {header_size} (expected 124)"
        ));
    }
    let height = read_u32_le(data, 12)?;
    let width = read_u32_le(data, 16)?;
    if width == 0 || height == 0 {
        return Err(format!("invalid DDS dimensions {width}x{height}"));
    }
    let mipmap_count = read_u32_le(data, 28)?.max(1);
    let max_mips = max_mip_count(width, height);
    if mipmap_count > max_mips {
        return Err(format!(
            "invalid DDS mipmap count {mipmap_count} for {width}x{height} (max {max_mips})"
        ));
    }
    let fourcc = &data[84..88];
    if fourcc != DX10_FOURCC {
        return Err(format!("expected DX10 FourCC, got {fourcc:?}"));
    }
    let dxgi_code = read_u32_le(data, 128)?;
    let format = DxgiFormat::from_code(dxgi_code)?;
    let array_size = read_u32_le(data, 140)?.max(1);
    Ok(DdsHeader {
        width,
        height,
        mipmap_count,
        array_size,
        format,
    })
}

/// Number of mip levels in a full chain for a `width` x `height` texture (at most 32).
#[must_use]
pub const fn max_mip_count(width: u32, height: u32) -> u32 {
    let largest = if width > height { width } else { height };
    largest.bit_width()
}

/// Total byte stride of one array slice across all mip levels.
///
/// # Errors
///
/// Returns an error if the stride overflows `usize`.
pub fn slice_byte_stride(header: DdsHeader) -> Result<usize, String> {
    let overflow = || {
        format!(
            "DDS slice size overflow for {}x{}",
            header.width, header.height
        )
    };
    let mut total = 0usize;
    let mut mw = header.width;
    let mut mh = header.height;
    for _ in 0..header.mipmap_count {
        let mip = header.format.mip_byte_size(mw, mh).ok_or_else(overflow)?;
        total = total.checked_add(mip).ok_or_else(overflow)?;
        mw = (mw / 2).max(1);
        mh = (mh / 2).max(1);
    }
    Ok(total)
}

fn decode_mip0_slice(header: DdsHeader, mip0: &[u8]) -> Result<RgbaImage, String> {
    let size = Size::new(header.width, header.height);
    let format = header.format.surface_format();
    decode_rgba(size, |view| {
        decode(&mut &*mip0, view, format, &DecodeOptions::default())
            .map_err(|err| format!("{format:?} decode failed: {err}"))
    })
}

/// Decodes an image of `size` with `decode` into a new `RGBA8` buffer.
pub(crate) fn decode_rgba(
    size: Size,
    decode: impl FnOnce(ImageViewMut<'_>) -> Result<(), String>,
) -> Result<RgbaImage, String> {
    let overflow = || format!("image size overflow for {}x{}", size.width, size.height);
    let pixel_bytes = ColorFormat::RGBA_U8
        .buffer_size(size)
        .ok_or_else(overflow)?;
    let mut pixels = vec![0u8; pixel_bytes];
    let view = ImageViewMut::new(&mut pixels, size, ColorFormat::RGBA_U8).ok_or_else(overflow)?;
    decode(view)?;
    Ok(RgbaImage {
        width: size.width,
        height: size.height,
        pixels,
    })
}

fn validate_dds_layout(data: &[u8]) -> Result<(DdsHeader, usize, usize), String> {
    let header = parse_dds_header(data)?;
    let mip0_len = header
        .format
        .mip_byte_size(header.width, header.height)
        .ok_or("DDS size overflow")?;
    let stride = slice_byte_stride(header)?;
    let array_len = header.array_size as usize;
    let required = stride
        .checked_mul(array_len)
        .and_then(|body| body.checked_add(TOTAL_DX10_HEADER_LEN))
        .ok_or("DDS size overflow")?;
    if data.len() < required {
        return Err(format!(
            "DDS payload truncated: have {} bytes, need {required} bytes ({} slices)",
            data.len(),
            header.array_size
        ));
    }
    Ok((header, mip0_len, stride))
}

fn slice_mip0(
    data: &[u8],
    slice_idx: usize,
    stride: usize,
    mip0_len: usize,
) -> Result<&[u8], String> {
    slice_idx
        .checked_mul(stride)
        .and_then(|offset| offset.checked_add(TOTAL_DX10_HEADER_LEN))
        .and_then(|start| Some(start..start.checked_add(mip0_len)?))
        .and_then(|range| data.get(range))
        .ok_or_else(|| "DDS slice offset out of bounds".to_owned())
}

/// Decodes mip level 0 of every slice in a raw `DX10` `DDS` 2D texture array.
///
/// Advances past mip levels `1..mipmap_count` between slices.
///
/// # Errors
///
/// Returns an error if the header is invalid, the buffer is truncated, or block decoding fails.
pub fn decode_dds_array(data: &[u8]) -> Result<Vec<RgbaImage>, String> {
    let (header, mip0_len, stride) = validate_dds_layout(data)?;
    let array_len = header.array_size as usize;
    let mut slices = Vec::with_capacity(array_len);
    for slice_idx in 0..array_len {
        let mip0 = slice_mip0(data, slice_idx, stride, mip0_len)?;
        slices.push(decode_mip0_slice(header, mip0)?);
    }
    Ok(slices)
}

/// Decompresses and decodes mip level 0 of every slice in a `.dds.zst` file.
///
/// # Errors
///
/// Returns an error if file reading, `zstd` decompression, or `DDS` decoding fails.
pub fn decode_dds_zst_file(path: &Path) -> Result<Vec<RgbaImage>, String> {
    let raw = decompress_zst_file(path)?;
    decode_dds_array(&raw).map_err(|err| format!("{}: {err}", path.display()))
}

/// Downscales an `RGBA8` image by an integer factor using an alpha-weighted box filter.
///
/// A factor of `<= 1` returns a clone of the input image.
#[must_use]
pub fn downscale_box(img: &RgbaImage, factor: u32) -> RgbaImage {
    if factor <= 1 {
        return img.clone();
    }
    let out_w = (img.width / factor).max(1);
    let out_h = (img.height / factor).max(1);
    let mut pixels = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
    for oy in 0..out_h {
        let y0 = oy * factor;
        let y1 = (y0 + factor).min(img.height);
        for ox in 0..out_w {
            let x0 = ox * factor;
            let x1 = (x0 + factor).min(img.width);
            let px = average_box_region(img, x0, y0, x1, y1);
            let dst = ((oy * out_w + ox) as usize) * 4;
            pixels[dst..dst + 4].copy_from_slice(&px);
        }
    }
    RgbaImage {
        width: out_w,
        height: out_h,
        pixels,
    }
}

fn average_box_region(img: &RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32) -> [u8; 4] {
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut sum_a = 0u64;
    let mut count = 0u64;
    let img_width = img.width as usize;
    for py in y0..y1 {
        let row = (py as usize) * img_width;
        for px in x0..x1 {
            let off = (row + px as usize) * 4;
            let alpha = u64::from(img.pixels[off + 3]);
            sum_r += u64::from(img.pixels[off]) * alpha;
            sum_g += u64::from(img.pixels[off + 1]) * alpha;
            sum_b += u64::from(img.pixels[off + 2]) * alpha;
            sum_a += alpha;
            count += 1;
        }
    }
    if count == 0 || sum_a == 0 {
        return [0, 0, 0, 0];
    }
    let avg_a = (sum_a + count / 2) / count;
    let half_a = sum_a / 2;
    let red = u8::try_from(((sum_r + half_a) / sum_a).min(255)).unwrap_or(255);
    let green = u8::try_from(((sum_g + half_a) / sum_a).min(255)).unwrap_or(255);
    let blue = u8::try_from(((sum_b + half_a) / sum_a).min(255)).unwrap_or(255);
    let alpha = u8::try_from(avg_a.min(255)).unwrap_or(255);
    [red, green, blue, alpha]
}

/// Crops a rectangular region `(x, y, w, h)` from an `RGBA8` image.
///
/// # Errors
///
/// Returns an error if the crop rectangle exceeds the image bounds or has zero area.
pub fn crop_rgba(img: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> Result<RgbaImage, String> {
    if w == 0 || h == 0 {
        return Err(format!("invalid empty crop {w}x{h}"));
    }
    let x_end = x.checked_add(w).ok_or("crop X overflow")?;
    let y_end = y.checked_add(h).ok_or("crop Y overflow")?;
    if x_end > img.width || y_end > img.height {
        return Err(format!(
            "crop ({x},{y},{w},{h}) exceeds image bounds {}x{}",
            img.width, img.height
        ));
    }
    let mut pixels = Vec::with_capacity((w as usize) * (h as usize) * 4);
    let stride = (img.width as usize) * 4;
    let row_len = (w as usize) * 4;
    let x_off = (x as usize) * 4;
    for row in y..y_end {
        let start = (row as usize) * stride + x_off;
        pixels.extend_from_slice(&img.pixels[start..start + row_len]);
    }
    Ok(RgbaImage {
        width: w,
        height: h,
        pixels,
    })
}

/// Draws `top` over `bottom`, which has the same size.
#[cfg(feature = "game-files")]
pub(crate) fn draw_over(bottom: &RgbaImage, top: &RgbaImage) -> Result<RgbaImage, String> {
    if (bottom.width, bottom.height) != (top.width, top.height) {
        return Err(format!(
            "cannot draw {}x{} over {}x{}",
            top.width, top.height, bottom.width, bottom.height
        ));
    }
    let mut picture = bottom.clone();
    let under = picture.pixels.as_chunks_mut::<4>().0.iter_mut();
    for (under, over) in under.zip(top.pixels.as_chunks::<4>().0) {
        let (alpha, rest) = (u32::from(over[3]), 255 - u32::from(over[3]));
        // The part of the lower color that shows through, in units of 1/255.
        let below = u32::from(under[3]) * rest / 255;
        let total = alpha + below;
        for channel in 0..3 {
            let sum = u32::from(over[channel]) * alpha + u32::from(under[channel]) * below;
            under[channel] = u8::try_from(sum.checked_div(total).unwrap_or(0)).unwrap_or(u8::MAX);
        }
        under[3] = u8::try_from(total).unwrap_or(u8::MAX);
    }
    Ok(picture)
}

/// Encodes an `RGBA8` image to a `PNG` file on disk, creating parent directories if needed.
///
/// # Errors
///
/// Returns an error if directory creation, file creation, or `PNG` encoding fails.
pub fn write_png(path: &Path, img: &RgbaImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    let file =
        File::create(path).map_err(|err| format!("failed to create {}: {err}", path.display()))?;
    let writer = BufWriter::new(file);
    let mut encoder = Encoder::new(writer, img.width, img.height);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Balanced);
    let mut png_writer = encoder
        .write_header()
        .map_err(|err| format!("failed to write PNG header for {}: {err}", path.display()))?;
    png_writer
        .write_image_data(&img.pixels)
        .map_err(|err| format!("failed to write PNG pixels for {}: {err}", path.display()))?;
    Ok(())
}

#[cfg(all(test, feature = "game-files"))]
mod tests {
    use super::{RgbaImage, draw_over};

    fn image(pixels: &[[u8; 4]]) -> RgbaImage {
        RgbaImage {
            width: u32::try_from(pixels.len()).unwrap_or(0),
            height: 1,
            pixels: pixels.concat(),
        }
    }

    #[test]
    fn a_picture_shows_through_the_clear_parts_of_the_one_over_it() -> Result<(), String> {
        let bottom = image(&[
            [10, 20, 30, 255],
            [10, 20, 30, 255],
            [10, 20, 30, 255],
            [0; 4],
        ]);
        let top = image(&[
            [200, 0, 0, 255],
            [200, 0, 0, 0],
            [110, 20, 30, 51],
            [7, 8, 9, 51],
        ]);
        let drawn = draw_over(&bottom, &top)?;
        let expected = [
            [200, 0, 0, 255],
            [10, 20, 30, 255],
            [30, 20, 30, 255],
            [7, 8, 9, 51],
        ];
        assert_eq!(drawn, image(&expected));
        assert!(draw_over(&bottom, &image(&[[0; 4]])).is_err());
        Ok(())
    }
}
