//! The node colors of the power heatmap.

use pob_build::{NodePowerEntry, NodePowerResult};
use rustc_hash::FxHashMap;

use crate::color::Rgba;
use crate::layout::TreeGraph;

/// The color of a node without a gain.
const NO_GAIN: Rgba = Rgba::rgb(0, 0, 0);
// Okabe–Ito orange and sky blue stay distinct with protanopia or deuteranopia.
const ORANGE_RGB: [f64; 3] = [230.0, 159.0, 0.0];
const BLUE_RGB: [f64; 3] = [86.0, 180.0, 233.0];
/// Above this brightness of both gains, brighten the overlap toward white.
const DUAL_MIX_THRESHOLD: f64 = 0.5;
/// The steps of brightness. The painter keeps a copy of the art for each color.
const BRIGHTNESS_STEPS: f64 = 32.0;

/// The power heatmap: the color that multiplies the art of each unallocated node, as upstream
/// `showHeatMap` (`PassiveTreeView.lua`). A brighter node has a larger gain.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PowerHeatmap {
    /// The color of each node with a gain.
    colors: FxHashMap<u32, Rgba>,
}

impl PowerHeatmap {
    /// The heatmap of `result` on `graph`. The gain of one stat shows blue. Offense shows orange
    /// and defense blue, and both together blend.
    #[must_use]
    pub fn new(result: &NodePowerResult, graph: &TreeGraph) -> Self {
        // One stat uses the defense channel, so that a gain is blue.
        let gains_of = |entry: &NodePowerEntry| match entry.defense {
            Some(defense) => [gain(entry.power), gain(defense)],
            None => [0.0, gain(entry.power)],
        };
        let mut gains: FxHashMap<u32, [f64; 2]> = FxHashMap::default();
        let mut max = [0.0_f64; 2];
        for entry in result.entries.iter().filter(|entry| !entry.allocated) {
            let new = gains_of(entry);
            // A mastery has an entry for each effect, and shows its best one.
            let best = gains.entry(entry.node_id).or_default();
            *best = [best[0].max(new[0]), best[1].max(new[1])];
            if sets_scale(entry, graph) {
                max = [max[0].max(new[0]), max[1].max(new[1])];
            }
        }
        let colors = gains
            .into_iter()
            .map(|(id, [offense, defense])| {
                let color = blend(brightness(offense, max[0]), brightness(defense, max[1]));
                (id, color)
            })
            .filter(|&(_, color)| color != NO_GAIN)
            .collect();
        Self { colors }
    }

    /// The color of the unallocated node `id`: black without a gain.
    #[must_use]
    pub fn color(&self, id: u32) -> Rgba {
        self.colors.get(&id).copied().unwrap_or(NO_GAIN)
    }
}

/// `value` as a gain: 0 for a loss and for a value that is not finite.
fn gain(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Whether the gain of `entry` can be the brightest of the scale. Upstream leaves out the
/// ascendancies and the nodes that no path reaches (`CalcsTab:PowerBuilder`).
fn sets_scale(entry: &NodePowerEntry, graph: &TreeGraph) -> bool {
    entry.points.is_some()
        && graph
            .node(entry.node_id)
            .is_some_and(|node| node.ascendancy_name.is_none())
}

/// The brightness of `gain`, `0.0..=1.0`. Only a gain of at least `max` has the full brightness,
/// and each gain has at least one step. Upstream reaches it at two thirds of `max`, which hides
/// the best node.
fn brightness(gain: f64, max: f64) -> f64 {
    if gain <= 0.0 {
        return 0.0;
    }
    if gain >= max {
        return 1.0;
    }
    ((gain / max).sqrt() * BRIGHTNESS_STEPS).floor().max(1.0) / BRIGHTNESS_STEPS
}

/// The color of the brightness of the offense (orange) and of the defense (blue).
fn blend(offense: f64, defense: f64) -> Rgba {
    let overlap = (offense.min(defense) - DUAL_MIX_THRESHOLD).max(0.0);
    let channel = |index: usize| {
        let mixed = (offense * ORANGE_RGB[index] + defense * BLUE_RGB[index]).min(255.0);
        byte(mixed + (255.0 - mixed) * overlap)
    };
    Rgba::rgb(channel(0), channel(1), channel(2))
}

/// The 8-bit channel of a value of `0.0..=255.0`, rounded.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and clamped to the range of a byte"
)]
fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests;
