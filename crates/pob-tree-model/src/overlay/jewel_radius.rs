//! The radii of the jewels in the sockets.

use pob_core::Game;
use pob_core::tree_annotations::JewelRadiusHighlight;
use pob_data_gen::game_data::JewelRadiusDef;

use crate::scene::NodeSet;

/// The radius of the jewel in a socket, in tree units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SocketRadius {
    /// The inner radius of the ring. 0 for a full disc.
    pub inner: f64,
    /// The outer radius.
    pub outer: f64,
    /// An increased radius (`PoE` 2 upgraded Time-Lost jewel).
    pub increased: bool,
}

/// The `PoE` 1 fixed jewel radii by size label, in tree units (upstream `Data.lua`
/// `jewelRadii`).
const POE1_FIXED_RADII: [(&str, f64); 5] = [
    ("Small", 960.0),
    ("Medium", 1440.0),
    ("Large", 1800.0),
    ("Very Large", 2400.0),
    ("Massive", 2880.0),
];

/// The size labels that the `Radius:` line of a jewel can have.
const SIZE_LABELS: [&str; 5] = ["Small", "Medium", "Large", "Very Large", "Massive"];

/// The label of a jewel whose ring the engine calculates, such as Thread of Hope.
const VARIABLE_LABEL: &str = "Variable";

/// The first synthetic node id of the `PoE` 1 cluster jewel nodes (upstream `PassiveSpec.lua`).
pub const CLUSTER_NODE_ID_MIN: u32 = 65_536;

/// The fixed jewel radii by size label, in tree units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FixedJewelRadii {
    by_label: Vec<(String, f64)>,
}

impl FixedJewelRadii {
    /// The fixed radii of `radii`: the full discs that are not increased. Without the radii of
    /// the game data, `PoE` 1 keeps the upstream radii and `PoE` 2 has none.
    #[must_use]
    pub fn new(game: Game, radii: Option<&[JewelRadiusDef]>) -> Self {
        let by_label = match radii {
            Some(radii) => radii
                .iter()
                .filter(|radius| radius.inner <= 0.0 && !radius.increased)
                .map(|radius| (radius.label.clone(), radius.outer))
                .collect(),
            None if game == Game::Poe1 => POE1_FIXED_RADII
                .iter()
                .map(|&(label, radius)| (label.to_owned(), radius))
                .collect(),
            None => Vec::new(),
        };
        Self { by_label }
    }

    /// The radius of the size `label`. The last radius of a label wins.
    #[must_use]
    pub fn get(&self, label: &str) -> Option<f64> {
        self.by_label
            .iter()
            .rev()
            .find(|(known, _)| known == label)
            .map(|&(_, radius)| radius)
    }
}

/// The labels of the `Radius:` lines of jewel text, in line order.
fn radius_labels(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|line| {
        Some(
            line.trim_end()
                .strip_prefix("Radius:")?
                .trim_start_matches(char::is_whitespace),
        )
    })
}

/// The radius of a jewel from its item text. `None` when the text has no fixed size label of
/// `fixed`.
#[must_use]
pub fn jewel_radius_of(text: &str, fixed: &FixedJewelRadii) -> Option<f64> {
    let label = radius_labels(text).find(|label| SIZE_LABELS.contains(label))?;
    fixed.get(label)
}

/// Whether the jewel text has the `Variable` radius of upstream `jewelRadiusLabel`.
#[must_use]
pub fn is_variable_jewel(text: &str) -> bool {
    radius_labels(text).any(|label| label == VARIABLE_LABEL)
}

/// Whether a socket is a `PoE` 1 cluster jewel child socket. A jewel in it has no radius, as in
/// upstream `PassiveTreeView.lua`. Mounted child sockets keep their tree ids, so
/// `cluster_sockets` lists them. The id bound catches the synthetic ids of child sockets without
/// a tree node.
#[must_use]
pub fn is_cluster_child_socket(game: Game, cluster_sockets: &NodeSet, id: u32) -> bool {
    game == Game::Poe1 && (cluster_sockets.contains(&id) || id >= CLUSTER_NODE_ID_MIN)
}

/// The radius of the jewel in each socket, in `jewels` order. Sockets without a radius are left
/// out. `jewels` gives the socket node id and the item text of each socketed jewel.
///
/// The rings of the engine (`highlights`) win when present: only the engine knows variable
/// rings, such as Thread of Hope, and the sockets whose jewels have no effect, such as cluster
/// child sockets, inactive weapon set sockets, and jewels over their limit. Without an
/// evaluated build, the radius in the jewel text gives the rings.
#[must_use]
pub fn socket_radii<'a>(
    game: Game,
    jewels: impl IntoIterator<Item = (u32, &'a str)>,
    cluster_sockets: &NodeSet,
    fixed: &FixedJewelRadii,
    highlights: Option<&[JewelRadiusHighlight]>,
) -> Vec<(u32, SocketRadius)> {
    if let Some(highlights) = highlights {
        return highlights
            .iter()
            .map(|highlight| {
                let radius = SocketRadius {
                    inner: highlight.inner_radius,
                    outer: highlight.outer_radius,
                    increased: highlight.increased,
                };
                (highlight.socket_id, radius)
            })
            .collect();
    }
    jewels
        .into_iter()
        .filter(|&(id, _)| !is_cluster_child_socket(game, cluster_sockets, id))
        .filter_map(|(id, text)| {
            let radius = SocketRadius {
                inner: 0.0,
                outer: jewel_radius_of(text, fixed)?,
                increased: false,
            };
            Some((id, radius))
        })
        .collect()
}

#[cfg(test)]
mod tests;
