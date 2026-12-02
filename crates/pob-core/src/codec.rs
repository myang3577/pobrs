//! Path of Building share-code codec.
//!
//! A share code is URL-safe base64 text that wraps zlib-compressed UTF-8 build XML. `PoB` 1 and
//! `PoB` 2 use the same format.

use std::fmt;
use std::io::{self, Read, Write};

use base64::Engine;
use base64::alphabet;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

/// Maximum size of decompressed XML. It protects against decompression bombs.
pub const MAX_DECODED_XML_BYTES: u64 = 64 * 1024 * 1024;

/// Decoder for the standard alphabet. It accepts input with or without `=` padding.
const STANDARD_LENIENT: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Error returned by the share-code codec.
#[derive(Debug)]
pub enum CodecError {
    /// The share code is not valid base64.
    Base64(base64::DecodeError),
    /// The decoded bytes are not valid zlib data or not valid UTF-8 text.
    Decompress(io::Error),
    /// The decompressed XML is larger than [`MAX_DECODED_XML_BYTES`].
    TooLarge,
    /// Compression failed.
    Compress(io::Error),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base64(e) => write!(f, "share code is not valid base64: {e}"),
            Self::Decompress(e) => write!(f, "share code does not contain valid zlib XML: {e}"),
            Self::TooLarge => write!(
                f,
                "decoded XML is larger than {MAX_DECODED_XML_BYTES} bytes"
            ),
            Self::Compress(e) => write!(f, "cannot compress build XML: {e}"),
        }
    }
}

impl std::error::Error for CodecError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Base64(e) => Some(e),
            Self::Decompress(e) | Self::Compress(e) => Some(e),
            Self::TooLarge => None,
        }
    }
}

/// Decodes a `PoB` share code into build XML.
///
/// The function removes all whitespace, maps the URL-safe alphabet (`-`, `_`) to the standard
/// alphabet (`+`, `/`), accepts missing `=` padding, decodes base64, and inflates the zlib stream.
///
/// # Errors
///
/// Returns [`CodecError`] if the text is not valid base64, not a valid zlib stream, not UTF-8, or
/// larger than [`MAX_DECODED_XML_BYTES`] after decompression.
pub fn decode_share_code(code: &str) -> Result<String, CodecError> {
    let normalized: String = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    let compressed = STANDARD_LENIENT
        .decode(normalized)
        .map_err(CodecError::Base64)?;

    // Read bytes, not a string: the size cap can cut a UTF-8 character, and that must not look
    // like a decompression error.
    let mut bytes = Vec::new();
    ZlibDecoder::new(compressed.as_slice())
        .take(MAX_DECODED_XML_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(CodecError::Decompress)?;
    if bytes.len() as u64 > MAX_DECODED_XML_BYTES {
        return Err(CodecError::TooLarge);
    }
    String::from_utf8(bytes)
        .map_err(|e| CodecError::Decompress(io::Error::new(io::ErrorKind::InvalidData, e)))
}

/// Encodes build XML as a `PoB` share code.
///
/// The output is deterministic: zlib at the default level, then URL-safe base64 with `=` padding,
/// as in upstream `PoB`.
///
/// # Errors
///
/// Returns [`CodecError::Compress`] if compression fails.
pub fn encode_share_code(xml: &str) -> Result<String, CodecError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(xml.as_bytes())
        .map_err(CodecError::Compress)?;
    let compressed = encoder.finish().map_err(CodecError::Compress)?;
    Ok(URL_SAFE.encode(compressed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<PathOfBuilding><Build level=\"1\"/></PathOfBuilding>";

    #[test]
    fn round_trips_xml() {
        let code = encode_share_code(SAMPLE).ok();
        let decoded = code.as_deref().map(decode_share_code);
        assert_eq!(decoded.and_then(Result::ok).as_deref(), Some(SAMPLE));
    }

    #[test]
    fn encoding_is_deterministic_and_url_safe() {
        let xml = "<a>????>>>>~~~~</a>".repeat(50);
        let first = encode_share_code(&xml).ok();
        assert_eq!(first, encode_share_code(&xml).ok());
        let code = first.unwrap_or_default();
        assert!(!code.contains('+') && !code.contains('/'));
    }

    #[test]
    fn decoding_ignores_whitespace_and_padding() {
        let code = encode_share_code(SAMPLE).unwrap_or_default();
        let spaced = format!("  {}\n{}\r\n", &code[..4], &code[4..]);
        assert_eq!(decode_share_code(&spaced).ok().as_deref(), Some(SAMPLE));
        let unpadded = code.trim_end_matches('=');
        assert_eq!(decode_share_code(unpadded).ok().as_deref(), Some(SAMPLE));
    }

    #[test]
    fn decoding_accepts_standard_alphabet() {
        let xml = "<a>????>>>>~~~~</a>".repeat(50);
        let code = encode_share_code(&xml).unwrap_or_default();
        let standard = code.replace('-', "+").replace('_', "/");
        assert_eq!(decode_share_code(&standard).ok(), Some(xml));
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(matches!(
            decode_share_code("not base64!"),
            Err(CodecError::Base64(_))
        ));
        let not_zlib = URL_SAFE.encode(b"plain text");
        assert!(matches!(
            decode_share_code(&not_zlib),
            Err(CodecError::Decompress(_))
        ));
    }

    #[test]
    fn rejects_decompression_bomb() {
        let size = usize::try_from(MAX_DECODED_XML_BYTES).unwrap_or(0) + 1024 * 1024;
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
        let chunk = vec![b'a'; 64 * 1024];
        let mut written = 0;
        while written < size {
            assert!(encoder.write_all(&chunk).is_ok());
            written += chunk.len();
        }
        let compressed = encoder.finish().unwrap_or_default();
        assert!(compressed.len() < 1024 * 1024);
        let code = URL_SAFE.encode(compressed);
        assert!(matches!(
            decode_share_code(&code),
            Err(CodecError::TooLarge)
        ));
    }

    #[test]
    fn rejects_invalid_utf8_as_decompress_error() {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        assert!(encoder.write_all(&[0xff, 0xfe]).is_ok());
        let code = URL_SAFE.encode(encoder.finish().unwrap_or_default());
        assert!(matches!(
            decode_share_code(&code),
            Err(CodecError::Decompress(_))
        ));
    }
}
