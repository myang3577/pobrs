//! Ranks items by the stat change of equipping each one.

use std::sync::Arc;

use pob_core::MINION_STAT_PREFIX;
use pob_core::build_xml::BuildDocument;

use super::pool::ItemComparisonSnapshot;
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::{BuildError, BuildState, CancelToken, GameData, UnifiedCalcOutput, evaluate_build};

const MAX_WORKERS: usize = 16;

/// Copy of the build and its game data for a ranking outside the build state lock.
#[derive(Debug, Clone)]
pub struct ItemRankingSnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    stat: String,
    texts: Vec<String>,
    slot: Option<String>,
}

impl BuildState {
    /// Copies the build and its game data to rank the items of `texts` by `stat`, in each slot
    /// that they fit or only in `slot`.
    ///
    /// # Errors
    ///
    /// Returns an error if the build or its game data is missing.
    pub fn item_ranking_snapshot(
        &self,
        stat: &str,
        texts: Vec<String>,
        slot: Option<&str>,
    ) -> Result<ItemRankingSnapshot, BuildError> {
        let doc = self.active_build_ref()?.clone();
        let game_data = self
            .game_data_shared(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok(ItemRankingSnapshot {
            doc,
            game_data,
            stat: stat.to_owned(),
            texts,
            slot: slot.map(str::to_owned),
        })
    }
}

impl ItemRankingSnapshot {
    /// Calculates the best change of the stat for each item (`ItemDBClass:ListBuilder`). An item
    /// that fits no slot has no change.
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the build fails, or [`BuildError::Canceled`] when
    /// `cancel` is canceled.
    pub fn compute(&self, cancel: &CancelToken) -> Result<Vec<Option<f64>>, BuildError> {
        cancel.check()?;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let before = power(&baseline, &self.stat);
        let items: Vec<_> = self
            .texts
            .iter()
            .map(|text| {
                let game_data = Arc::clone(&self.game_data);
                ItemComparisonSnapshot::of_text(
                    self.doc.clone(),
                    game_data,
                    text,
                    self.slot.clone(),
                )
            })
            .collect();
        let changes: Vec<_> = items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| {
                let candidates = item.candidates(&baseline).into_iter();
                candidates.map(move |candidate| (index, item, candidate))
            })
            .collect();
        let results = evaluate_parallel(
            &changes,
            available_workers(MAX_WORKERS),
            || (),
            |(), (index, item, candidate)| {
                if cancel.is_canceled() {
                    return None;
                }
                let output = item.evaluate(candidate)?;
                Some((*index, power(&output, &self.stat) - before))
            },
        );
        cancel.check()?;
        let mut best = vec![None::<f64>; self.texts.len()];
        for (index, change) in results.into_iter().filter(|(_, change)| change.is_finite()) {
            let entry = &mut best[index];
            *entry = Some(entry.map_or(change, |best| best.max(change)));
        }
        Ok(best)
    }
}

/// Value of a stat, with the minion of the main skill for damage (`powerStatList.GetFromOutput`).
/// A higher value is better, so a stat of damage taken is negative.
fn power(output: &UnifiedCalcOutput, stat: &str) -> f64 {
    let minion = |stat: &str| {
        let name = format!("{MINION_STAT_PREFIX}{stat}");
        output.stat(&name).unwrap_or(0.0)
    };
    let with_minion = |stat: &str| output.stat(stat).unwrap_or(0.0) + minion(stat);
    match stat {
        "FullDPS" => output
            .stat(stat)
            .unwrap_or_else(|| with_minion("CombinedDPS")),
        "AverageDamage" | "TotalDot" => with_minion(stat),
        _ if stat.contains("DPS") => with_minion(stat),
        _ if stat.ends_with("TakenHit") => -output.stat(stat).unwrap_or(0.0),
        _ => output.stat(stat).unwrap_or(0.0),
    }
}
