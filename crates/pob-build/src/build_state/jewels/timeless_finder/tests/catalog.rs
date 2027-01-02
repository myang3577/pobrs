//! The jewel types, sockets, and searchable Legion passives of the finder.

use pob_core::Game;
use pob_poe1::calc::{TreeGeometry, timeless_radius_nodes_with};

use super::super::*;
use super::{TestResult, finder_state};

/// The sockets of the test tree: only socket 10 is allocated, with notable 15 in its radius.
fn expected_sockets() -> [TimelessSocketOption; 4] {
    [
        TimelessSocketOption {
            node_id: 10,
            label: "Jewel Socket 10 (Iron Grip)".to_owned(),
            allocated: true,
            notables_in_radius: 2,
            allocated_notables_in_radius: 1,
            current_jewel: None,
            allocated_notables: vec![TimelessNodeOption {
                node_id: 15,
                name: "Heavy Buffer".to_owned(),
            }],
        },
        TimelessSocketOption {
            node_id: 7960,
            label: "Jewel Socket 7960 (Templar/Witch)".to_owned(),
            allocated: false,
            notables_in_radius: 0,
            allocated_notables_in_radius: 0,
            current_jewel: None,
            allocated_notables: Vec::new(),
        },
        TimelessSocketOption {
            node_id: 26725,
            label: "Jewel Socket 26725 (Marauder)".to_owned(),
            allocated: false,
            notables_in_radius: 0,
            allocated_notables_in_radius: 0,
            current_jewel: None,
            allocated_notables: Vec::new(),
        },
        TimelessSocketOption {
            node_id: 54127,
            label: "Jewel Socket 54127 (Duelist)".to_owned(),
            allocated: false,
            notables_in_radius: 0,
            allocated_notables_in_radius: 0,
            current_jewel: None,
            allocated_notables: Vec::new(),
        },
    ]
}

#[test]
fn catalog_lists_types_sockets_and_searchable_mods() -> TestResult {
    let (state, _tables) = finder_state("catalog")?;
    let catalog = state.timeless_finder_catalog(2)?;
    assert_eq!(catalog.jewel_types.len(), 11);
    for legion_type in &catalog.jewel_types[..6] {
        assert_eq!(legion_type.conquerors.len(), 3);
    }
    let lethal_pride = &catalog.jewel_types[1];
    assert_eq!(
        (lethal_pride.seed_min, lethal_pride.seed_max),
        (10000, 18000)
    );
    assert!(lethal_pride.conquerors.iter().all(|c| c.searchable));
    assert_eq!(
        lethal_pride.conquerors[0].variant_text,
        "Kaom (Legion karui_keystone_1)"
    );
    assert!(!catalog.jewel_types[0].conquerors[0].searchable);
    assert_eq!(catalog.jewel_types[4].seed_step, 20);
    let abyss_variants: Vec<_> = catalog.jewel_types[6..]
        .iter()
        .map(|kind| {
            (
                kind.conquerors[0].keystone.as_deref(),
                kind.conquerors[0].variant_text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        abyss_variants,
        [
            (Some("Overwhelming Hate"), "Tecrod (Overwhelming Hate)"),
            (Some("Weighted Exchange"), "Ulaman (Weighted Exchange)"),
            (
                Some("Reconstructed Essence"),
                "Kurgal (Reconstructed Essence)"
            ),
            (Some("The Loyal Few"), "Amanamu (The Loyal Few)"),
            (None, "Zorath"),
        ]
    );
    // Child expansion socket 29712 and Primalist Charm socket 99 are excluded; socket 10 picks the
    // nearest keystone (22, Iron Grip), while fixed sockets keep upstream area names even when a
    // keystone (10661, Iron Reflexes) sits inside Large radius of socket 54127.
    let tree = state.active_tree()?.ok_or("missing tree")?;
    let data = &state.game_data(Game::Poe1).ok_or("missing game data")?.data;
    assert!(
        timeless_radius_nodes_with(&TreeGeometry::new(tree), (data, tree), 54127).contains(&10661),
        "Iron Reflexes must be inside socket 54127 Large radius"
    );
    assert_eq!(catalog.sockets, expected_sockets());
    let ids: Vec<_> = catalog
        .searchable_mods
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "total_strength",
            "karui_notable_add_dexterity",
            "karui_notable_strength"
        ]
    );
    assert!(state.timeless_finder_catalog(12).is_err());
    Ok(())
}
