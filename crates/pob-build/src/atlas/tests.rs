use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Verified public `3.30` atlas share code (144 nodes, 2 choice pairs).
const SAMPLE_3_30_CODE: &str = concat!(
    "AAAABgAAkAAiA2IHAgeIChkNmw7TDuIQ4RKNFNobTh10Hb8eWyHFI9ok6SjQKOkqwCvaLZMuiy67MgcyGjd-O",
    "CE-WT5zPwQ_1UB-QYxCwUgATCFM20zsTV5Nq1AXUYJVh1WnVm1YwVjJWTxc2V_rYCFgZ2K5ZrVp1W19cMlxC3Erci90",
    "1XX2dgx2gHbCewp7xX0dhlmGxodmiCKIbYiCixiP1JIslBmUxJjrmWyZwpvQnbGetJ-OodGi3qMApKymxKt_r3Wv",
    "kbH7siKyYLLVtIa6TLyowiPGm8e9y2_PI8-3z8jRJNSH1LnWWtie2LXfI99e4N7hi-GO4f7il-M343DkzOVD5yjo",
    "5ulA6bTqL-7B8-P3T_fk-Hj5APln-jD62vvO_Ff-3gACJ8UyGp-zbX0"
);

/// Existing `PoE 1` atlas document JSON (no `master` key) that must round-trip byte-for-byte.
const EXISTING_POE1_JSON: &str = r#"{
  "game": "poe1",
  "tree_version": "3_30",
  "variant": "standard",
  "active_loadout": 0,
  "loadouts": [
    {
      "name": "Mapping",
      "nodes": [
        12826,
        28029
      ],
      "choices": {
        "12826": 10181,
        "28029": 40883
      }
    }
  ]
}"#;

#[test]
fn existing_poe1_json_round_trips_byte_for_byte() -> TestResult {
    let parsed = AtlasTree::from_json(EXISTING_POE1_JSON)?;
    assert_eq!(parsed.game, Game::Poe1);
    assert_eq!(parsed.loadouts[0].master, None);

    let serialized = parsed.to_json()?;
    assert_eq!(serialized, EXISTING_POE1_JSON);
    assert!(!serialized.contains("\"master\""));
    Ok(())
}

#[test]
fn round_trips_deterministic_pretty_json_for_poe1_and_poe2() -> TestResult {
    let mut poe1 = AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard);
    poe1.loadouts[0].name = "Mapping".to_owned();
    poe1.loadouts[0].nodes = BTreeSet::from([28_029, 12_826, 45_404]);
    poe1.loadouts[0].choices = BTreeMap::from([(28_029, 40_883), (12_826, 10_181)]);

    let mut bossing = AtlasLoadout::new("Bossing");
    bossing.nodes = BTreeSet::from([100, 200]);
    poe1.loadouts.push(bossing);
    poe1.active_loadout = 1;

    let first_json = poe1.to_json()?;
    let second_json = poe1.to_json()?;
    assert_eq!(first_json, second_json);
    assert!(first_json.contains('\n'), "expected pretty JSON");

    // BTreeSet and BTreeMap guarantee ascending key order in serialized output.
    let node_12826 = first_json.find("12826").ok_or("missing node 12826")?;
    let node_28029 = first_json.find("28029").ok_or("missing node 28029")?;
    assert!(node_12826 < node_28029);

    let parsed = AtlasTree::from_json(&first_json)?;
    assert_eq!(parsed, poe1);
    assert_eq!(parsed.allocated_points(), 2);

    // PoE 2 Standard with Master picks and 4 keystones.
    let mut poe2 = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    poe2.loadouts[0].nodes = BTreeSet::from([25_703, 55_675, 63_810]);
    poe2.loadouts[0].choices = BTreeMap::from([(55_675, 11_002)]);
    poe2.loadouts[0].master = Some(AtlasMasterPicks {
        master: "Doryani".to_owned(),
        keystones: BTreeSet::from([
            "K4".to_owned(),
            "K1".to_owned(),
            "K2".to_owned(),
            "K3".to_owned(),
        ]),
    });

    let poe2_json = poe2.to_json()?;
    assert_eq!(poe2_json, poe2.to_json()?);
    let k1_pos = poe2_json.find("\"K1\"").ok_or("missing K1")?;
    let k4_pos = poe2_json.find("\"K4\"").ok_or("missing K4")?;
    assert!(k1_pos < k4_pos);
    assert_eq!(AtlasTree::from_json(&poe2_json)?, poe2);
    Ok(())
}

