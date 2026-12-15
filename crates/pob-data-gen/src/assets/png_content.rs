//! The content of a `PNG` file that its display depends on. Upstream exports some tree images of
//! a new tree version again with only a new time stamp and another compression.

use std::io::Read;

use flate2::read::ZlibDecoder;

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// The chunks of a `PNG` file other than `tIME`, with the image data (`IDAT`) decompressed.
/// `None` for bytes that are not a whole `PNG` file.
pub(crate) fn png_display_content(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut rest = bytes.strip_prefix(SIGNATURE)?;
    let mut content = Vec::new();
    let mut compressed = Vec::new();
    while !rest.is_empty() {
        let len_bytes: [u8; 4] = rest.get(..4)?.try_into().ok()?;
        let len = usize::try_from(u32::from_be_bytes(len_bytes)).ok()?;
        let kind = rest.get(4..8)?;
        let body = rest.get(8..len.checked_add(8)?)?;
        match kind {
            b"tIME" => {}
            b"IDAT" => compressed.extend_from_slice(body),
            _ => {
                content.extend_from_slice(kind);
                content.extend_from_slice(&len_bytes);
                content.extend_from_slice(body);
            }
        }
        // The chunk length, kind, body, and `CRC`.
        rest = rest.get(len.checked_add(12)?..)?;
    }
    content.extend_from_slice(b"IDAT");
    ZlibDecoder::new(compressed.as_slice())
        .read_to_end(&mut content)
        .ok()?;
    Some(content)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use super::{SIGNATURE, png_display_content};

    fn chunk(kind: [u8; 4], body: &[u8]) -> Vec<u8> {
        let len = u32::try_from(body.len()).unwrap_or_default();
        [&len.to_be_bytes()[..], &kind, body, &[0; 4]].concat()
    }

    fn png(time: &[u8], pixels: &[u8], level: u32) -> Result<Vec<u8>, String> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(level));
        encoder.write_all(pixels).map_err(|err| err.to_string())?;
        let data = encoder.finish().map_err(|err| err.to_string())?;
        Ok([
            &SIGNATURE[..],
            &chunk(*b"IHDR", b"header"),
            &chunk(*b"tIME", time),
            &chunk(*b"IDAT", &data),
            &chunk(*b"IEND", b""),
        ]
        .concat())
    }

    #[test]
    fn content_ignores_the_time_and_the_compression() -> Result<(), String> {
        let pixels = [7u8; 64];
        let first = png(b"2024", &pixels, 1)?;
        let second = png(b"2025", &pixels, 9)?;
        assert_ne!(first, second);
        assert_eq!(png_display_content(&first), png_display_content(&second));
        let other = png(b"2024", &[8u8; 64], 1)?;
        assert_ne!(png_display_content(&first), png_display_content(&other));
        Ok(())
    }

    #[test]
    fn content_of_a_cut_file_is_none() -> Result<(), String> {
        let file = png(b"2024", &[7u8; 64], 1)?;
        assert_eq!(png_display_content(&file[..file.len() - 3]), None);
        assert_eq!(png_display_content(b"not a png"), None);
        Ok(())
    }
}
