use std::io::Write;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use flate2::Compression;
use flate2::write::{DeflateEncoder, ZlibEncoder};

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn compress_raw(payload: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(payload)?;
    Ok(encoder.finish()?)
}

fn pack_raw(payload: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    Ok(format!(
        "{ATLAS_CODE_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(compress_raw(payload)?)
    ))
}

fn sample_code() -> DecodedAtlasCode {
    DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: vec![25_703, 55_675, 63_810, 1_948],
        choices: vec![(63_810, 44_001), (55_675, 11_002)],
        master_keystones: vec![
            "DoryaniKeystone10".to_owned(),
            "DoryaniKeystone1".to_owned(),
            "HildaKeystone4".to_owned(),
        ],
        active_master: Some("Hilda".to_owned()),
    }
}

#[test]
fn round_trips_full_loadout_with_deterministic_canonical_bytes() -> TestResult {
    let mut input = sample_code();
    input.nodes.push(25_703); // duplicate
    input.choices.push((55_675, 11_009)); // last option wins
    input.master_keystones.push("DoryaniKeystone1".to_owned()); // duplicate

    let first = encode_atlas_code(&input)?;
    let second = encode_atlas_code(&input)?;
    assert_eq!(first, second);
    assert!(first.starts_with(ATLAS_CODE_PREFIX));
    assert!(!first.contains('='), "expected unpadded base64url");
    assert!(!first.contains('+') && !first.contains('/'));

    let decoded = decode_atlas_code(&first)?;
    assert_eq!(
        decoded,
        DecodedAtlasCode {
            game: Game::Poe2,
            tree_version: "1_0".to_owned(),
            nodes: vec![1_948, 25_703, 55_675, 63_810],
            choices: vec![(55_675, 11_009), (63_810, 44_001)],
            master_keystones: vec![
                "DoryaniKeystone1".to_owned(),
                "DoryaniKeystone10".to_owned(),
                "HildaKeystone4".to_owned(),
            ],
            active_master: Some("Hilda".to_owned()),
        }
    );

    // Verify wire layout byte-for-byte on the decompressed payload.
    let encoded_body = first
        .strip_prefix(ATLAS_CODE_PREFIX)
        .ok_or("missing prefix")?;
    let raw = inflate_payload(&URL_SAFE_NO_PAD.decode(encoded_body)?)?;
    assert_eq!(raw[0], ATLAS_CODE_FORMAT);
    assert_eq!(raw[1], ATLAS_CODE_GAME_POE2);
    assert_eq!(raw[2], 3);
    assert_eq!(&raw[3..6], b"1_0");
    assert_eq!(&raw[6..8], &4_u16.to_be_bytes());
    assert_eq!(&raw[8..10], &1_948_u16.to_be_bytes());
    assert_eq!(&raw[16], &2_u8);
    assert_eq!(&raw[17..21], &[0xD9, 0x7B, 0x2B, 0x01]); // (55675, 11009)
    Ok(())
}

#[test]
fn round_trips_empty_loadout() -> TestResult {
    let empty = DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: Vec::new(),
        choices: Vec::new(),
        master_keystones: Vec::new(),
        active_master: None,
    };
    let encoded = encode_atlas_code(&empty)?;
    assert_eq!(decode_atlas_code(&format!("  {encoded}\n"))?, empty);
    Ok(())
}

#[test]
fn finds_atlas_code_in_wrapped_and_mixed_text() -> TestResult {
    let code = encode_atlas_code(&sample_code())?;
    assert_eq!(find_atlas_code(&code), Some(code.as_str()));
    assert_eq!(find_atlas_code(&format!("  {code}\n")), Some(code.as_str()));

    for (open, close) in crate::tree_url::WRAPPER_PAIRS {
        let wrapped = format!("Paste {open}{code}{close} into pobrs.");
        assert_eq!(find_atlas_code(&wrapped), Some(code.as_str()), "{wrapped}");
    }

    for punct in [".", ",", ";", ":", "!", "?"] {
        let text = format!("Try {code}{punct}");
        assert_eq!(find_atlas_code(&text), Some(code.as_str()), "{text}");
    }

    // Skips broken candidates and finds the next valid code.
    let mixed = format!("Broken pobrs-atlas:not!valid or pobrs-atlas: then {code} works");
    assert_eq!(find_atlas_code(&mixed), Some(code.as_str()));

    // Query suffixes are not valid share codes (query-free format).
    let with_query = format!("{code}?v=1.0");
    assert_eq!(find_atlas_code(&with_query), None);

    // PoE 1 official links and unrelated strings return None.
    assert_eq!(
        find_atlas_code("https://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA"),
        None
    );
    assert_eq!(find_atlas_code("pobrs-atlas:"), None);
    assert_eq!(find_atlas_code("no code here"), None);
    Ok(())
}

