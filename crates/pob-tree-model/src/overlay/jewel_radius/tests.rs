//! Tests of the jewel radii and of the rings that a drawing shows for them.

use std::error::Error;

use pob_core::Game;
use pob_core::tree_annotations::JewelRadiusHighlight;

use super::{FixedJewelRadii, SocketRadius, jewel_radius_of, socket_radii};
use crate::layout::{NodeStyle, TreeGraph};
use crate::overlay::jewel_rings::{JewelRing, hex_color, jewel_rings};
use crate::overlay::test_radii::jewel_radii;
use crate::scene::{BuildMarks, NodeSet};
use crate::test_support::{graph, node};

/// A real `PoE` 1 outer cluster jewel socket of the tree.
const OUTER_SOCKET: u32 = 2491;
/// A real `PoE` 1 child socket under the outer socket. It keeps its tree id below 65536.
const CHILD_SOCKET: u32 = 10_532;
/// A synthetic `PoE` 1 child socket id, of a socket without a tree node.
const SYNTHETIC_SOCKET: u32 = 65_537;

const THREAD_OF_HOPE: &str = "Rarity: UNIQUE\nThread of Hope\nCrimson Jewel\nRadius: Variable\n+1";

fn poe2_fixed() -> FixedJewelRadii {
    FixedJewelRadii::new(Game::Poe2, Some(&jewel_radii(Game::Poe2)))
}

fn poe1_fixed() -> FixedJewelRadii {
    FixedJewelRadii::new(Game::Poe1, None)
}

fn full(outer: f64) -> SocketRadius {
    SocketRadius {
        inner: 0.0,
        outer,
        increased: false,
    }
}

fn tree(game: Game) -> TreeGraph {
    let socket = |id: u32, x: f64| node(id, NodeStyle::Socket, x, 0.0);
    let nodes = vec![
        socket(1, 1000.0),
        socket(2, 2000.0),
        node(3, NodeStyle::Notable, 3000.0, 0.0),
        socket(OUTER_SOCKET, 4000.0),
        socket(CHILD_SOCKET, 5000.0),
        socket(SYNTHETIC_SOCKET, 6000.0),
    ];
    graph(game, nodes, &[])
}

fn build(game: Game, cluster_sockets: &[u32]) -> BuildMarks {
    BuildMarks {
        cluster_sockets: cluster_sockets.iter().copied().collect(),
        radius_previews: jewel_radii(game),
        ..BuildMarks::default()
    }
}

/// The rings of the radius preview of socket 1.
fn previews(rings: &[(f64, &str)]) -> Result<Vec<JewelRing>, Box<dyn Error>> {
    rings
        .iter()
        .map(|&(outer, color)| {
            Ok(JewelRing {
                node_id: 1,
                inner: 0.0,
                outer,
                hovered: true,
                color: Some(hex_color(color).ok_or("not a color")?),
            })
        })
        .collect()
}

fn socketed(node_id: u32, (inner, outer): (f64, f64)) -> JewelRing {
    JewelRing {
        node_id,
        inner,
        outer,
        hovered: false,
        color: None,
    }
}

fn poe1_discs() -> Result<Vec<JewelRing>, Box<dyn Error>> {
    previews(&[
        (960.0, "#bb6600"),
        (1440.0, "#66ffcc"),
        (1800.0, "#2222cc"),
        (2400.0, "#c100ff"),
        (2880.0, "#0b9300"),
    ])
}

#[test]
fn reads_the_radius_line_of_the_jewel_text() {
    let poe1 = [
        ("Small", 960.0),
        ("Medium", 1440.0),
        ("Large", 1800.0),
        ("Very Large", 2400.0),
        ("Massive", 2880.0),
    ];
    for (size, radius) in poe1 {
        let text = format!("Rarity: UNIQUE\nX\nViridian Jewel\nRadius: {size}\n+1");
        assert_eq!(jewel_radius_of(&text, &poe1_fixed()), Some(radius));
    }
    let poe2 = [
        ("Small", 840.0),
        ("Medium", 966.0),
        ("Large", 1092.0),
        ("Very Large", 1260.0),
    ];
    for (size, radius) in poe2 {
        let text = format!("Rarity: UNIQUE\nX\nRuby\nRadius: {size}\n+1");
        assert_eq!(jewel_radius_of(&text, &poe2_fixed()), Some(radius));
    }
    let lioneye = "Rarity: UNIQUE\nLioneye's Fall\nImperial Bow\nRadius: Medium\n+1";
    assert_eq!(jewel_radius_of(lioneye, &poe1_fixed()), Some(1440.0));
}

