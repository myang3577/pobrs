use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn round_trips_poe1_v6_with_nodes_clusters_and_masteries() -> TestResult {
    let spec = TreeSpec {
        class_id: Some(2),
        ascend_class_id: Some(3),
        secondary_ascend_class_id: 12,
        nodes: vec![55_348, 26_725, 1_461, 26_725, 65_536 + 16, 65_536 + 2],
        mastery_effects: vec![(55_348, 39_154), (999, 12_345)],
        ..TreeSpec::default()
    };

    let url = encode_tree_url(Game::Poe1, &spec, None)?;
    assert!(url.starts_with(DEFAULT_POE1_TREE_URL_PREFIX));
    assert!(!url.contains('+') && !url.contains("passive-skill-tree//"));

    let decoded = decode_tree_url(Game::Poe1, &url)?;
    assert_eq!(decoded.game, Game::Poe1);
    assert_eq!(decoded.version, 6);
    assert_eq!(decoded.class_id, 2);
    assert_eq!(decoded.ascend_class_id, 3);
    assert_eq!(decoded.secondary_ascend_class_id, 12);
    assert_eq!(decoded.nodes, vec![1_461, 26_725, 55_348]);
    assert_eq!(decoded.cluster_nodes, vec![65_538, 65_552]);
    // Mastery 999 is not allocated in `nodes`, so only allocated mastery 55_348 is emitted.
    assert_eq!(decoded.mastery_effects, vec![(55_348, 39_154)]);
    Ok(())
}

#[test]
fn round_trips_poe2_v6_and_supports_custom_prefix() -> TestResult {
    let spec = TreeSpec {
        class_id: Some(11),
        ascend_class_id: Some(2),
        secondary_ascend_class_id: 0,
        nodes: vec![53_975, 33_254, 51_184],
        ..TreeSpec::default()
    };

    let bare = encode_tree_url(Game::Poe2, &spec, Some(""))?;
    assert!(!bare.contains('/'));
    let full = encode_tree_url(Game::Poe2, &spec, None)?;
    assert_eq!(full, format!("{DEFAULT_POE2_TREE_URL_PREFIX}{bare}"));

    let decoded = decode_tree_url(Game::Poe2, &full)?;
    assert_eq!(decoded.game, Game::Poe2);
    assert_eq!(decoded.class_id, 11);
    assert_eq!(decoded.ascend_class_id, 2);
    assert_eq!(decoded.nodes, vec![33_254, 51_184, 53_975]);
    assert_eq!(decoded.cluster_nodes, [] as [u32; 0]);
    assert_eq!(decoded.mastery_effects, [] as [(u32, u32); 0]);
    Ok(())
}

#[test]
fn excludes_start_nodes_when_requested() -> TestResult {
    let spec = TreeSpec {
        class_id: Some(1),
        ascend_class_id: Some(1),
        nodes: vec![47_175, 100, 200, 50_000],
        ..TreeSpec::default()
    };
    let url = encode_tree_url_excluding(Game::Poe1, &spec, &[47_175, 50_000], Some(""))?;
    let decoded = decode_tree_url(Game::Poe1, &url)?;
    assert_eq!(decoded.nodes, vec![100, 200]);
    Ok(())
}

#[test]
fn decodes_v3_v4_and_v5_legacy_binary_layouts() -> TestResult {
    // Version 3: 4-byte version + class + fullscreen + u16 nodes.
    let v3_bytes = [0, 0, 0, 3, 4, 1, 0x01, 0x02, 0x10, 0x20];
    let v3 = decode_tree_url(Game::Poe1, &URL_SAFE.encode(v3_bytes))?;
    assert_eq!(v3.version, 3);
    assert_eq!(v3.class_id, 4);
    assert_eq!(v3.ascend_class_id, 0);
    assert_eq!(v3.nodes, vec![0x0102, 0x1020]);
    assert_eq!(v3.cluster_nodes, [] as [u32; 0]);
    assert_eq!(v3.mastery_effects, [] as [(u32, u32); 0]);

    // Version 4: 4-byte version + class + ascendancy + fullscreen + u16 nodes.
    let v4_bytes = [0, 0, 0, 4, 3, 0x06, 0, 0x00, 0x2A, 0x03, 0xE8];
    let v4 = decode_tree_url(Game::Poe1, &URL_SAFE.encode(v4_bytes))?;
    assert_eq!(v4.version, 4);
    assert_eq!(v4.class_id, 3);
    assert_eq!(v4.ascend_class_id, 2);
    assert_eq!(v4.secondary_ascend_class_id, 1);
    assert_eq!(v4.nodes, vec![42, 1000]);

    // Version 5: v4 without fullscreen + nodeCount + nodes + clusterCount + clusters.
    let v5_bytes = [0, 0, 0, 5, 5, 1, 1, 0x00, 0x64, 1, 0x00, 0x0A];
    let v5 = decode_tree_url(Game::Poe1, &URL_SAFE.encode(v5_bytes))?;
    assert_eq!(v5.version, 5);
    assert_eq!(v5.class_id, 5);
    assert_eq!(v5.ascend_class_id, 1);
    assert_eq!(v5.nodes, vec![100]);
    assert_eq!(v5.cluster_nodes, vec![65_546]);
    assert_eq!(v5.mastery_effects, [] as [(u32, u32); 0]);
    Ok(())
}

