//! The connector state, the connector art name, and the art of each key.

use pob_core::Game;

use super::super::connector::ConnectorState;
use super::{ArtFixture, LINE_SHEET, TestResult, ascendancy_node, close, poe1_art};
use crate::art::{Sprite, TreeArt};
use crate::geometry::Size;
use crate::layout::{GraphNode, NodeStyle};
use crate::test_support::node;

/// The `PoE` 2 connector images of the main tree and of the ascendancies.
const POE2_IMAGES: &[(&str, &str)] = &[
    (
        "CharacterAscendancyLineConnectorActive",
        "tree/orbits/CharacterAscendancy_orbit_intermediateactive0.png",
    ),
    (
        "CharacterAscendancyOrbit2Active",
        "tree/orbits/CharacterAscendancy_orbit_intermediateactive8.png",
    ),
    (
        "CharacterLineConnectorNormal",
        "tree/orbits/Character_orbit_normal0.png",
    ),
    (
        "CharacterOrbit7Active",
        "tree/orbits/Character_orbit_intermediateactive7.png",
    ),
    (
        "CharacterPlannedLineConnectorActive",
        "tree/orbits/CharacterPlanned_orbit_intermediateactive0.png",
    ),
    (
        "CharacterPlannedOrbit3Normal",
        "tree/orbits/CharacterPlanned_orbit_normal3.png",
    ),
];

/// The tree connector art names of the `PoE` 2 0.4 trees.
const POE2_CONNECTION_ART: &[(&str, &str)] = &[
    ("ascendancy", "CharacterAscendancy"),
    ("default", "Character"),
];

fn poe2_art(loaded: Option<Size>) -> Result<TreeArt, Box<dyn std::error::Error>> {
    ArtFixture {
        images: POE2_IMAGES,
        connection_art: POE2_CONNECTION_ART,
        loaded,
        ..ArtFixture::new(Game::Poe2)
    }
    .build()
}

/// The image path of the connector art.
fn path_of(art: &TreeArt, found: Option<(Sprite, Size)>) -> Option<&str> {
    art.image_path(found?.0.image)
}

#[test]
fn makes_a_connector_active_only_when_both_ends_are_allocated() {
    assert_eq!(
        [
            ConnectorState::of(true, true),
            ConnectorState::of(true, false),
            ConnectorState::of(false, true),
            ConnectorState::of(false, false),
        ],
        [
            ConnectorState::Active,
            ConnectorState::Normal,
            ConnectorState::Normal,
            ConnectorState::Normal,
        ]
    );
}

#[test]
fn uses_the_art_of_an_end_node_before_the_art_of_the_tree() -> TestResult {
    let art = poe2_art(Some(Size::new(160.0, 160.0)))?;
    let planned = GraphNode {
        connection_art: Some("CharacterPlanned".to_owned()),
        ..node(1, NodeStyle::Normal, 0.0, 0.0)
    };
    let plain = node(2, NodeStyle::Normal, 0.0, 0.0);
    let lich = ascendancy_node(3, "Lich", 0.0);
    assert_eq!(art.connector_art_name(&planned, &plain), "CharacterPlanned");
    assert_eq!(art.connector_art_name(&plain, &planned), "CharacterPlanned");
    assert_eq!(art.connector_art_name(&plain, &plain), "Character");
    assert_eq!(art.connector_art_name(&lich, &lich), "CharacterAscendancy");
    // Trees before `PoE` 2 0.4 have no connector art names.
    let older = ArtFixture::new(Game::Poe2).build()?;
    assert_eq!(older.connector_art_name(&lich, &plain), "");
    Ok(())
}

#[test]
fn finds_the_orbit_number_of_a_radius() -> TestResult {
    let poe1 = poe1_art()?;
    let poe2 = poe2_art(None)?;
    assert_eq!(
        [poe1.orbit_index(82.0), poe1.orbit_index(846.0)],
        [Some(1), Some(6)]
    );
    assert_eq!(poe1.orbit_index(164.0), Some(2));
    assert_eq!(
        [
            poe2.orbit_index(251.0),
            poe2.orbit_index(1322.0),
            poe1.orbit_index(251.0),
            poe1.orbit_index(0.0),
        ],
        [Some(7), Some(9), None, None]
    );
    Ok(())
}

