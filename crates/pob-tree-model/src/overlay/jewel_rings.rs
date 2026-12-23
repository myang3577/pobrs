//! The jewel radius rings that a drawing shows: the radius preview of the hovered socket and the
//! ring of each socketed jewel.

use pob_data_gen::game_data::JewelRadiusDef;

use super::jewel_radius::{is_cluster_child_socket, is_variable_jewel};
use crate::color::Rgba;
use crate::layout::{NodeStyle, TreeGraph};
use crate::scene::BuildMarks;

/// A jewel radius ring around a socket, in tree units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct JewelRing {
    /// The socket.
    pub(crate) node_id: u32,
    /// The inner radius. 0 for a full disc.
    pub(crate) inner: f64,
    /// The outer radius.
    pub(crate) outer: f64,
    /// The ring is a part of the radius preview of the hovered socket.
    pub(crate) hovered: bool,
    /// The color of a ring of the radius preview. `None` for the ring of a jewel, and for a
    /// preview color that does not read as `#rrggbb`.
    pub(crate) color: Option<Rgba>,
}

/// The color of `#rrggbb` text.
pub(crate) fn hex_color(text: &str) -> Option<Rgba> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some(Rgba::rgb(channel(0)?, channel(2)?, channel(4)?))
}

/// The radius preview of a hovered socket, in upstream `data.jewelRadii` order, as upstream
/// `PassiveTreeView.lua` draws it: `(radius, color)`. A `Variable` jewel shows the outer and the
/// inner edge of each ring. Another jewel, or an empty socket, shows each full disc, and the
/// increased discs only for an increased radius.
pub(crate) fn preview_rings(
    radii: &[JewelRadiusDef],
    variable: bool,
    increased: bool,
) -> Vec<(f64, &str)> {
    let mut rings = Vec::new();
    for radius in radii {
        let color = radius.color.as_str();
        if variable {
            if radius.inner > 0.0 {
                rings.push((radius.outer, color));
                rings.push((radius.inner, color));
            }
        } else if radius.inner <= 0.0 && radius.is_increased() == increased {
            rings.push((radius.outer, color));
        }
    }
    rings
}

/// The radius preview of the hovered socket. A cluster child socket shows none.
fn hover_rings(graph: &TreeGraph, build: &BuildMarks, hover: Option<u32>) -> Vec<JewelRing> {
    let Some(id) = hover else {
        return Vec::new();
    };
    let is_socket = graph
        .node(id)
        .is_some_and(|node| node.kind == NodeStyle::Socket);
    if !is_socket || is_cluster_child_socket(graph.game(), &build.cluster_sockets, id) {
        return Vec::new();
    }
    let increased = build
        .jewel_radii
        .iter()
        .any(|(socket, radius)| *socket == id && radius.increased);
    let variable = build
        .socket_jewels
        .get(&id)
        .is_some_and(|text| is_variable_jewel(text));
    preview_rings(&build.radius_previews, variable, increased)
        .into_iter()
        .map(|(radius, color)| JewelRing {
            node_id: id,
            inner: 0.0,
            outer: radius,
            hovered: true,
            color: hex_color(color),
        })
        .collect()
}

/// The rings to draw, in drawing order: the radius preview of the hovered socket first, then
/// the ring of each socket with a radius jewel, so that it is on top, as in upstream
/// `PassiveTreeView.lua`.
pub(crate) fn jewel_rings(
    graph: &TreeGraph,
    build: &BuildMarks,
    hover: Option<u32>,
) -> Vec<JewelRing> {
    let mut rings = hover_rings(graph, build, hover);
    rings.extend(
        build
            .jewel_radii
            .iter()
            .map(|&(node_id, radius)| JewelRing {
                node_id,
                inner: radius.inner,
                outer: radius.outer,
                hovered: false,
                color: None,
            }),
    );
    rings
}
