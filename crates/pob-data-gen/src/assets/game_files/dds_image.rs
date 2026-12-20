//! Decodes the main image of one `DDS` file, with a legacy (`DX9`) or a `DX10` header. The game
//! item art uses both.

use dds::header::ParseOptions;
use dds::{Decoder, PixelInfo};

use crate::assets::dds::{RgbaImage, decode_rgba};

/// Decodes mip level 0 of the first surface of a `DDS` file into an `RGBA8` image.
///
/// # Errors
///
/// Returns an error if the header or the pixel format is not supported, or the data is short.
pub(crate) fn decode_dds_image(data: &[u8]) -> Result<RgbaImage, String> {
    let options = ParseOptions::new_permissive(Some(data.len() as u64));
    let mut decoder = Decoder::new_with_options(data, &options)
        .map_err(|err| format!("invalid DDS header: {err}"))?;
    let format = decoder.format();
    let size = decoder.main_size();
    // The header sizes come from the file. Check them before the image allocation.
    let surface = PixelInfo::from(format).surface_bytes(size);
    if surface.is_none_or(|bytes| bytes > data.len() as u64) {
        return Err(format!(
            "{}x{} {format:?} image needs more than the {} bytes of the file",
            size.width,
            size.height,
            data.len()
        ));
    }
    decode_rgba(size, |view| {
        decoder
            .read_surface(view)
            .map_err(|err| format!("{format:?} decode failed: {err}"))
    })
}

#[cfg(test)]
mod tests {
    use super::decode_dds_image;

    /// A 4x4 `DDS` file of one red `BC1` block, with a legacy `DXT1` header or a `DX10` header.
    fn red_bc1(dx10: bool) -> Vec<u8> {
        let mut out = b"DDS ".to_vec();
        let mut header = [0u32; 31];
        header[0] = 124;
        // CAPS, HEIGHT, WIDTH, PIXELFORMAT, LINEARSIZE.
        header[1] = 0x1 | 0x2 | 0x4 | 0x1000 | 0x8_0000;
        header[2] = 4;
        header[3] = 4;
        header[4] = 8;
        header[6] = 1;
        // The pixel format: its size, FOURCC, and the code.
        header[18] = 32;
        header[19] = 0x4;
        header[20] = u32::from_le_bytes(if dx10 { *b"DX10" } else { *b"DXT1" });
        header[26] = 0x1000;
        out.extend(header.iter().flat_map(|word| word.to_le_bytes()));
        if dx10 {
            // BC1_UNORM, a 2D texture, no flags, one slice, straight alpha.
            for word in [71u32, 3, 0, 1, 0] {
                out.extend_from_slice(&word.to_le_bytes());
            }
        }
        // Color 0 is red (RGB565), color 1 is black, and every index selects color 0.
        out.extend_from_slice(&[0x00, 0xF8, 0, 0, 0, 0, 0, 0]);
        out
    }

    #[test]
    fn decodes_legacy_and_dx10_headers() {
        for dx10 in [false, true] {
            let image = decode_dds_image(&red_bc1(dx10));
            assert!(image.as_ref().is_ok_and(|image| {
                (image.width, image.height) == (4, 4)
                    && image
                        .pixels
                        .chunks(4)
                        .all(|pixel| pixel == [255, 0, 0, 255])
            }));
        }
    }

    #[test]
    fn rejects_sizes_past_the_end_of_the_file() {
        let mut data = red_bc1(false);
        // Height and width of 2^30: mip 0 needs 2^59 bytes.
        data[12..20].copy_from_slice(&[0, 0, 0, 0x40, 0, 0, 0, 0x40]);
        let err = decode_dds_image(&data).err().unwrap_or_default();
        assert!(err.contains("needs more than the 136 bytes"), "{err}");
    }

    #[test]
    fn rejects_data_without_a_header() {
        assert!(decode_dds_image(b"*Art/2DItems/Rings/IronRing.dds").is_err());
    }
}
