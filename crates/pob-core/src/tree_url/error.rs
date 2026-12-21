//! Error type for passive tree URL, atlas URL, and atlas share-code codecs.

use std::fmt;

/// Error returned when encoding or decoding a passive tree URL or atlas share code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeUrlError {
    /// The input URL, share code, or base64 payload is empty.
    Empty,
    /// The base64 payload could not be decoded.
    InvalidBase64(base64::DecodeError),
    /// Raw-deflate compression or decompression failed.
    InvalidCompression(String),
    /// The decompressed payload exceeded the configured byte limit.
    PayloadTooLarge {
        /// Maximum allowed decompressed byte length.
        max: usize,
    },
    /// The binary payload ended before a required header or section completed.
    Truncated {
        /// Binary section being read when the payload ended.
        section: &'static str,
        /// Minimum total payload byte length required.
        expected: usize,
        /// Actual decoded payload byte length.
        actual: usize,
    },
    /// The binary format version is newer than [`super::MAX_TREE_URL_VERSION`].
    UnsupportedVersion(u32),
    /// The `pobrs-atlas:` binary payload uses an unknown format version byte.
    UnsupportedAtlasCodeFormat(u8),
    /// The `pobrs-atlas:` binary payload targets an unsupported game byte.
    UnsupportedAtlasCodeGame(u8),
    /// A poeplanner link has a tree version ID that upstream does not know.
    UnknownTreeVersion(u32),
    /// The spec has no `class_id` required by the binary header.
    MissingClassId,
    /// A numeric header field cannot fit in the binary format width.
    ValueOutOfRange {
        /// Field name that overflowed.
        field: &'static str,
        /// Rejected value.
        value: u32,
    },
    /// A URL does not match a supported atlas skill tree host or path.
    InvalidAtlasUrl,
    /// A share code does not start with the `pobrs-atlas:` prefix.
    InvalidAtlasCode,
    /// A counted binary section exceeds the format entry limit.
    TooManyEntries {
        /// Binary section name.
        section: &'static str,
        /// Number of entries supplied.
        count: usize,
        /// Maximum entries allowed by the binary format.
        max: usize,
    },
    /// A fixed binary header field had an unexpected value.
    UnexpectedHeaderValue {
        /// Binary header field name.
        field: &'static str,
        /// Value required by the format.
        expected: u32,
        /// Actual value found in the payload.
        actual: u32,
    },
    /// A length-prefixed string field was not valid UTF-8.
    InvalidUtf8 {
        /// Field name containing invalid UTF-8 bytes.
        field: &'static str,
    },
    /// A required text field was empty or contained only whitespace.
    EmptyField {
        /// Empty field name.
        field: &'static str,
    },
    /// A length-prefixed string field exceeded the maximum allowed byte length.
    StringTooLong {
        /// Field name that exceeded the limit.
        field: &'static str,
        /// Actual byte length.
        len: usize,
        /// Maximum allowed byte length.
        max: usize,
    },
    /// Unexpected trailing bytes remained after the payload ended.
    TrailingBytes(usize),
}

impl fmt::Display for TreeUrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("passive tree URL is empty"),
            Self::InvalidBase64(err) => write!(f, "passive tree URL has invalid base64: {err}"),
            Self::InvalidCompression(err) => {
                write!(f, "atlas share code compression error: {err}")
            }
            Self::PayloadTooLarge { max } => {
                write!(f, "atlas share code payload exceeds {max} bytes")
            }
            Self::Truncated {
                section,
                expected,
                actual,
            } => write!(
                f,
                "passive tree URL is truncated in {section}: expected at least {expected} bytes, got {actual}"
            ),
            Self::UnknownTreeVersion(id) => {
                write!(f, "invalid tree version {id} found in poeplanner link")
            }
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported passive tree URL version '{version}'")
            }
            Self::UnsupportedAtlasCodeFormat(format) => {
                write!(f, "unsupported atlas share code format '{format}'")
            }
            Self::UnsupportedAtlasCodeGame(game) => {
                write!(f, "unsupported atlas share code game '{game}'")
            }
            Self::MissingClassId => {
                f.write_str("passive tree spec is missing a class ID for URL encoding")
            }
            Self::ValueOutOfRange { field, value } => {
                write!(
                    f,
                    "passive tree URL field '{field}' value {value} is out of range"
                )
            }
            Self::InvalidAtlasUrl => f.write_str("not a supported atlas skill tree URL"),
            Self::InvalidAtlasCode => f.write_str("not a valid pobrs-atlas share code"),
            Self::TooManyEntries {
                section,
                count,
                max,
            } => write!(
                f,
                "tree URL section '{section}' has {count} entries, exceeding the maximum of {max}"
            ),
            Self::UnexpectedHeaderValue {
                field,
                expected,
                actual,
            } => write!(
                f,
                "tree URL field '{field}' expected {expected}, got {actual}"
            ),
            Self::InvalidUtf8 { field } => {
                write!(f, "atlas share code field '{field}' is not valid UTF-8")
            }
            Self::EmptyField { field } => {
                write!(f, "atlas share code field '{field}' is empty")
            }
            Self::StringTooLong { field, len, max } => write!(
                f,
                "atlas share code field '{field}' is {len} bytes, exceeding the maximum of {max}"
            ),
            Self::TrailingBytes(count) => {
                write!(f, "atlas share code has {count} trailing byte(s)")
            }
        }
    }
}

impl std::error::Error for TreeUrlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidBase64(err) => Some(err),
            _ => None,
        }
    }
}
