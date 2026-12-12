//! Fallback weights of the timeless jewel finder (`generateFallbackWeights` and
//! `setupFallbackWeights` of `FindTimelessJewel` in `TreeTab.lua`): the gain of a power stat
//! when the build gets the stats of each Legion passive.

use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, CustomModifierBlock, Unmodelled};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::TimelessJewelKind;

use super::totals::total_stat;
use super::types::{TimelessFallbackWeightsRequest, TimelessModFilter};
use super::{jewel_kind, searchable_mods};
use crate::evaluate::evaluate_parallel;
use crate::state::config::{CUSTOM_MODS_INPUT, active_config_set_mut};
use crate::state::passive::stat_value;
use crate::{AppError, AppState, GameBundle, evaluate_build, node_power_workers};

/// Jewel types whose Legion passives have fixed values: the scores of the finder weigh each
/// passive, not each roll.
const FIXED_VALUE_TYPES: std::ops::RangeInclusive<u8> = 2..=6;

/// Scale of the weights in the fallback list (`weightScalar`).
const WEIGHT_SCALE: f64 = 100.0;

/// Decimals of a weight (`round(weight * weightScalar, 3)`).
const WEIGHT_ROUNDING: f64 = 1000.0;

/// A Legion passive and the stat lines that measure it.
#[derive(Debug, Clone)]
struct FallbackMod {
    id: String,
    lines: String,
    /// The gain divides by it: the stat points of a total filter, else 1.
    divisor: f64,
}

/// Copy of the active build, its game data, and the passives to measure, for
/// [`TimelessFallbackSnapshot::run`] outside the state lock.
#[derive(Debug, Clone)]
pub struct TimelessFallbackSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    stat: String,
    mods: Vec<FallbackMod>,
}

impl AppState {
    /// Checks `request` and copies the active build, its game data, and the searchable Legion
    /// passives of the jewel type for [`TimelessFallbackSnapshot::run`].
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build is imported, its game data is not loaded, it has no
    /// passive spec, the jewel type is not 2 to 6, or the stat is empty.
    pub fn timeless_fallback_snapshot(
        &self,
        request: &TimelessFallbackWeightsRequest,
    ) -> Result<TimelessFallbackSnapshot, AppError> {
        let context = self.finder_context()?;
        let kind = jewel_kind(request.jewel_type)?;
        if !FIXED_VALUE_TYPES.contains(&kind.id) {
            return Err(AppError::InvalidInput(format!(
                "{} rolls its stats, so it has no fallback weights",
                kind.name
            )));
        }
        if request.stat.trim().is_empty() {
            return Err(AppError::InvalidInput(
                "fallback weights need a stat".to_owned(),
            ));
        }
        let bundle = self
            .bundle_shared(context.doc.game)
            .ok_or(AppError::BundleNotLoaded(context.doc.game))?;
        Ok(TimelessFallbackSnapshot {
            doc: context.doc.clone(),
            mods: fallback_mods(kind, &bundle.data),
            bundle,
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
    ) -> Result<Vec<TimelessModFilter>, AppError> {
        self.timeless_fallback_snapshot(request)?.run()
    }
}

impl TimelessFallbackSnapshot {
    /// Measures each Legion passive on a copy of the build. A weight is the gain of the stat,
    /// relative to the stat of the build, times 100 and rounded to 3 decimals. Passives with no
    /// gain, and every passive of a build without the stat, have no weight.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails.
    pub fn run(&self) -> Result<Vec<TimelessModFilter>, AppError> {
        let base = stat_value(&evaluate_build(&self.doc, &self.bundle)?, &self.stat);
        if base == 0.0 {
            return Ok(Vec::new());
        }
        let indexed: Vec<(usize, &FallbackMod)> = self.mods.iter().enumerate().collect();
        let mut weights = evaluate_parallel(
            &indexed,
            node_power_workers(),
            || (),
            |(), &(index, fallback)| {
                let mut doc = self.doc.clone();
                add_custom_lines(&mut doc, &fallback.lines);
                let value = stat_value(&evaluate_build(&doc, &self.bundle).ok()?, &self.stat);
                let gain = (value - base) / base.abs() / fallback.divisor;
                let weight = (gain * WEIGHT_SCALE * WEIGHT_ROUNDING).round() / WEIGHT_ROUNDING;
                (weight.is_finite() && weight != 0.0).then(|| (index, fallback.id.clone(), weight))
            },
        );
        weights.sort_by_key(|(index, _, _)| *index);
        Ok(weights
            .into_iter()
            .map(|(_, mod_id, weight)| TimelessModFilter {
                mod_id,
                weight,
                min_count: 0,
            })
            .collect())
    }
}

/// The searchable Legion passives with their stat lines. A total filter measures one stat point
/// of the first passive that it sums.
fn fallback_mods(kind: &TimelessJewelKind, data: &GameDataBundle) -> Vec<FallbackMod> {
    let total = total_stat(kind.id);
    searchable_mods(kind, data)
        .into_iter()
        .filter_map(|option| {
            let Some(total) = total.filter(|total| total.id == option.id) else {
                return Some(FallbackMod {
                    id: option.id,
                    lines: option.stat_lines.join("\n"),
                    divisor: 1.0,
                });
            };
            let member = data
                .legion
                .nodes
                .iter()
                .chain(&data.legion.additions)
                .find(|def| total.has_member(&def.id))?;
            let line = member.stat_lines.first()?;
            Some(FallbackMod {
                id: option.id,
                lines: line.clone(),
                divisor: first_number(line)?,
            })
        })
        .collect()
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
        unmodelled: Unmodelled::default(),
    }];
}