#[test]
fn reads_no_radius_without_a_known_size() {
    let no_data = FixedJewelRadii::new(Game::Poe2, None);
    let ruby = "Rarity: UNIQUE\nX\nRuby\nRadius: Small\n+1";
    assert_eq!(jewel_radius_of(ruby, &no_data), None);
    let rare = "Rarity: RARE\nBrood Gem\nViridian Jewel\n+1 to all";
    assert_eq!(jewel_radius_of(rare, &poe1_fixed()), None);
    assert_eq!(jewel_radius_of("Radius: Huge", &poe1_fixed()), None);
    // `PoE` 2 has no Massive radius.
    assert_eq!(jewel_radius_of("Radius: Massive", &poe2_fixed()), None);
}

#[test]
fn reads_the_fixed_radii_of_the_game_data() {
    let fixed = poe2_fixed();
    let labels = [
        "Small",
        "Medium",
        "Large",
        "Very Large",
        "Massive",
        "Variable",
    ];
    let radii: Vec<_> = labels.iter().map(|label| fixed.get(label)).collect();
    let expected = [
        Some(840.0),
        Some(966.0),
        Some(1092.0),
        Some(1260.0),
        None,
        None,
    ];
    assert_eq!(radii, expected);
}

#[test]
fn maps_the_sockets_to_the_radius_of_their_jewel() {
    let none = NodeSet::default();
    let jewels = [(1, "Radius: Medium"), (2, "no radius")];
    let poe1 = socket_radii(Game::Poe1, jewels, &none, &poe1_fixed(), None);
    assert_eq!(poe1, [(1, full(1440.0))]);
    let poe2 = socket_radii(Game::Poe2, jewels, &none, &poe2_fixed(), None);
    assert_eq!(poe2, [(1, full(966.0))]);
}

#[test]
fn gives_no_ring_from_the_jewel_text_in_a_poe1_cluster_child_socket() {
    let clusters: NodeSet = [CHILD_SOCKET].into_iter().collect();
    let jewels = [OUTER_SOCKET, CHILD_SOCKET, SYNTHETIC_SOCKET].map(|id| (id, "Radius: Medium"));
    let radii = socket_radii(Game::Poe1, jewels, &clusters, &poe1_fixed(), None);
    assert_eq!(radii, [(OUTER_SOCKET, full(1440.0))]);
}

#[test]
fn takes_only_the_rings_of_the_engine_of_an_evaluated_build() {
    let highlight = JewelRadiusHighlight {
        socket_id: 1,
        item_name: "Thread of Hope".to_owned(),
        inner_radius: 1320.0,
        outer_radius: 1680.0,
        increased: false,
        affected_nodes: vec![3],
    };
    let none = NodeSet::default();
    let jewels = [(1, "Radius: Variable"), (2, "Radius: Large")];
    let highlights = [highlight];
    let rings = socket_radii(Game::Poe1, jewels, &none, &poe1_fixed(), Some(&highlights));
    let ring = SocketRadius {
        inner: 1320.0,
        ..full(1680.0)
    };
    assert_eq!(rings, [(1, ring)]);
    let empty = socket_radii(Game::Poe2, jewels, &none, &poe2_fixed(), Some(&[]));
    assert_eq!(empty, []);
}

