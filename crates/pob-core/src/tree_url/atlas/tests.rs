use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Verified public `3.30` atlas share code (144 nodes, 2 choice pairs).
const SAMPLE_3_30_URL: &str = concat!(
    "https://wealthyexile.com/atlas/",
    "AAAABgAAkAAiA2IHAgeIChkNmw7TDuIQ4RKNFNobTh10Hb8eWyHFI9ok6SjQKOkqwCvaLZMuiy67MgcyGjd-O",
    "CE-WT5zPwQ_1UB-QYxCwUgATCFM20zsTV5Nq1AXUYJVh1WnVm1YwVjJWTxc2V_rYCFgZ2K5ZrVp1W19cMlxC3Erci90",
    "1XX2dgx2gHbCewp7xX0dhlmGxodmiCKIbYiCixiP1JIslBmUxJjrmWyZwpvQnbGetJ-OodGi3qMApKymxKt_r3Wv",
    "kbH7siKyYLLVtIa6TLyowiPGm8e9y2_PI8-3z8jRJNSH1LnWWtie2LXfI99e4N7hi-GO4f7il-M343DkzOVD5yjo",
    "5ulA6bTqL-7B8-P3T_fk-Hj5APln-jD62vvO_Ff-3gACJ8UyGp-zbX0?v=3.30"
);

fn sample_code() -> &'static str {
    SAMPLE_3_30_URL
        .rsplit('/')
        .next()
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("")
}

#[test]
fn decodes_and_round_trips_verified_3_30_sample() -> TestResult {
    let code = sample_code();
    let decoded = decode_atlas_url(code)?;
    assert_eq!(decoded.nodes.len(), 0x90);
    assert_eq!(decoded.choices, vec![(12_826, 10_181), (28_029, 40_883)]);
    assert!(decoded.nodes.contains(&12_826));
    assert!(decoded.nodes.contains(&28_029));

    let encoded = encode_atlas_url(&decoded)?;
    assert!(encoded.starts_with(ATLAS_URL_PREFIX));
    let encoded_code = encoded
        .strip_prefix(ATLAS_URL_PREFIX)
        .ok_or("missing prefix")?;
    assert_eq!(encoded_code.trim_end_matches('='), code);

    let redecoded = decode_atlas_url(&encoded)?;
    assert_eq!(redecoded, decoded);
    Ok(())
}

#[test]
fn decodes_official_regional_fullscreen_query_and_bare_variants() -> TestResult {
    let original = DecodedAtlasUrl {
        nodes: vec![28_029, 12_826, 45_404, 12_826],
        choices: vec![(28_029, 40_883), (12_826, 10_181)],
    };
    let encoded = encode_atlas_url(&original)?;
    let bare = encoded
        .strip_prefix(ATLAS_URL_PREFIX)
        .ok_or("missing prefix")?;
    let unpadded = bare.trim_end_matches('=');

    let variants = [
        format!("https://www.pathofexile.com/atlas-skill-tree/{bare}"),
        format!("pathofexile.com/atlas-skill-tree/{bare}"),
        format!("www.pathofexile.com/atlas-skill-tree/{bare}?v=3.30"),
        format!("https://pathofexile.com/atlas-skill-tree/{bare}?v=3.30"),
        format!("https://ru.pathofexile.com/atlas-skill-tree/3.30.0/{bare}/"),
        format!("https://www.pathofexile.com/fullscreen-atlas-skill-tree/{bare}?v=3.30#top"),
        format!("https://poe.game.qq.com/atlas-skill-tree/{bare}"),
        format!("https://poe.game.qq.com/fullscreen-atlas-skill-tree/{bare}?v=3.30"),
        format!("https://pathofexile.tw/atlas-skill-tree/{bare}"),
        format!("https://www.pathofexile.tw/fullscreen-atlas-skill-tree/{bare}"),
        format!("https://poe.kakaogames.com/atlas-skill-tree/{bare}"),
        format!("http://poe.kakaogames.com/fullscreen-atlas-skill-tree/{bare}?v=3.30"),
        format!("  {unpadded}?v=3.30  "),
        unpadded.to_owned(),
    ];

    let expected = DecodedAtlasUrl {
        nodes: vec![12_826, 28_029, 45_404],
        choices: vec![(12_826, 10_181), (28_029, 40_883)],
    };
    for variant in variants {
        assert_eq!(decode_atlas_url(&variant)?, expected, "{variant}");
    }
    Ok(())
}

