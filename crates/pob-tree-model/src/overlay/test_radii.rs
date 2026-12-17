//! The jewel radii of the game data, as test fixtures.

use pob_core::Game;
use pob_data_gen::game_data::JewelRadiusDef;

fn radius(label: &str, (inner, outer): (f64, f64), color: &str) -> JewelRadiusDef {
    JewelRadiusDef {
        label: label.to_owned(),
        inner,
        outer,
        color: color.to_owned(),
        increased: false,
    }
}

/// A `PoE` 2 radius of upgraded Time-Lost jewels.
fn increased(label: &str, outer: f64, color: &str) -> JewelRadiusDef {
    JewelRadiusDef {
        increased: true,
        ..radius(&format!("Increased {label}"), (0.0, outer), color)
    }
}

/// Upstream `PoE` 1 `data.jewelRadii["3_16"]`, and `PoE` 2 `data.jewelRadii["0_1"]` with
/// `PassiveTreeJewelDistanceMultiplier` (0.84).
pub(crate) fn jewel_radii(game: Game) -> Vec<JewelRadiusDef> {
    match game {
        Game::Poe1 => vec![
            radius("Small", (0.0, 960.0), "#bb6600"),
            radius("Medium", (0.0, 1440.0), "#66ffcc"),
            radius("Large", (0.0, 1800.0), "#2222cc"),
            radius("Very Large", (0.0, 2400.0), "#c100ff"),
            radius("Massive", (0.0, 2880.0), "#0b9300"),
            radius("Variable", (960.0, 1320.0), "#d35400"),
            radius("Variable", (1320.0, 1680.0), "#66ffcc"),
            radius("Variable", (1680.0, 2040.0), "#2222cc"),
            radius("Variable", (2040.0, 2400.0), "#c100ff"),
            radius("Variable", (2400.0, 2880.0), "#0b9300"),
        ],
        Game::Poe2 => vec![
            radius("Small", (0.0, 840.0), "#bb6600"),
            radius("Medium", (0.0, 966.0), "#66ffcc"),
            radius("Large", (0.0, 1092.0), "#2222cc"),
            radius("Very Large", (0.0, 1260.0), "#c100ff"),
            radius("Variable", (546.0, 798.0), "#d35400"),
            radius("Variable", (672.0, 924.0), "#66ffcc"),
            radius("Variable", (798.0, 1050.0), "#2222cc"),
            radius("Variable", (924.0, 1176.0), "#c100ff"),
            radius("Variable", (1050.0, 1302.0), "#0b9300"),
            radius("Variable", (1176.0, 1428.0), "#ffcc00"),
            radius("Variable", (1386.0, 1638.0), "#ff6600"),
            radius("Variable", (1512.0, 1764.0), "#0099ff"),
            increased("Small", 1176.0, "#bb6600"),
            increased("Medium", 1352.4, "#66ffcc"),
            increased("Large", 1528.8, "#2222cc"),
            increased("Very Large", 1764.0, "#c100ff"),
        ],
    }
}
