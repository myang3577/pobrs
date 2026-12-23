//! The exported jewel radii of both games, for test bundles.

use pob_core::Game;
use serde_json::{Value, json};

/// The exported jewel radii: `PoE` 1 `data.jewelRadii["3_16"]` and `PoE` 2
/// `data.jewelRadii["0_1"]`, with `PassiveTreeJewelDistanceMultiplier` (1.2 and 0.84).
#[must_use]
pub fn jewel_radii(game: Game) -> Value {
    let radius = |label: &str, size: &str, (inner, outer): (f64, f64), color: &str| {
        json!({"label": label, "size": size, "inner": inner, "outer": outer, "color": color,
            "increased_percent": label.starts_with("Increased ").then_some(40)})
    };
    let disc = |size: &str, outer, color| radius(size, size, (0.0, outer), color);
    let ring = |size: &str, ring, color| radius("Variable", size, ring, color);
    let increased =
        |size: &str, outer, color| radius(&format!("Increased {size}"), size, (0.0, outer), color);
    Value::Array(match game {
        Game::Poe1 => vec![
            disc("Small", 960.0, "#bb6600"),
            disc("Medium", 1440.0, "#66ffcc"),
            disc("Large", 1800.0, "#2222cc"),
            disc("Very Large", 2400.0, "#c100ff"),
            disc("Massive", 2880.0, "#0b9300"),
            ring("Small", (960.0, 1320.0), "#d35400"),
            ring("Medium", (1320.0, 1680.0), "#66ffcc"),
            ring("Large", (1680.0, 2040.0), "#2222cc"),
            ring("Very Large", (2040.0, 2400.0), "#c100ff"),
            ring("Massive", (2400.0, 2880.0), "#0b9300"),
        ],
        Game::Poe2 => vec![
            disc("Small", 840.0, "#bb6600"),
            disc("Medium", 966.0, "#66ffcc"),
            disc("Large", 1092.0, "#2222cc"),
            disc("Very Large", 1260.0, "#c100ff"),
            ring("Very Small", (546.0, 798.0), "#d35400"),
            ring("Small", (672.0, 924.0), "#66ffcc"),
            ring("Medium-Small", (798.0, 1050.0), "#2222cc"),
            ring("Medium", (924.0, 1176.0), "#c100ff"),
            ring("Medium-Large", (1050.0, 1302.0), "#0b9300"),
            ring("Large", (1176.0, 1428.0), "#ffcc00"),
            ring("Very Large", (1386.0, 1638.0), "#ff6600"),
            ring("Massive", (1512.0, 1764.0), "#0099ff"),
            increased("Small", 1176.0, "#bb6600"),
            increased("Medium", 1352.4, "#66ffcc"),
            increased("Large", 1528.8, "#2222cc"),
            increased("Very Large", 1764.0, "#c100ff"),
        ],
    })
}