#[test]
fn rejects_prefix_base64_compression_and_bomb_errors() -> TestResult {
    assert_eq!(decode_atlas_code(""), Err(TreeUrlError::Empty));
    assert_eq!(decode_atlas_code("   "), Err(TreeUrlError::Empty));
    assert_eq!(decode_atlas_code("pobrs-atlas:"), Err(TreeUrlError::Empty));
    assert_eq!(
        decode_atlas_code("https://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA"),
        Err(TreeUrlError::InvalidAtlasCode)
    );
    assert_eq!(
        decode_atlas_code("poe2-atlas:abc"),
        Err(TreeUrlError::InvalidAtlasCode)
    );
    assert!(matches!(
        decode_atlas_code("pobrs-atlas:not!base64"),
        Err(TreeUrlError::InvalidBase64(_))
    ));

    // Padded base64url is rejected because the format is unpadded.
    let valid_compressed = compress_raw(&[3, 2, 3, b'1', b'_', b'0', 0, 0, 0, 0, 0])?;
    let padded_input = compress_raw(&[3, 2, 4, b'1', b'_', b'0', b'a', 0, 0, 0, 0, 0])?;
    let mut padded = format!("{ATLAS_CODE_PREFIX}{}", URL_SAFE.encode(&padded_input));
    if !padded.contains('=') {
        padded.push('=');
    }
    assert!(matches!(
        decode_atlas_code(&padded),
        Err(TreeUrlError::InvalidBase64(_))
    ));

    // Standard base64 characters (`+`/`/`) are rejected.
    let standard = format!("{ATLAS_CODE_PREFIX}{}", STANDARD.encode([0xff, 0xef, 0xff]));
    assert!(matches!(
        decode_atlas_code(&standard),
        Err(TreeUrlError::InvalidBase64(_))
    ));

    // Invalid raw-deflate bytes and zlib-wrapped bytes are rejected.
    let not_deflate = format!(
        "{ATLAS_CODE_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(b"plain text not deflate")
    );
    assert!(matches!(
        decode_atlas_code(&not_deflate),
        Err(TreeUrlError::InvalidCompression(_))
    ));
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(&[3, 2, 3, b'1', b'_', b'0', 0, 0, 0, 0, 0])?;
    let zlib_code = format!(
        "{ATLAS_CODE_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(zlib.finish()?)
    );
    assert!(matches!(
        decode_atlas_code(&zlib_code),
        Err(TreeUrlError::InvalidCompression(_))
    ));

    // Trailing compressed bytes after the deflate stream are rejected.
    let mut with_extra = valid_compressed;
    with_extra.push(0xAA);
    let extra_code = format!("{ATLAS_CODE_PREFIX}{}", URL_SAFE_NO_PAD.encode(with_extra));
    assert_eq!(
        decode_atlas_code(&extra_code),
        Err(TreeUrlError::TrailingBytes(1))
    );

    // Decompression bomb exceeding MAX_ATLAS_CODE_PAYLOAD_BYTES is rejected.
    let bomb_raw = vec![0_u8; MAX_ATLAS_CODE_PAYLOAD_BYTES + 256];
    let bomb_code = pack_raw(&bomb_raw)?;
    assert_eq!(
        decode_atlas_code(&bomb_code),
        Err(TreeUrlError::PayloadTooLarge {
            max: MAX_ATLAS_CODE_PAYLOAD_BYTES,
        })
    );
    Ok(())
}