#[test]
fn decodes_official_url_variants_and_strips_query_fragment_and_slash() -> TestResult {
    let spec = TreeSpec {
        class_id: Some(1),
        ascend_class_id: Some(2),
        nodes: vec![238, 1_159, 65_540],
        mastery_effects: vec![(1_159, 5_001)],
        ..TreeSpec::default()
    };
    let bare = encode_tree_url(Game::Poe1, &spec, Some(""))?;
    let variants = [
        format!("https://www.pathofexile.com/passive-skill-tree/{bare}"),
        format!("https://www.pathofexile.com/passive-skill-tree/3.30.0/{bare}"),
        format!("https://www.pathofexile.com/fullscreen-passive-skill-tree/3.30.0/{bare}/"),
        format!("https://www.pathofexile.com/passive-skill-tree/{bare}?accountName=test&foo=1#top"),
        format!("  https://pathofexile2.com/passive-skill-tree/{bare}/?x=1  "),
        bare.trim_end_matches('=').to_owned(),
    ];

    for variant in variants {
        let decoded = decode_tree_url(Game::Poe1, &variant)?;
        assert_eq!(decoded.class_id, 1, "{variant}");
        assert_eq!(decoded.ascend_class_id, 2, "{variant}");
        assert_eq!(decoded.nodes, vec![238, 1_159], "{variant}");
        assert_eq!(decoded.cluster_nodes, vec![65_540], "{variant}");
        assert_eq!(decoded.mastery_effects, vec![(1_159, 5_001)], "{variant}");
    }
    Ok(())
}

#[test]
fn decodes_real_pob_poe1_and_poe2_url_vectors() -> TestResult {
    // Real PoB 1 v6 URL vector (class 0, ascendancy 1, 14 nodes, 1 mastery).
    let poe1_url = "https://www.pathofexile.com/passive-skill-tree/\
        AAAABgABDj8nLOkqTUYOguTYNBUgkBEA7vjviq9yr0rIvrwAAZjy2DQ=";
    let poe1 = decode_tree_url(Game::Poe1, poe1_url)?;
    assert_eq!(poe1.version, 6);
    assert_eq!(poe1.class_id, 0);
    assert_eq!(poe1.ascend_class_id, 1);
    assert_eq!(poe1.nodes.len(), 14);
    assert_eq!(&poe1.nodes[..3], &[16_167, 11_497, 10_829]);
    assert_eq!(poe1.cluster_nodes, [] as [u32; 0]);
    assert_eq!(poe1.mastery_effects, vec![(55_348, 39_154)]);

    // Real PoB 2 v6 URL vector (class 6, ascendancy 1, 16 nodes).
    let poe2_url = concat!(
        "https://www.pathofexile.com/passive-skill-tree/",
        "AAAABgYBENLXgebH8KPt10AO7-tGWSVJnRKDVyr",
        "eZyfQSrXhbgbbAAA="
    );
    let poe2 = decode_tree_url(Game::Poe2, poe2_url)?;
    assert_eq!(poe2.version, 6);
    assert_eq!(poe2.class_id, 6);
    assert_eq!(poe2.ascend_class_id, 1);
    assert_eq!(poe2.nodes.len(), 16);
    assert_eq!(&poe2.nodes[..3], &[53_975, 33_254, 51_184]);
    assert_eq!(poe2.cluster_nodes, [] as [u32; 0]);
    assert_eq!(poe2.mastery_effects, [] as [(u32, u32); 0]);

    // Real empty v6 URL vector.
    let empty_spec = decode_tree_url(
        Game::Poe1,
        "https://www.pathofexile.com/passive-skill-tree/AAAABgAAAAAA",
    )?;
    assert_eq!(empty_spec.version, 6);
    assert_eq!(empty_spec.class_id, 0);
    assert_eq!(empty_spec.nodes, [] as [u32; 0]);
    Ok(())
}

#[test]
fn caps_regular_nodes_at_255_and_skips_unencodable_ids() -> TestResult {
    let mut nodes: Vec<u32> = (1..=260).collect();
    // Above 131_071 cannot fit in a cluster u16 offset and is skipped cleanly.
    nodes.push(200_000);
    let spec = TreeSpec {
        class_id: Some(1),
        nodes,
        ..TreeSpec::default()
    };
    let url = encode_tree_url(Game::Poe1, &spec, Some(""))?;
    let decoded = decode_tree_url(Game::Poe1, &url)?;
    assert_eq!(decoded.nodes.len(), 255);
    assert_eq!(decoded.nodes.first(), Some(&1));
    assert_eq!(decoded.nodes.last(), Some(&255));
    assert_eq!(decoded.cluster_nodes, [] as [u32; 0]);
    Ok(())
}

