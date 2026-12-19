//! Fallback weights of the timeless jewel finder (`generateFallbackWeights` and
//! `setupFallbackWeights` of `FindTimelessJewel` in `TreeTab.lua`): the gain of a power stat
//! when the build gets the stats of each Legion passive.

use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, CustomModifierBlock, Unmodeled};
use pob_data_gen::game_data::{GameDataBundle, LegionNodeDef};
use pob_poe1::calc::{TimelessJewelKind, rolled_legion_lines};

use super::totals::total_stat;
use super::types::{TimelessFallbackWeightsRequest, TimelessModFilter};
use super::{jewel_kind, searchable_mods};
use crate::build_state::config::{CUSTOM_MODS_INPUT, active_config_set_mut};
use crate::build_state::passive::stat_value;
use crate::evaluate::evaluate_parallel;
use crate::{BuildError, BuildState, GameData, evaluate_build, node_power_workers};

/// Jewel types whose Legion passives have fixed values. The other jewels roll the stats of
/// their passives, so a weight measures one point of a roll (`usesVariableRolls`).
const FIXED_VALUE_TYPES: std::ops::RangeInclusive<u8> = 2..=6;

/// Roll of the measured stat of a passive that rolls its stats. The gain divides by it.
const MEASURED_ROLL: f64 = 100.0;

/// Weights of a filter: the first and the second stat (`weight1` and `weight2`).
const WEIGHTS: usize = 2;

/// Scale of the weights in the fallback list (`weightScalar`).
const WEIGHT_SCALE: f64 = 100.0;

/// Decimals of a weight (`round(weight * weightScalar, 3)`).
const WEIGHT_ROUNDING: f64 = 1000.0;

/// Stat lines that measure one weight of a Legion passive.
#[derive(Debug, Clone)]
struct FallbackPart {
    lines: String,
    /// The gain divides by it: the roll or the stat points that the lines give, else 1.
    divisor: f64,
}

/// A Legion passive and the stat lines that measure each of its weights.
#[derive(Debug, Clone)]
struct FallbackMod {
    id: String,
    /// One part for each weight, at most [`WEIGHTS`].
    parts: Vec<FallbackPart>,
}

/// Copy of the active build, its game data, and the passives to measure, for
/// [`TimelessFallbackSnapshot::run`] outside the state lock.
#[derive(Debug, Clone)]
pub struct TimelessFallbackSnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    stat: String,
    mods: Vec<FallbackMod>,
}

impl BuildState {
    /// Checks `request` and copies the active build, its game data, and the searchable Legion
    /// passives of the jewel type for [`TimelessFallbackSnapshot::run`].
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build is imported, its game data is not loaded, it has no
    /// passive spec, the jewel type is unknown, or the stat is empty.
    pub fn timeless_fallback_snapshot(
        &self,
        request: &TimelessFallbackWeightsRequest,
    ) -> Result<TimelessFallbackSnapshot, BuildError> {
        let context = self.finder_context()?;
        let kind = jewel_kind(request.jewel_type)?;
        if request.stat.trim().is_empty() {
            return Err(BuildError::InvalidInput(
                "fallback weights need a stat".to_owned(),
            ));
        }
        let game_data = self
            .game_data_shared(context.doc.game)
            .ok_or(BuildError::GameDataNotLoaded(context.doc.game))?;
        Ok(TimelessFallbackSnapshot {
            doc: context.doc.clone(),
            mods: fallback_mods(kind, &game_data.data),
            game_data,
            stat: request.stat.clone(),
        })
    }

    /// The fallback weights of `request`. It holds `self` for every calculation: callers that
    /// share the state should use [`Self::timeless_fallback_snapshot`].
    ///
    /// # Errors
    ///
    /// Returns an error if the request is not valid (see [`Self::timeless_fallback_snapshot`])
    /// or the baseline calculation fails.
    pub fn timeless_fallback_weights(
        &self,
        request: &TimelessFallbackWeightsRequest,
    ) -> Result<Vec<TimelessModFilter>, BuildError> {
        self.timeless_fallback_snapshot(request)?.run()
    }
}