#[test]
fn rejects_invalid_header_utf8_and_trailing_bytes() -> TestResult {
    // Unknown format and unsupported game bytes (including PoE 1 = 1).
    assert_eq!(
        decode_atlas_code(&pack_raw(&[0, 2, 3, b'1', b'_', b'0', 0, 0, 0, 0])?),
        Err(TreeUrlError::UnsupportedAtlasCodeFormat(0))
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[2, 2, 3, b'1', b'_', b'0', 0, 0, 0, 0])?),
        Err(TreeUrlError::UnsupportedAtlasCodeFormat(2))
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 1, 3, b'1', b'_', b'0', 0, 0, 0, 0])?),
        Err(TreeUrlError::UnsupportedAtlasCodeGame(1))
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 9, 3, b'1', b'_', b'0', 0, 0, 0, 0])?),
        Err(TreeUrlError::UnsupportedAtlasCodeGame(9))
    );

    // Invalid UTF-8 and empty string fields.
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 2, 0xff, 0xfe, 0, 0, 0, 0])?),
        Err(TreeUrlError::InvalidUtf8 {
            field: "tree_version",
        })
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 0, 0, 0, 0, 0])?),
        Err(TreeUrlError::EmptyField {
            field: "tree_version",
        })
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 2, b' ', b' ', 0, 0, 0, 0])?),
        Err(TreeUrlError::EmptyField {
            field: "tree_version",
        })
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 1, b'1', 0, 0, 0, 1, 2, 0xff, 0xfe])?),
        Err(TreeUrlError::InvalidUtf8 {
            field: "master keystone",
        })
    );

    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 1, b'1', 0, 0, 0, 0, 2])?),
        Err(TreeUrlError::UnexpectedHeaderValue {
            field: "has active master",
            expected: 1,
            actual: 2,
        })
    );

    // Trailing bytes after no active Master and after an active Master.
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 1, b'1', 0, 0, 0, 0, 0, 0x42])?),
        Err(TreeUrlError::TrailingBytes(1))
    );
    assert_eq!(
        decode_atlas_code(&pack_raw(&[3, 2, 1, b'1', 0, 0, 0, 0, 1, 1, b'D', 1, 2])?),
        Err(TreeUrlError::TrailingBytes(2))
    );
    Ok(())
}

#[test]
fn rejects_truncation_and_limit_violations_on_decode() -> TestResult {
    // Exceeding limits on decode: string length and node count.
    let mut long_ver = vec![
        3,
        2,
        u8::try_from(MAX_ATLAS_CODE_STRING_BYTES + 1).unwrap_or(u8::MAX),
    ];
    long_ver.resize(long_ver.len() + MAX_ATLAS_CODE_STRING_BYTES + 1, b'a');
    assert_eq!(
        decode_atlas_code(&pack_raw(&long_ver)?),
        Err(TreeUrlError::StringTooLong {
            field: "tree_version",
            len: MAX_ATLAS_CODE_STRING_BYTES + 1,
            max: MAX_ATLAS_CODE_STRING_BYTES,
        })
    );

    let too_many_nodes_count = u16::try_from(MAX_ATLAS_CODE_NODES + 1).unwrap_or(u16::MAX);
    let mut too_many_nodes = vec![3, 2, 1, b'1'];
    too_many_nodes.extend_from_slice(&too_many_nodes_count.to_be_bytes());
    assert_eq!(
        decode_atlas_code(&pack_raw(&too_many_nodes)?),
        Err(TreeUrlError::TooManyEntries {
            section: "nodes",
            count: MAX_ATLAS_CODE_NODES + 1,
            max: MAX_ATLAS_CODE_NODES,
        })
    );

    // Truncated payloads at every section boundary.
    let truncated_cases: [(&[u8], &str); 11] = [
        (&[], "format"),
        (&[3], "game"),
        (&[3, 2, 3, b'1'], "tree_version"),
        (&[3, 2, 1, b'1', 0], "node count"),
        (&[3, 2, 1, b'1', 0, 1, 0x01], "nodes"),
        (&[3, 2, 1, b'1', 0, 0, 1, 0x01, 0x02], "choices"),
        (&[3, 2, 1, b'1', 0, 0, 0], "master keystone count"),
        (&[3, 2, 1, b'1', 0, 0, 0, 1, 3, b'D'], "master keystone"),
        (
            &[3, 2, 1, b'1', 0, 0, 0, 2, 1, b'D', 2, b'K'],
            "master keystone",
        ),
        (&[3, 2, 1, b'1', 0, 0, 0, 0], "has active master"),
        (&[3, 2, 1, b'1', 0, 0, 0, 0, 1, 2, b'D'], "active master"),
    ];
    for (payload, expected_section) in truncated_cases {
        assert!(
            matches!(
                decode_atlas_code(&pack_raw(payload)?),
                Err(TreeUrlError::Truncated { section, .. }) if section == expected_section
            ),
            "expected truncation in {expected_section} for {payload:?}"
        );
    }
    Ok(())
}