#[test]
fn rejects_poe2_ruthless_and_empty_tree_version() {
    let poe2_ruthless = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Ruthless);
    assert!(matches!(
        poe2_ruthless.validate(),
        Err(AtlasError::UnsupportedVariant {
            game: Game::Poe2,
            variant: AtlasVariant::Ruthless,
        })
    ));
    assert!(matches!(
        poe2_ruthless.to_json(),
        Err(AtlasError::UnsupportedVariant {
            game: Game::Poe2,
            variant: AtlasVariant::Ruthless,
        })
    ));

    let poe2_ruthless_json = r#"{
        "game": "poe2",
        "tree_version": "1_0",
        "variant": "ruthless",
        "active_loadout": 0,
        "loadouts": [{ "name": "L1", "nodes": [], "choices": {} }]
    }"#;
    assert!(matches!(
        AtlasTree::from_json(poe2_ruthless_json),
        Err(AtlasError::UnsupportedVariant {
            game: Game::Poe2,
            variant: AtlasVariant::Ruthless,
        })
    ));

    let empty_version = AtlasTree::new(Game::Poe1, "  ", AtlasVariant::Ruthless);
    assert!(matches!(
        empty_version.validate(),
        Err(AtlasError::EmptyTreeVersion)
    ));
}

#[test]
fn validates_master_picks_rules() {
    // PoE 1 forbids any Master selection.
    let mut poe1_master = AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard);
    poe1_master.loadouts[0].master = Some(AtlasMasterPicks::new("Doryani"));
    assert!(matches!(
        poe1_master.validate(),
        Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: Game::Poe1,
        })
    ));
    assert!(matches!(
        poe1_master.loadouts[0].encode_url(),
        Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: Game::Poe1,
        })
    ));

    let poe1_master_json = r#"{
        "game": "poe1",
        "tree_version": "3_30",
        "variant": "standard",
        "active_loadout": 0,
        "loadouts": [{
            "name": "L1",
            "nodes": [],
            "choices": {},
            "master": { "master": "Doryani", "keystones": [] }
        }]
    }"#;
    assert!(matches!(
        AtlasTree::from_json(poe1_master_json),
        Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: Game::Poe1,
        })
    ));

    // PoE 2 rejects more than MAX_MASTER_POINTS (4) keystones.
    let mut five_keystones = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    five_keystones.loadouts[0].master = Some(AtlasMasterPicks {
        master: "Hilda".to_owned(),
        keystones: (1..=5).map(|n| format!("K{n}")).collect(),
    });
    assert!(matches!(
        five_keystones.validate(),
        Err(AtlasError::TooManyMasterKeystones {
            loadout: 0,
            count: 5,
            max: MAX_MASTER_POINTS,
        })
    ));

    // PoE 2 rejects empty master ID and empty keystone ID.
    let mut empty_master = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    empty_master.loadouts[0].master = Some(AtlasMasterPicks::new("  "));
    assert!(matches!(
        empty_master.validate(),
        Err(AtlasError::EmptyMasterId { loadout: 0 })
    ));

    let mut empty_keystone = AtlasTree::new(Game::Poe2, "1_0", AtlasVariant::Standard);
    empty_keystone.loadouts[0].master = Some(AtlasMasterPicks {
        master: "Jado".to_owned(),
        keystones: BTreeSet::from([" ".to_owned()]),
    });
    assert!(matches!(
        empty_keystone.validate(),
        Err(AtlasError::EmptyMasterKeystoneId { loadout: 0 })
    ));
}

#[test]
fn rejects_invalid_loadout_counts_active_index_and_unallocated_choice() {
    let mut zero = AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard);
    zero.loadouts.clear();
    assert!(matches!(zero.validate(), Err(AtlasError::NoLoadouts)));

    let mut four = AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard);
    four.loadouts = (1..=4)
        .map(|n| AtlasLoadout::new(format!("L{n}")))
        .collect();
    assert!(matches!(
        four.validate(),
        Err(AtlasError::TooManyLoadouts { count: 4, max: 3 })
    ));

    let mut bad_active = AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard);
    bad_active.active_loadout = 1;
    assert!(matches!(
        bad_active.validate(),
        Err(AtlasError::InvalidActiveLoadout { index: 1, count: 1 })
    ));

    let mut unallocated_choice = AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Standard);
    unallocated_choice.loadouts[0].nodes.insert(100);
    unallocated_choice.loadouts[0].choices.insert(200, 500);
    assert!(matches!(
        unallocated_choice.validate(),
        Err(AtlasError::ChoiceNodeNotAllocated {
            loadout: 0,
            node: 200,
            effect: 500,
        })
    ));

    let invalid_json = r#"{
        "game": "poe1",
        "tree_version": "3_30",
        "variant": "ruthless",
        "active_loadout": 0,
        "loadouts": [{ "name": "Bad", "nodes": [1], "choices": { "2": 99 } }]
    }"#;
    assert!(matches!(
        AtlasTree::from_json(invalid_json),
        Err(AtlasError::ChoiceNodeNotAllocated {
            loadout: 0,
            node: 2,
            effect: 99,
        })
    ));
}