#[test]
fn previews_every_full_disc_in_its_color_on_a_hovered_socket() -> Result<(), Box<dyn Error>> {
    let poe1 = jewel_rings(&tree(Game::Poe1), &build(Game::Poe1, &[]), Some(1));
    assert_eq!(poe1, poe1_discs()?);
    let poe2 = jewel_rings(&tree(Game::Poe2), &build(Game::Poe2, &[]), Some(1));
    let expected = previews(&[
        (840.0, "#bb6600"),
        (966.0, "#66ffcc"),
        (1092.0, "#2222cc"),
        (1260.0, "#c100ff"),
    ])?;
    assert_eq!(poe2, expected);
    Ok(())
}

#[test]
fn previews_both_edges_of_each_ring_of_a_variable_jewel() -> Result<(), Box<dyn Error>> {
    let mut marks = build(Game::Poe1, &[]);
    marks.socket_jewels.insert(1, THREAD_OF_HOPE.to_owned());
    let rings = jewel_rings(&tree(Game::Poe1), &marks, Some(1));
    let expected = previews(&[
        (1320.0, "#d35400"),
        (960.0, "#d35400"),
        (1680.0, "#66ffcc"),
        (1320.0, "#66ffcc"),
        (2040.0, "#2222cc"),
        (1680.0, "#2222cc"),
        (2400.0, "#c100ff"),
        (2040.0, "#c100ff"),
        (2880.0, "#0b9300"),
        (2400.0, "#0b9300"),
    ])?;
    assert_eq!(rings, expected);
    let mut marks = build(Game::Poe2, &[]);
    marks.socket_jewels.insert(1, THREAD_OF_HOPE.to_owned());
    let poe2 = jewel_rings(&tree(Game::Poe2), &marks, Some(1));
    assert_eq!(poe2.len(), 16);
    let last = previews(&[(1764.0, "#0099ff"), (1512.0, "#0099ff")])?;
    assert_eq!(poe2.get(14..), Some(last.as_slice()));
    Ok(())
}

#[test]
fn previews_the_increased_discs_of_an_increased_radius() -> Result<(), Box<dyn Error>> {
    let mut marks = build(Game::Poe2, &[]);
    let increased = SocketRadius {
        increased: true,
        ..full(1176.0)
    };
    marks.jewel_radii.push((1, increased));
    let rings = jewel_rings(&tree(Game::Poe2), &marks, Some(1));
    let mut expected = previews(&[
        (1176.0, "#bb6600"),
        (1352.4, "#66ffcc"),
        (1528.8, "#2222cc"),
        (1764.0, "#c100ff"),
    ])?;
    expected.push(socketed(1, (0.0, 1176.0)));
    assert_eq!(rings, expected);
    Ok(())
}

#[test]
fn draws_the_jewel_rings_over_the_preview() -> Result<(), Box<dyn Error>> {
    let mut marks = build(Game::Poe1, &[]);
    let ring = SocketRadius {
        inner: 1320.0,
        ..full(2400.0)
    };
    marks.jewel_radii = vec![(1, full(960.0)), (2, ring)];
    let rings = jewel_rings(&tree(Game::Poe1), &marks, Some(1));
    let mut expected = poe1_discs()?;
    expected.extend([socketed(1, (0.0, 960.0)), socketed(2, (1320.0, 2400.0))]);
    assert_eq!(rings, expected);
    Ok(())
}

#[test]
fn previews_nothing_without_radii_off_a_socket_or_on_a_cluster_child_socket() {
    let poe1 = tree(Game::Poe1);
    let no_radii = BuildMarks::default();
    assert_eq!(jewel_rings(&poe1, &no_radii, Some(1)), []);
    assert_eq!(jewel_rings(&poe1, &build(Game::Poe1, &[]), Some(3)), []);
    let clusters = build(Game::Poe1, &[CHILD_SOCKET]);
    assert_eq!(jewel_rings(&poe1, &clusters, Some(CHILD_SOCKET)), []);
    assert_eq!(jewel_rings(&poe1, &clusters, Some(SYNTHETIC_SOCKET)), []);
    assert_eq!(jewel_rings(&poe1, &clusters, Some(OUTER_SOCKET)).len(), 5);
}