#[test]
fn round_trips_empty_atlas_tree() -> TestResult {
    let empty = DecodedAtlasUrl::default();
    let encoded = encode_atlas_url(&empty)?;
    assert_eq!(encoded, format!("{ATLAS_URL_PREFIX}AAAABgAAAAAA"));
    assert_eq!(decode_atlas_url(&encoded)?, empty);
    Ok(())
}

#[test]
fn finds_atlas_links_in_pasted_text() {
    let code = "AAAABgAAAAAA";
    let cases = [
        (
            format!("https://www.pathofexile.com/atlas-skill-tree/{code}"),
            Some(format!(
                "https://www.pathofexile.com/atlas-skill-tree/{code}"
            )),
        ),
        (
            format!("  https://poe.game.qq.com/fullscreen-atlas-skill-tree/{code}?v=3.30  "),
            Some(format!(
                "https://poe.game.qq.com/fullscreen-atlas-skill-tree/{code}?v=3.30"
            )),
        ),
        (
            format!("Check out (https://pathofexile.tw/atlas-skill-tree/{code})!"),
            Some(format!("https://pathofexile.tw/atlas-skill-tree/{code}")),
        ),
        (
            format!("Link: https://poe.kakaogames.com/atlas-skill-tree/{code}?v=3.30."),
            Some(format!(
                "https://poe.kakaogames.com/atlas-skill-tree/{code}?v=3.30"
            )),
        ),
        (
            format!("https://www.pathofexile.com/passive-skill-tree/{code}"),
            None,
        ),
        (format!("https://example.com/atlas-skill-tree/{code}"), None),
        (
            "https://www.pathofexile.com/atlas-skill-tree/".to_owned(),
            None,
        ),
        (SAMPLE_3_30_URL.to_owned(), None),
        (code.to_owned(), None),
        (
            "https://www.pathofexile.com/atlas-skill-tree/guide".to_owned(),
            None,
        ),
        (
            "https://www.pathofexile.com/atlas-skill-tree/3_30".to_owned(),
            None,
        ),
        (
            format!(
                "See https://www.pathofexile.com/atlas-skill-tree/overview or {link}",
                link = format_args!("https://www.pathofexile.com/atlas-skill-tree/{code}")
            ),
            Some(format!(
                "https://www.pathofexile.com/atlas-skill-tree/{code}"
            )),
        ),
    ];

    for (input, expected) in cases {
        assert_eq!(find_atlas_link(&input), expected.as_deref(), "{input}");
    }
}

#[test]
fn find_atlas_link_excludes_wrapper_characters() {
    let link = "https://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA";
    for (open, close) in [
        ("`", "`"),
        ("**", "**"),
        ("{", "}"),
        ("<", ">"),
        ("(", ")"),
        ("[", "]"),
        ("\"", "\""),
        ("'", "'"),
    ] {
        for query in ["", "?v=3.30"] {
            let expected = format!("{link}{query}");
            let input = format!("Use {open}{expected}{close} now");
            assert_eq!(find_atlas_link(&input), Some(expected.as_str()), "{input}");
        }
    }
}