#[test]
fn converts_between_loadout_and_decoded_atlas_link() -> TestResult {
    let decoded = decode_atlas_url(SAMPLE_3_30_CODE)?;
    let loadout = AtlasLoadout::from_decoded_url("Harvest", &decoded)?;
    assert_eq!(loadout.name, "Harvest");
    assert_eq!(loadout.nodes.len(), 144);
    assert_eq!(
        loadout.choices,
        BTreeMap::from([(12_826, 10_181), (28_029, 40_883)])
    );

    let back: DecodedAtlasUrl = (&loadout).into();
    assert_eq!(back, decoded);

    let url = loadout.encode_url()?;
    let decoded_loadout = AtlasLoadout::decode_url("Harvest", &url)?;
    assert_eq!(decoded_loadout, loadout);

    let bad_link = DecodedAtlasUrl {
        nodes: vec![12_826],
        choices: vec![(28_029, 40_883)],
    };
    assert!(matches!(
        AtlasLoadout::from_decoded_url("Invalid", &bad_link),
        Err(AtlasError::ChoiceNodeNotAllocated {
            loadout: 0,
            node: 28_029,
            effect: 40_883,
        })
    ));
    Ok(())
}

#[test]
fn converts_between_loadout_and_pobrs_atlas_share_code() -> TestResult {
    let mut loadout = AtlasLoadout::new("Endgame");
    loadout.nodes = BTreeSet::from([1_948, 25_703, 55_675, 63_810]);
    loadout.choices = BTreeMap::from([(55_675, 11_002), (63_810, 44_001)]);
    loadout.master = Some(AtlasMasterPicks {
        master: "Doryani".to_owned(),
        keystones: BTreeSet::from(["DoryaniK1".to_owned(), "DoryaniK3".to_owned()]),
    });

    let encoded = loadout.encode_code("1_0")?;
    let (version, decoded_loadout) = AtlasLoadout::decode_code("Endgame", &encoded)?;
    assert_eq!(version, "1_0");
    assert_eq!(decoded_loadout, loadout);

    let decoded = decode_atlas_code(&encoded)?;
    assert_eq!(loadout.to_decoded_code(Game::Poe2, "1_0"), decoded);

    // Rejects PoE 1 game in decoded code.
    let mut poe1_code = decoded.clone();
    poe1_code.game = Game::Poe1;
    assert!(matches!(
        AtlasLoadout::from_decoded_code("Invalid", &poe1_code),
        Err(AtlasError::TreeUrl(TreeUrlError::UnsupportedAtlasCodeGame(
            1
        )))
    ));

    // Rejects choice on unallocated node.
    let bad_choice = DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: vec![25_703],
        choices: vec![(55_675, 11_002)],
        master: None,
    };
    assert!(matches!(
        AtlasLoadout::from_decoded_code("Invalid", &bad_choice),
        Err(AtlasError::ChoiceNodeNotAllocated {
            loadout: 0,
            node: 55_675,
            effect: 11_002,
        })
    ));

    // Rejects > 4 master keystones.
    let too_many_keystones = DecodedAtlasCode {
        game: Game::Poe2,
        tree_version: "1_0".to_owned(),
        nodes: vec![25_703],
        choices: Vec::new(),
        master: Some(DecodedAtlasMaster {
            master: "Doryani".to_owned(),
            keystones: (1..=5).map(|n| format!("K{n}")).collect(),
        }),
    };
    assert!(matches!(
        AtlasLoadout::from_decoded_code("Invalid", &too_many_keystones),
        Err(AtlasError::TooManyMasterKeystones {
            loadout: 0,
            count: 5,
            max: MAX_MASTER_POINTS,
        })
    ));
    Ok(())
}

#[test]
fn parses_and_formats_atlas_variants() {
    assert_eq!(
        "standard".parse::<AtlasVariant>(),
        Ok(AtlasVariant::Standard)
    );
    assert_eq!(
        "RUTHLESS".parse::<AtlasVariant>(),
        Ok(AtlasVariant::Ruthless)
    );
    assert!("league".parse::<AtlasVariant>().is_err());
    assert_eq!(AtlasVariant::Standard.to_string(), "standard");
    assert_eq!(AtlasVariant::Ruthless.to_string(), "ruthless");
    assert_eq!(AtlasVariant::Standard.display_name(), "Standard");
    assert_eq!(AtlasVariant::Ruthless.display_name(), "Ruthless");
}
