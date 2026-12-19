//! The ring colors of the power heatmap.

use pob_build::{NodePowerResult, PowerMetric};
use rustc_hash::FxHashMap;

use crate::color::Rgba;

/// The color of a zero delta.
const NEUTRAL: Rgba = Rgba::rgb(184, 190, 201);
const NEUTRAL_RGB: [f64; 3] = [184.0, 190.0, 201.0];
// Okabe–Ito orange and sky blue stay distinct with protanopia or deuteranopia.
const ORANGE_RGB: [f64; 3] = [230.0, 159.0, 0.0];
const BLUE_RGB: [f64; 3] = [86.0, 180.0, 233.0];
/// The share of the end color of the smallest non-zero delta, so that it differs from zero.
const MIN_STRENGTH: f64 = 0.35;
/// Upstream boosts each channel of the dual heatmap before its square root.
const DUAL_CHANNEL_BOOST: f64 = 1.5;
/// Above this strength on both channels, brighten the overlap toward white.
const DUAL_MIX_THRESHOLD: f64 = 0.5;

/// The 8-bit channel of a share of `0.0..=255.0`, rounded.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and clamped to the range of a byte"
)]
fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn mix(from: [f64; 3], to: [f64; 3], share: f64) -> Rgba {
    let channel = |index: usize| byte(from[index] + (to[index] - from[index]) * share);
    Rgba::rgb(channel(0), channel(1), channel(2))
}

/// The color of `delta` on a scale symmetric about zero: orange below, neutral at zero, and blue
/// above, at full strength for `max_abs_delta`. `None` for a delta that is not finite.
#[must_use]
pub fn power_color(delta: f64, max_abs_delta: f64) -> Option<Rgba> {
    if !delta.is_finite() || !max_abs_delta.is_finite() {
        return None;
    }
    if delta == 0.0 || max_abs_delta <= 0.0 {
        return Some(NEUTRAL);
    }
    let strength = MIN_STRENGTH + (1.0 - MIN_STRENGTH) * (delta.abs() / max_abs_delta).min(1.0);
    let end = if delta > 0.0 { BLUE_RGB } else { ORANGE_RGB };
    Some(mix(NEUTRAL_RGB, end, strength))
}

/// The ring color of each node with a finite score, in `scores` order. The scale ends at the
/// largest finite absolute score.
#[must_use]
pub fn power_colors(scores: &[(u32, f64)]) -> Vec<(u32, Rgba)> {
    let max_abs = scores
        .iter()
        .map(|&(_, score)| score.abs())
        .filter(|score| score.is_finite())
        .fold(0.0, f64::max);
    scores
        .iter()
        .filter_map(|&(id, score)| Some((id, power_color(score, max_abs)?)))
        .collect()
}

fn dual_channel(score: f64, max: f64) -> f64 {
    if score <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    (score / max * DUAL_CHANNEL_BOOST).sqrt()
}

/// The color of the dual Offense (orange) and Defense (blue) heatmap. `max` holds the largest
/// offense and defense gains. `None` without a gain or for a value that is not finite.
#[must_use]
pub fn dual_power_color(offense: f64, defense: f64, max: (f64, f64)) -> Option<Rgba> {
    let values = [offense, defense, max.0, max.1];
    if !values.iter().all(|value| value.is_finite()) {
        return None;
    }
    let offense = dual_channel(offense, max.0).min(1.0);
    let defense = dual_channel(defense, max.1).min(1.0);
    if offense <= 0.0 && defense <= 0.0 {
        return None;
    }
    let overlap = (offense.min(defense) - DUAL_MIX_THRESHOLD).max(0.0);
    let channel = |index: usize| {
        let mixed = (offense * ORANGE_RGB[index] + defense * BLUE_RGB[index]).min(255.0);
        byte(mixed + (255.0 - mixed) * overlap)
    };
    Some(Rgba::rgb(channel(0), channel(1), channel(2)))
}

/// The largest positive score, or 0.
fn positive_max(scores: &[(u32, f64)]) -> f64 {
    scores
        .iter()
        .map(|&(_, score)| score)
        .filter(|score| score.is_finite())
        .fold(0.0, f64::max)
}

/// The dual Offense and Defense ring color of each node with a positive gain: the nodes of
/// `offense` in order, then the nodes only in `defense`.
#[must_use]
pub fn dual_power_colors(offense: &[(u32, f64)], defense: &[(u32, f64)]) -> Vec<(u32, Rgba)> {
    let max = (positive_max(offense), positive_max(defense));
    let offense_of: FxHashMap<u32, f64> = offense.iter().copied().collect();
    let defense_of: FxHashMap<u32, f64> = defense.iter().copied().collect();
    let only_defense = defense
        .iter()
        .filter(|(id, _)| !offense_of.contains_key(id));
    offense
        .iter()
        .chain(only_defense)
        .filter_map(|&(id, _)| {
            let gain = |scores: &FxHashMap<u32, f64>| {
                let value = scores.get(&id).copied().unwrap_or(0.0);
                // A loss counts as no gain. A value that is not a number stays, so it gets no
                // color.
                if value < 0.0 { 0.0 } else { value }
            };
            let color = dual_power_color(gain(&offense_of), gain(&defense_of), max)?;
            Some((id, color))
        })
        .collect()
}

/// Keeps the largest `value` of each node, in first-seen order: a mastery shows its best effect.
fn keep_max(scores: &mut Vec<(u32, f64)>, index: &mut FxHashMap<u32, usize>, id: u32, value: f64) {
    if let Some(score) = index.get(&id).and_then(|&at| scores.get_mut(at)) {
        score.1 = score.1.max(value);
    } else {
        index.insert(id, scores.len());
        scores.push((id, value));
    }
}

/// The heatmap ring color of each unallocated node of `result`, for [`BuildMarks::power`]. One
/// stat uses the diverging scale of [`power_colors`]. Offense/Defense blends the same palette.
///
/// [`BuildMarks::power`]: crate::scene::BuildMarks::power
#[must_use]
pub fn heatmap_colors(result: &NodePowerResult) -> Vec<(u32, Rgba)> {
    let (mut power, mut power_index) = (Vec::new(), FxHashMap::default());
    let (mut defense, mut defense_index) = (Vec::new(), FxHashMap::default());
    for entry in result.entries.iter().filter(|entry| !entry.allocated) {
        keep_max(&mut power, &mut power_index, entry.node_id, entry.power);
        if let Some(value) = entry.defense {
            keep_max(&mut defense, &mut defense_index, entry.node_id, value);
        }
    }
    match result.request.metric {
        PowerMetric::OffenseDefense => dual_power_colors(&power, &defense),
        PowerMetric::Stat(_) => power_colors(&power),
    }
}

#[cfg(test)]
mod tests;