#[test]
fn rejects_invalid_inputs_on_encode() {
    let mut poe1 = sample_code();
    poe1.game = Game::Poe1;
    assert_eq!(
        encode_atlas_code(&poe1),
        Err(TreeUrlError::UnsupportedAtlasCodeGame(1))
    );

    let mut empty_ver = sample_code();
    empty_ver.tree_version = "  ".to_owned();
    assert_eq!(
        encode_atlas_code(&empty_ver),
        Err(TreeUrlError::EmptyField {
            field: "tree_version",
        })
    );

    let mut long_ver = sample_code();
    long_ver.tree_version = "a".repeat(MAX_ATLAS_CODE_STRING_BYTES + 1);
    assert_eq!(
        encode_atlas_code(&long_ver),
        Err(TreeUrlError::StringTooLong {
            field: "tree_version",
            len: MAX_ATLAS_CODE_STRING_BYTES + 1,
            max: MAX_ATLAS_CODE_STRING_BYTES,
        })
    );

    let mut too_many_nodes = sample_code();
    too_many_nodes.nodes =
        (1..=u32::try_from(MAX_ATLAS_CODE_NODES + 1).unwrap_or(u32::MAX)).collect();
    assert_eq!(
        encode_atlas_code(&too_many_nodes),
        Err(TreeUrlError::TooManyEntries {
            section: "nodes",
            count: MAX_ATLAS_CODE_NODES + 1,
            max: MAX_ATLAS_CODE_NODES,
        })
    );

    let mut node_overflow = sample_code();
    node_overflow.nodes = vec![70_000];
    assert_eq!(
        encode_atlas_code(&node_overflow),
        Err(TreeUrlError::ValueOutOfRange {
            field: "node",
            value: 70_000,
        })
    );

    let mut too_many_choices = sample_code();
    too_many_choices.choices = (1..=256).map(|id| (id, id)).collect();
    assert_eq!(
        encode_atlas_code(&too_many_choices),
        Err(TreeUrlError::TooManyEntries {
            section: "choices",
            count: 256,
            max: MAX_ATLAS_CODE_CHOICES,
        })
    );

    let mut choice_overflow = sample_code();
    choice_overflow.choices = vec![(10, 70_000)];
    assert_eq!(
        encode_atlas_code(&choice_overflow),
        Err(TreeUrlError::ValueOutOfRange {
            field: "choice_option",
            value: 70_000,
        })
    );

    let mut too_many_keystones = sample_code();
    too_many_keystones.master_keystones = (1..=256).map(|n| format!("K{n}")).collect();
    assert_eq!(
        encode_atlas_code(&too_many_keystones),
        Err(TreeUrlError::TooManyEntries {
            section: "master keystones",
            count: 256,
            max: MAX_ATLAS_CODE_KEYSTONES,
        })
    );

    let mut empty_keystone = sample_code();
    empty_keystone.master_keystones = vec![" ".to_owned()];
    assert_eq!(
        encode_atlas_code(&empty_keystone),
        Err(TreeUrlError::EmptyField {
            field: "master keystone",
        })
    );
}
