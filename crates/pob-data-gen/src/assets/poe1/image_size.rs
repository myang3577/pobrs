//! The pixel size of a `PNG` or `JPEG` file, read from its header.

use std::fs;
use std::path::Path;

/// The `(width, height)` of the `PNG` or `JPEG` file at `path`. `None` for another format or an
/// unreadable file.
pub(crate) fn image_size(path: &Path) -> Option<(u32, u32)> {
    let bytes = fs::read(path).ok()?;
    png_size(&bytes).or_else(|| jpeg_size(&bytes))
}

/// The size in the `IHDR` chunk of a `PNG`.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let word = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    Some((word(16)?, word(20)?))
}

/// The size in the first start-of-frame segment of a `JPEG`.
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let half = |at: usize| {
        Some(u32::from(u16::from_be_bytes(
            bytes.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let mut at = 2;
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        // SOF0 to SOF15, without DHT (C4), JPG (C8), and DAC (CC).
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some((half(at + 7)?, half(at + 5)?));
        }
        at += 2 + usize::try_from(half(at + 2)?).ok()?;
    }
}

#[cfg(test)]
mod tests {
    use super::{jpeg_size, png_size};

    #[test]
    fn reads_the_size_of_a_png_and_a_jpeg() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 1, 0x2C, 0, 0, 0, 0xC8]);
        assert_eq!(png_size(&png), Some((300, 200)));
        // SOI, an APP0 segment of 4 bytes, then SOF0 with height 2081 and width 2579.
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 17, 8, 0x08, 0x21, 0x0A, 0x13,
        ];
        assert_eq!(jpeg_size(&jpeg), Some((2579, 2081)));
        assert_eq!(png_size(&jpeg), None);
    }
}