impl TimelessFallbackSnapshot {
    /// Measures each Legion passive on a copy of the build. A weight is the gain of the stat,
    /// relative to the stat of the build, times 100 and rounded to 3 decimals. A passive that
    /// rolls its stats gets a weight for one point of the roll of each of its first two stats.
    /// Passives with no gain, and every passive of a build without the stat, have no weights.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails.
    pub fn run(&self) -> Result<Vec<TimelessModFilter>, BuildError> {
        let base = stat_value(&evaluate_build(&self.doc, &self.game_data)?, &self.stat);
        if base == 0.0 {
            return Ok(Vec::new());
        }
        let jobs: Vec<(usize, usize, &FallbackPart)> = self
            .mods
            .iter()
            .enumerate()
            .flat_map(|(index, fallback)| {
                fallback
                    .parts
                    .iter()
                    .enumerate()
                    .map(move |(part, lines)| (index, part, lines))
            })
            .collect();
        let measured = evaluate_parallel(
            &jobs,
            node_power_workers(),
            || (),
            |(), &(index, part, lines)| {
                let mut doc = self.doc.clone();
                add_custom_lines(&mut doc, &lines.lines);
                let value = stat_value(&evaluate_build(&doc, &self.game_data).ok()?, &self.stat);
                let gain = (value - base) / base.abs() / lines.divisor;
                let weight = (gain * WEIGHT_SCALE * WEIGHT_ROUNDING).round() / WEIGHT_ROUNDING;
                weight.is_finite().then_some((index, part, weight))
            },
        );
        let mut weights = vec![[0.0; WEIGHTS]; self.mods.len()];
        for (index, part, weight) in measured {
            weights[index][part] = weight;
        }
        Ok(self
            .mods
            .iter()
            .zip(weights)
            .filter(|(_, weights)| weights.iter().any(|weight| *weight != 0.0))
            .map(|(fallback, [weight, second_weight])| TimelessModFilter {
                mod_id: fallback.id.clone(),
                weight,
                second_weight,
                min_weight: 0.0,
            })
            .collect())
    }
}

/// The searchable Legion passives with the stat lines of their weights. A total filter measures
/// one stat point of the first passive that it sums.
fn fallback_mods(kind: &TimelessJewelKind, data: &GameDataBundle) -> Vec<FallbackMod> {
    let total = total_stat(kind.id);
    let rolls = !FIXED_VALUE_TYPES.contains(&kind.id);
    let legion = || data.legion.nodes.iter().chain(&data.legion.additions);
    searchable_mods(kind, data)
        .into_iter()
        .filter_map(|option| {
            let parts = if let Some(total) = total.filter(|total| total.id == option.id) {
                let member = legion().find(|def| total.has_member(&def.id))?;
                let line = member.stat_lines.first()?;
                vec![FallbackPart {
                    lines: line.clone(),
                    divisor: first_number(line)?,
                }]
            } else if rolls {
                rolled_parts(legion().find(|def| def.id == option.id)?)
            } else {
                vec![FallbackPart {
                    lines: option.stat_lines.join("\n"),
                    divisor: 1.0,
                }]
            };
            Some(FallbackMod {
                id: option.id,
                parts,
            })
        })
        .collect()
}

/// The parts of a passive that rolls its stats (`setupFallbackWeights`): a roll of 100 for one
/// stat, the others at 0, for each of the first two stats. A passive with one stat rolls its
/// first line, or measures all its lines when the first line has no roll.
fn rolled_parts(def: &LegionNodeDef) -> Vec<FallbackPart> {
    let rolled = |key: &str| {
        rolled_legion_lines(
            def,
            |stat| {
                if stat.key == key { MEASURED_ROLL } else { 0.0 }
            },
        )
    };
    if def.sorted_stats.len() > 1 {
        return def
            .sorted_stats
            .iter()
            .take(WEIGHTS)
            .map(|key| FallbackPart {
                lines: rolled(key).join("\n"),
                divisor: MEASURED_ROLL,
            })
            .collect();
    }
    let first = def.stat_lines.first().cloned().unwrap_or_default();
    let line = def
        .sorted_stats
        .first()
        .and_then(|key| rolled(key).into_iter().next())
        .unwrap_or_else(|| first.clone());
    if line == first {
        return vec![FallbackPart {
            lines: def.stat_lines.join("\n"),
            divisor: 1.0,
        }];
    }
    vec![FallbackPart {
        lines: line,
        divisor: MEASURED_ROLL,
    }]
}

/// The first number of `line`, such as 10 in `+10 to Devotion`.
fn first_number(line: &str) -> Option<f64> {
    let start = line.find(|c: char| c.is_ascii_digit())?;
    let digits = &line[start..];
    let end = digits
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(digits.len());
    digits[..end]
        .parse()
        .ok()
        .filter(|value: &f64| *value != 0.0)
}

/// Adds `lines` to the custom modifiers that the calculation reads, after the current ones.
fn add_custom_lines(doc: &mut BuildDocument, lines: &str) {
    let set = active_config_set_mut(doc);
    let mut text = set.effective_custom_mods().unwrap_or_default();
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(lines);
    set.inputs.retain(|input| input.name() != CUSTOM_MODS_INPUT);
    set.custom_modifier_blocks = vec![CustomModifierBlock {
        title: "Default".to_owned(),
        enabled: true,
        text,
        unmodeled: Unmodeled::default(),
    }];
}