#[test]
fn ignores_trailing_odd_byte_in_legacy_node_lists() -> TestResult {
    // Upstream `AllocateDecodedNodes` reads pairs up to `#nodes - 1` and drops the last odd byte.
    let v3 = decode_tree_url(
        Game::Poe1,
        &URL_SAFE.encode([0, 0, 0, 3, 4, 1, 0x01, 0x02, 0x10]),
    )?;
    assert_eq!(v3.nodes, vec![0x0102]);
    let v4 = decode_tree_url(
        Game::Poe1,
        &URL_SAFE.encode([0, 0, 0, 4, 3, 0, 0, 0x00, 0x2A, 7]),
    )?;
    assert_eq!(v4.nodes, vec![42]);
    let v4_single = decode_tree_url(Game::Poe1, &URL_SAFE.encode([0, 0, 0, 4, 3, 0, 0, 9]))?;
    assert_eq!(v4_single.nodes, [] as [u32; 0]);
    Ok(())
}

#[test]
fn decodes_secondary_ascendancy_ids_above_upstream_two_bit_mask() -> TestResult {
    // Intentional divergence: upstream masks with `band(b, 12)`, so ID 5 would read back as 1.
    let bytes = [0, 0, 0, 6, 1, (5 << 2) | 2, 0, 0, 0];
    let decoded = decode_tree_url(Game::Poe1, &URL_SAFE.encode(bytes))?;
    assert_eq!(decoded.ascend_class_id, 2);
    assert_eq!(decoded.secondary_ascend_class_id, 5);
    Ok(())
}

#[test]
fn rejects_invalid_or_truncated_urls() {
    assert_eq!(decode_tree_url(Game::Poe1, ""), Err(TreeUrlError::Empty));
    assert_eq!(decode_tree_url(Game::Poe1, "   "), Err(TreeUrlError::Empty));
    assert_eq!(
        decode_tree_url(
            Game::Poe1,
            "https://www.pathofexile.com/passive-skill-tree/"
        ),
        Err(TreeUrlError::Empty)
    );
    assert!(matches!(
        decode_tree_url(Game::Poe1, "not!valid!base64"),
        Err(TreeUrlError::InvalidBase64(_))
    ));
    assert!(matches!(
        decode_tree_url(Game::Poe1, &URL_SAFE.encode([0, 0, 0, 6, 1])),
        Err(TreeUrlError::Truncated {
            section: "header",
            ..
        })
    ));
    assert_eq!(
        decode_tree_url(Game::Poe1, &URL_SAFE.encode([0, 0, 0, 7, 1, 0, 0, 0, 0])),
        Err(TreeUrlError::UnsupportedVersion(7))
    );
    assert!(matches!(
        decode_tree_url(Game::Poe1, &URL_SAFE.encode([0, 0, 0, 4, 1, 0])),
        Err(TreeUrlError::Truncated {
            section: "v4 header",
            ..
        })
    ));
    assert!(matches!(
        decode_tree_url(Game::Poe1, &URL_SAFE.encode([0, 0, 0, 6, 1, 0, 2, 0, 1])),
        Err(TreeUrlError::Truncated {
            section: "nodes",
            ..
        })
    ));
    assert!(matches!(
        decode_tree_url(
            Game::Poe1,
            &URL_SAFE.encode([0, 0, 0, 6, 1, 0, 0, 0, 1, 0x01, 0x02])
        ),
        Err(TreeUrlError::Truncated {
            section: "mastery effects",
            ..
        })
    ));
}

#[test]
fn rejects_out_of_range_encode_headers() {
    assert_eq!(
        encode_tree_url(Game::Poe1, &TreeSpec::default(), None),
        Err(TreeUrlError::MissingClassId)
    );
    assert_eq!(
        encode_tree_url(
            Game::Poe1,
            &TreeSpec {
                class_id: Some(300),
                ..TreeSpec::default()
            },
            None
        ),
        Err(TreeUrlError::ValueOutOfRange {
            field: "class_id",
            value: 300
        })
    );
    assert_eq!(
        encode_tree_url(
            Game::Poe1,
            &TreeSpec {
                class_id: Some(1),
                ascend_class_id: Some(4),
                ..TreeSpec::default()
            },
            None
        ),
        Err(TreeUrlError::ValueOutOfRange {
            field: "ascend_class_id",
            value: 4
        })
    );
    assert_eq!(
        encode_tree_url(
            Game::Poe1,
            &TreeSpec {
                class_id: Some(1),
                secondary_ascend_class_id: 64,
                ..TreeSpec::default()
            },
            None
        ),
        Err(TreeUrlError::ValueOutOfRange {
            field: "secondary_ascend_class_id",
            value: 64
        })
    );
}