#[test]
fn finds_the_poe2_connector_images_of_the_main_tree_and_the_ascendancies() -> TestResult {
    let art = poe2_art(Some(Size::new(160.0, 160.0)))?;
    assert_eq!(
        path_of(&art, art.straight_connector("CharacterPlanned", "Active")),
        Some("tree/orbits/CharacterPlanned_orbit_intermediateactive0.png")
    );
    assert_eq!(
        path_of(&art, art.orbit_connector("CharacterPlanned", 3, "Normal")),
        Some("tree/orbits/CharacterPlanned_orbit_normal3.png")
    );
    assert_eq!(art.straight_connector("CharacterPlanned", "Normal"), None);
    assert_eq!(
        path_of(&art, art.straight_connector("Character", "Normal")),
        Some("tree/orbits/Character_orbit_normal0.png")
    );
    assert_eq!(
        path_of(
            &art,
            art.straight_connector("CharacterAscendancy", "Active")
        ),
        Some("tree/orbits/CharacterAscendancy_orbit_intermediateactive0.png")
    );
    assert_eq!(
        path_of(&art, art.orbit_connector("Character", 7, "Active")),
        Some("tree/orbits/Character_orbit_intermediateactive7.png")
    );
    assert_eq!(
        path_of(
            &art,
            art.orbit_connector("CharacterAscendancy", 2, "Active")
        ),
        Some("tree/orbits/CharacterAscendancy_orbit_intermediateactive8.png")
    );
    Ok(())
}

#[test]
fn sizes_poe2_connector_images_in_tree_units_once_they_load() -> TestResult {
    let art = poe2_art(Some(Size::new(176.0, 40.0)))?;
    let (sprite, size) = art
        .orbit_connector("Character", 7, "Active")
        .ok_or("no orbit art")?;
    assert_eq!(size, Size::new(176.0, 40.0));
    assert_eq!((sprite.rect.width, sprite.rect.height), (176.0, 40.0));
    let pending = poe2_art(None)?;
    assert_eq!(pending.straight_connector("Character", "Normal"), None);
    Ok(())
}

#[test]
fn sizes_poe1_line_sheet_sprites_at_the_upstream_scales() -> TestResult {
    let art = poe1_art()?;
    let (straight, size) = art
        .straight_connector("Character", "Active")
        .ok_or("no straight art")?;
    assert_eq!(art.image_path(straight.image), Some(LINE_SHEET));
    assert!(close(size.width, 550.0 * 1.33) && close(size.height, 13.0 * 2.66));
    let (orbit, size) = art
        .orbit_connector("Character", 2, "Intermediate")
        .ok_or("no orbit art")?;
    assert!(close(orbit.rect.y, 1580.0) && close(size.width, 70.0 * 2.66));
    Ok(())
}

#[test]
fn falls_back_to_a_standalone_poe1_line_image() -> TestResult {
    let art = ArtFixture {
        images: &[("LineConnectorNormal", "ui/tree/LineConnectorNormal.png")],
        ..ArtFixture::new(Game::Poe1)
    }
    .build()?;
    assert_eq!(
        path_of(&art, art.straight_connector("Character", "Normal")),
        Some("ui/tree/LineConnectorNormal.png")
    );
    Ok(())
}

#[test]
fn keeps_the_sheet_thickness_of_poe1_straight_lines_of_a_downscaled_sheet() -> TestResult {
    let art = ArtFixture {
        line: &[
            ("LineConnectorNormal", [0, 562], [550, 13]),
            ("Orbit2Normal", [479, 1029], [70, 70]),
        ],
        ..ArtFixture::new(Game::Poe1)
    }
    .build_with(|line| {
        for (key, original) in [
            ("LineConnectorNormal", [600, 20]),
            ("Orbit2Normal", [80, 80]),
        ] {
            if let Some(rect) = line.get_mut(key) {
                rect.orig_w = Some(original[0]);
                rect.orig_h = Some(original[1]);
            }
        }
    })?;
    let (_, straight) = art
        .straight_connector("Character", "Normal")
        .ok_or("no straight art")?;
    let (_, orbit) = art
        .orbit_connector("Character", 2, "Normal")
        .ok_or("no orbit art")?;
    assert!(close(straight.width, 600.0 * 1.33) && close(straight.height, 13.0 * 2.66));
    assert!(close(orbit.width, 80.0 * 2.66) && close(orbit.height, 80.0 * 2.66));
    Ok(())
}

#[test]
fn has_no_poe1_sheet_art_before_the_sheet_loads() -> TestResult {
    let art = ArtFixture {
        line: super::POE1_LINE,
        loaded: None,
        ..ArtFixture::new(Game::Poe1)
    }
    .build()?;
    assert_eq!(art.straight_connector("", "Normal"), None);
    assert_eq!(art.orbit_connector("", 2, "Normal"), None);
    Ok(())
}
