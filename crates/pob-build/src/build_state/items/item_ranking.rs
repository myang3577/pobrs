//! Ranks items by the stat change of equipping each one.

use std::sync::Arc;

use pob_core::build_xml::BuildDocument;

use super::super::passive::stat_value;
use super::pool::{ItemComparisonSnapshot, compatible_build_item_slots, tree_socket_accepts};
use super::trade::{TradeSlot, evaluate_in_slot};
use super::{new_raw_item, next_item_id};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::{BuildError, BuildState, CancelToken, GameData, UnifiedCalcOutput, evaluate_build};

const MAX_WORKERS: usize = 16;

/// Where a ranking puts each item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RankingPlace {
    /// Each place that the item fits, or only the place with this name. A flask, charm, or
    /// tincture goes in an extra slot.
    Fitting(Option<String>),
    /// This place, instead of the item there.
    Exact(TradeSlot),
}

/// The stat changes of a ranking.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemRanking {
    /// The value of each stat without a change. A higher value is better, so damage taken is
    /// negative.
    pub before: Vec<f64>,
    /// The best change of each stat for each item, or `None` if the item does not fit.
    pub changes: Vec<Vec<Option<f64>>>,
}

/// Copy of the build and its game data for a ranking outside the build state lock.
#[derive(Debug, Clone)]
pub struct ItemRankingSnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    stats: Vec<String>,
    texts: Vec<String>,
    place: RankingPlace,
}

impl BuildState {
    /// Copies the build and its game data to rank the items of `texts` by each of `stats` at
    /// `place`.
    ///
    /// # Errors
    ///
    /// Returns an error if the build or its game data is missing.
    pub fn item_ranking_snapshot(
        &self,
        stats: &[&str],
        texts: Vec<String>,
        place: RankingPlace,
    ) -> Result<ItemRankingSnapshot, BuildError> {
        let doc = self.active_build_ref()?.clone();
        let game_data = self
            .game_data_shared(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok(ItemRankingSnapshot {
            doc,
            game_data,
            stats: stats.iter().map(|stat| (*stat).to_owned()).collect(),
            texts,
            place,
        })
    }
}

impl ItemRankingSnapshot {
    /// Calculates the best change of each stat for each item (`ItemDBClass:ListBuilder`).
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the build fails, or [`BuildError::Canceled`] when
    /// `cancel` is canceled.
    pub fn compute(&self, cancel: &CancelToken) -> Result<ItemRanking, BuildError> {
        cancel.check()?;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let outputs = match &self.place {
            RankingPlace::Fitting(slot) => self.fitting(&baseline, slot.as_deref(), cancel),
            RankingPlace::Exact(slot) => self.exact(slot, cancel),
        };
        cancel.check()?;
        let before = self.powers(&baseline);
        let mut changes = vec![vec![None::<f64>; self.stats.len()]; self.texts.len()];
        for (index, after) in outputs {
            for ((best, after), before) in changes[index].iter_mut().zip(after).zip(&before) {
                let change = after - before;
                if change.is_finite() {
                    *best = Some(best.map_or(change, |best| best.max(change)));
                }
            }
        }
        Ok(ItemRanking { before, changes })
    }

    fn powers(&self, output: &UnifiedCalcOutput) -> Vec<f64> {
        self.stats.iter().map(|stat| power(output, stat)).collect()
    }

    /// The stats with each item in each place that it fits, with the index of the item.
    fn fitting(
        &self,
        baseline: &UnifiedCalcOutput,
        slot: Option<&str>,
        cancel: &CancelToken,
    ) -> Vec<(usize, Vec<f64>)> {
        let items: Vec<_> = self
            .texts
            .iter()
            .map(|text| {
                ItemComparisonSnapshot::of_text(
                    self.doc.clone(),
                    Arc::clone(&self.game_data),
                    text,
                    slot.map(str::to_owned),
                )
            })
            .collect();
        let changes: Vec<_> = items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| {
                let candidates = item.candidates(baseline).into_iter();
                candidates.map(move |candidate| (index, item, candidate))
            })
            .collect();
        self.evaluate_each(&changes, cancel, |(index, item, candidate)| {
            Some((*index, item.evaluate(candidate)?))
        })
    }

    /// The stats with each item that fits `slot` there, with the index of the item.
    fn exact(&self, slot: &TradeSlot, cancel: &CancelToken) -> Vec<(usize, Vec<f64>)> {
        let id = next_item_id(&self.doc);
        let items: Vec<_> = self
            .texts
            .iter()
            .map(|text| new_raw_item(id, text))
            .enumerate()
            .filter(|(_, item)| match slot {
                TradeSlot::Socket(node) => {
                    tree_socket_accepts(&self.doc, &self.game_data, *node, &item.text)
                }
                TradeSlot::Slot(name) => {
                    let slots = std::slice::from_ref(name);
                    !compatible_build_item_slots(&self.doc, Some(&self.game_data), item, slots)
                        .is_empty()
                }
            })
            .collect();
        self.evaluate_each(&items, cancel, |(index, item)| {
            let output = evaluate_in_slot(&self.doc, &self.game_data, slot, item).ok()?;
            Some((*index, output))
        })
    }

    fn evaluate_each<T: Sync>(
        &self,
        items: &[T],
        cancel: &CancelToken,
        evaluate: impl Fn(&T) -> Option<(usize, UnifiedCalcOutput)> + Sync,
    ) -> Vec<(usize, Vec<f64>)> {
        evaluate_parallel(
            items,
            available_workers(MAX_WORKERS),
            || (),
            |(), item| {
                if cancel.is_canceled() {
                    return None;
                }
                let (index, output) = evaluate(item)?;
                Some((index, self.powers(&output)))
            },
        )
    }
}

/// Value of a stat, a higher one is better. A build without a hit pool has no change of it.
fn power(output: &UnifiedCalcOutput, stat: &str) -> f64 {
    if stat == "TotalEHP" && output.stat(stat).is_none() {
        f64::NAN
    } else {
        stat_value(output, stat)
    }
}