#[test]
fn rejects_invalid_atlas_urls_and_headers() {
    assert_eq!(decode_atlas_url(""), Err(TreeUrlError::Empty));
    assert_eq!(decode_atlas_url("   "), Err(TreeUrlError::Empty));
    assert_eq!(
        decode_atlas_url("https://www.pathofexile.com/atlas-skill-tree/"),
        Err(TreeUrlError::Empty)
    );
    assert_eq!(
        decode_atlas_url("https://www.pathofexile.com/passive-skill-tree/AAAABgAAAAAA"),
        Err(TreeUrlError::InvalidAtlasUrl)
    );
    assert_eq!(
        decode_atlas_url("https://example.com/atlas-skill-tree/AAAABgAAAAAA"),
        Err(TreeUrlError::InvalidAtlasUrl)
    );
    assert_eq!(
        decode_atlas_url(SAMPLE_3_30_URL),
        Err(TreeUrlError::InvalidAtlasUrl)
    );
    assert_eq!(
        decode_atlas_url("ftp://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA"),
        Err(TreeUrlError::InvalidAtlasUrl)
    );
    assert!(matches!(
        decode_atlas_url("not!valid!base64"),
        Err(TreeUrlError::InvalidBase64(_))
    ));
    assert!(matches!(
        decode_atlas_url(&URL_SAFE.encode([0, 0, 0, 6, 0])),
        Err(TreeUrlError::Truncated {
            section: "header",
            ..
        })
    ));
    assert_eq!(
        decode_atlas_url(&URL_SAFE.encode([0, 0, 0, 5, 0, 0, 0, 0])),
        Err(TreeUrlError::UnsupportedVersion(5))
    );
    assert_eq!(
        decode_atlas_url(&URL_SAFE.encode([0, 0, 0, 6, 1, 0, 0, 0, 0])),
        Err(TreeUrlError::UnexpectedHeaderValue {
            field: "class_id",
            expected: 0,
            actual: 1,
        })
    );
    assert_eq!(
        decode_atlas_url(&URL_SAFE.encode([0, 0, 0, 6, 0, 2, 0, 0, 0])),
        Err(TreeUrlError::UnexpectedHeaderValue {
            field: "ascendancy",
            expected: 0,
            actual: 2,
        })
    );
    assert_eq!(
        decode_atlas_url(&URL_SAFE.encode([0, 0, 0, 6, 0, 0, 0, 1, 0, 1, 0])),
        Err(TreeUrlError::UnexpectedHeaderValue {
            field: "cluster_count",
            expected: 0,
            actual: 1,
        })
    );
    assert!(matches!(
        decode_atlas_url(&URL_SAFE.encode([0, 0, 0, 6, 0, 0, 0, 0, 1, 0x27, 0xC5])),
        Err(TreeUrlError::Truncated {
            section: "mastery effects",
            ..
        })
    ));
}

#[test]
fn rejects_encoding_above_255_entries_or_u16_max() {
    let too_many_nodes = DecodedAtlasUrl {
        nodes: (1..=256).collect(),
        choices: Vec::new(),
    };
    assert_eq!(
        encode_atlas_url(&too_many_nodes),
        Err(TreeUrlError::TooManyEntries {
            section: "nodes",
            count: 256,
            max: 255,
        })
    );

    let too_many_choices = DecodedAtlasUrl {
        nodes: Vec::new(),
        choices: (1..=256).map(|id| (id, id)).collect(),
    };
    assert_eq!(
        encode_atlas_url(&too_many_choices),
        Err(TreeUrlError::TooManyEntries {
            section: "choices",
            count: 256,
            max: 255,
        })
    );

    let node_overflow = DecodedAtlasUrl {
        nodes: vec![70_000],
        choices: Vec::new(),
    };
    assert_eq!(
        encode_atlas_url(&node_overflow),
        Err(TreeUrlError::ValueOutOfRange {
            field: "node",
            value: 70_000,
        })
    );

    let choice_effect_overflow = DecodedAtlasUrl {
        nodes: vec![10],
        choices: vec![(10, 70_000)],
    };
    assert_eq!(
        encode_atlas_url(&choice_effect_overflow),
        Err(TreeUrlError::ValueOutOfRange {
            field: "choice_effect",
            value: 70_000,
        })
    );
}

#[test]
fn extracts_query_version_from_atlas_links() {
    assert_eq!(
        atlas_link_version("https://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA?v=3.30"),
        Some("3.30")
    );
    assert_eq!(
        atlas_link_version(
            "https://pathofexile.com/atlas-skill-tree/AAAABgAAAAAA?foo=1&v=3.29#top"
        ),
        Some("3.29")
    );
    assert_eq!(atlas_link_version("AAAABgAAAAAA?v=3_30"), Some("3_30"));
    assert_eq!(
        atlas_link_version("https://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA"),
        None
    );
    assert_eq!(
        atlas_link_version("https://www.pathofexile.com/atlas-skill-tree/AAAABgAAAAAA?v="),
        None
    );
}
