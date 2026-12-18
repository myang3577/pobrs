//! The ring colors of the power heatmap.

use pob_app::{NodePowerResult, PowerMetric};
use rustc_hash::FxHashMap;

use crate::color::Rgba;

/// The color of a zero delta.
const NEUTRAL: Rgba = Rgba::rgb(184, 190, 201);
const NEUTRAL_RGB: [f64; 3] = [184.0, 190.0, 201.0];
const NEGATIVE_RGB: [f64; 3] = [229.0, 72.0, 77.0];
const POSITIVE_RGB: [f64; 3] = [63.0, 208.0, 122.0];
/// The share of the end color of the smallest non-zero delta, so that it differs from zero.
const MIN_STRENGTH: f64 = 0.35;
/// Upstream boosts each channel of the dual heatmap before its square root.
const DUAL_CHANNEL_BOOST: f64 = 1.5;
/// A channel above this share adds green, so that both channels together glow magenta.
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

/// The color of `delta` on a scale symmetric about zero: red below, neutral at zero, and green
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
    let end = if delta > 0.0 {
        POSITIVE_RGB
    } else {
        NEGATIVE_RGB
    };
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

/// The color of the dual Offence (red) and Defence (blue) heatmap, as the upstream RED/BLUE
/// formula: pure offence glows red, pure defence blue, and both magenta. `max` is the largest
/// offence and defence. `None` without a gain or for a value that is not finite.
#[must_use]
pub fn dual_power_color(offence: f64, defence: f64, max: (f64, f64)) -> Option<Rgba> {
    let values = [offence, defence, max.0, max.1];
    if !values.iter().all(|value| value.is_finite()) {
        return None;
    }
    let red = dual_channel(offence, max.0);
    let blue = dual_channel(defence, max.1);
    if red <= 0.0 && blue <= 0.0 {
        return None;
    }
    let green = f64::midpoint(
        (red - DUAL_MIX_THRESHOLD).max(0.0),
        (blue - DUAL_MIX_THRESHOLD).max(0.0),
    );
    let channel = |share: f64| byte(share.clamp(0.0, 1.0) * 255.0);
    Some(Rgba::rgb(channel(red), channel(green), channel(blue)))
}

/// The largest positive score, or 0.
fn positive_max(scores: &[(u32, f64)]) -> f64 {
    scores
        .iter()
        .map(|&(_, score)| score)
        .filter(|score| score.is_finite())
        .fold(0.0, f64::max)
}

/// The dual Offence and Defence ring color of each node with a positive gain: the nodes of
/// `offence` in order, then the nodes only in `defence`.
#[must_use]
pub fn dual_power_colors(offence: &[(u32, f64)], defence: &[(u32, f64)]) -> Vec<(u32, Rgba)> {
    let max = (positive_max(offence), positive_max(defence));
    let offence_of: FxHashMap<u32, f64> = offence.iter().copied().collect();
    let defence_of: FxHashMap<u32, f64> = defence.iter().copied().collect();
    let only_defence = defence
        .iter()
        .filter(|(id, _)| !offence_of.contains_key(id));
    offence
        .iter()
        .chain(only_defence)
        .filter_map(|&(id, _)| {
            let gain = |scores: &FxHashMap<u32, f64>| {
                let value = scores.get(&id).copied().unwrap_or(0.0);
                // A loss counts as no gain. A value that is not a number stays, so it gets no
                // color.
                if value < 0.0 { 0.0 } else { value }
            };
            let color = dual_power_color(gain(&offence_of), gain(&defence_of), max)?;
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
/// stat uses the diverging scale of [`power_colors`]. Offence/Defence blends the two channels
/// as upstream does.
///
/// [`BuildMarks::power`]: crate::scene::BuildMarks::power
#[must_use]
pub fn heatmap_colors(result: &NodePowerResult) -> Vec<(u32, Rgba)> {
    let (mut power, mut power_index) = (Vec::new(), FxHashMap::default());
    let (mut defence, mut defence_index) = (Vec::new(), FxHashMap::default());
    for entry in result.entries.iter().filter(|entry| !entry.allocated) {
        keep_max(&mut power, &mut power_index, entry.node_id, entry.power);
        if let Some(value) = entry.defence {
            keep_max(&mut defence, &mut defence_index, entry.node_id, value);
        }
    }
    match result.request.metric {
        PowerMetric::OffenceDefence => dual_power_colors(&power, &defence),
        PowerMetric::Stat(_) => power_colors(&power),
    }
}

#[cfg(test)]
mod tests;
