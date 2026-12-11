//! Ranks catalog uniques by the stat change from equipping each into one slot.

use std::sync::Arc;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::UniqueItemDef;
use serde::{Deserialize, Serialize};

use super::pool::{checked_slot, slot_accepts_unique};
use super::{assign_item_slot, new_raw_item, next_item_id, variant_base_lines};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::{AppError, AppState, GameBundle, evaluate_build};

/// Most catalog uniques evaluated in one request.
pub const MAX_UNIQUE_RANK_CANDIDATES: usize = 128;

const MAX_UNIQUE_WORKERS: usize = 16;

/// Stat compared by a unique item ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemRankStat {
    /// Combined damage per second, with hit DPS as the fallback.
    CombinedDps,
    /// Damage per second of the skills included in Full DPS.
    FullDps,
    /// Maximum life.
    Life,
    /// Maximum energy shield.
    Es,
    /// Total effective hit pool.
    Ehp,
}

impl ItemRankStat {
    const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::CombinedDps => &["CombinedDPS", "TotalDPS"],
            Self::FullDps => &["FullDPS"],
            Self::Life => &["Life"],
            Self::Es => &["EnergyShield"],
            Self::Ehp => &["TotalEHP"],
        }
    }
}

/// Stat change from equipping one catalog unique.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniqueRankEntry {
    /// Unique item name.
    pub name: String,
    /// Name of the item's base.
    pub base_name: String,
    /// The lines of `raw` that give the base of a variant, when the variants have different bases.
    pub base_lines: Vec<String>,
    /// Item type of the base.
    pub item_type: String,
    /// Raw item text suitable for equipping.
    pub raw: String,
    /// Finite change from the baseline.
    pub delta: f64,
    /// Delta divided by the baseline when the baseline is positive and the ratio is finite.
    /// Otherwise zero.
    pub relative_delta: f64,
}

/// Unique item ranking for one equipment slot and stat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniqueRankingResult {
    /// Slot used for every candidate.
    pub slot: String,
    /// Compared stat.
    pub stat: ItemRankStat,
    /// Value before equipping a candidate, or zero if no finite baseline exists.
    pub baseline_value: f64,
    /// Number of catalog uniques matching the slot and filters before the candidate cap.
    pub total_candidates: usize,
    /// True when more than `MAX_UNIQUE_RANK_CANDIDATES` uniques matched and only the cap were
    /// ranked.
    pub truncated: bool,
    /// Entries sorted by descending delta. Entries without a finite delta are omitted.
    pub entries: Vec<UniqueRankEntry>,
}

/// Copy of the build and its game data for ranking outside the app state lock.
#[derive(Debug, Clone)]
pub struct UniqueRankingSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    slot: String,
    item_type: Option<String>,
    query: Option<String>,
}

impl AppState {
    /// Copies the build and its game data for ranking catalog uniques in `slot`.
    ///
    /// Filters by exact item type and a case-insensitive substring in the item details.
    ///
    /// # Errors
    ///
    /// Returns an error if the build or game data is missing or the slot is invalid.
    pub fn unique_ranking_snapshot(
        &self,
        slot: &str,
        item_type: Option<&str>,
        query: Option<&str>,
    ) -> Result<UniqueRankingSnapshot, AppError> {
        let doc = self.active_build_ref()?;
        let slot = checked_slot(doc.game, slot)?.to_owned();
        let bundle = self
            .bundle_shared(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        Ok(UniqueRankingSnapshot {
            doc: doc.clone(),
            bundle,
            slot,
            item_type: item_type
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            query: query
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_lowercase),
        })
    }

    /// Ranks catalog uniques for a slot without changing the build or its history.
    ///
    /// # Errors
    ///
    /// Returns an error if the snapshot or baseline calculation fails.
    pub fn rank_uniques_for_slot(
        &self,
        slot: &str,
        item_type: Option<&str>,
        query: Option<&str>,
        stat: ItemRankStat,
    ) -> Result<UniqueRankingResult, AppError> {
        self.unique_ranking_snapshot(slot, item_type, query)?
            .compute(stat)
    }
}

impl UniqueRankingSnapshot {
    fn candidates(&self) -> (Vec<&UniqueItemDef>, usize) {
        let mut candidates: Vec<_> = self
            .bundle
            .data
            .uniques
            .iter()
            .filter(|unique| {
                slot_accepts_unique(self.doc.game, &self.slot, unique, &self.bundle.data)
                    && self
                        .item_type
                        .as_ref()
                        .is_none_or(|kind| unique.item_type == *kind)
                    && self.query.as_ref().is_none_or(|query| {
                        [
                            &unique.name,
                            &unique.base_name,
                            &unique.item_type,
                            &unique.raw,
                        ]
                        .iter()
                        .any(|value| value.to_lowercase().contains(query))
                    })
            })
            .collect();
        let total_candidates = candidates.len();
        candidates.sort_by_key(|unique| {
            (
                &unique.name,
                &unique.base_name,
                &unique.item_type,
                &unique.raw,
            )
        });
        candidates.truncate(MAX_UNIQUE_RANK_CANDIDATES);
        (candidates, total_candidates)
    }

    /// Calculates the baseline once and compares each candidate using the same stat key.
    ///
    /// # Errors
    ///
    /// Returns an error if the baseline calculation fails or the build has no next item ID.
    pub fn compute(&self, stat: ItemRankStat) -> Result<UniqueRankingResult, AppError> {
        let baseline = evaluate_build(&self.doc, &self.bundle)?;
        let (candidates, total_candidates) = self.candidates();
        let mut result = UniqueRankingResult {
            slot: self.slot.clone(),
            stat,
            baseline_value: 0.0,
            total_candidates,
            truncated: total_candidates > MAX_UNIQUE_RANK_CANDIDATES,
            entries: Vec::new(),
        };
        let Some((key, before)) = stat.keys().iter().find_map(|&key| {
            baseline
                .stat(key)
                .filter(|v| v.is_finite())
                .map(|v| (key, v))
        }) else {
            return Ok(result);
        };
        let id = next_item_id(&self.doc);
        if self.doc.items.iter().any(|item| item.id == id) {
            return Err(AppError::InvalidInput(
                "no free item ID after the last item".to_owned(),
            ));
        }
        result.baseline_value = normalize_zero(before);
        result.entries = self.evaluate_candidates(&candidates, id, key, before);
        Ok(result)
    }

    fn evaluate_candidates(
        &self,
        candidates: &[&UniqueItemDef],
        id: u32,
        key: &str,
        before: f64,
    ) -> Vec<UniqueRankEntry> {
        let candidates: Vec<_> = candidates.iter().copied().enumerate().collect();
        let mut entries = evaluate_parallel(
            &candidates,
            available_workers(MAX_UNIQUE_WORKERS),
            || {
                let mut doc = self.doc.clone();
                assign_item_slot(&mut doc, &self.slot, id);
                doc
            },
            |doc, &(index, unique)| {
                doc.items.push(new_raw_item(id, &unique.raw));
                let output = evaluate_build(doc, &self.bundle);
                doc.items.pop();
                let delta = normalize_zero(output.ok()?.stat(key)? - before);
                if !delta.is_finite() {
                    return None;
                }
                let ratio = delta / before;
                Some((
                    index,
                    UniqueRankEntry {
                        name: unique.name.clone(),
                        base_name: unique.base_name.clone(),
                        base_lines: variant_base_lines(&unique.raw, &self.bundle.data),
                        item_type: unique.item_type.clone(),
                        raw: unique.raw.clone(),
                        delta,
                        relative_delta: if before > 0.0 && ratio.is_finite() {
                            normalize_zero(ratio)
                        } else {
                            0.0
                        },
                    },
                ))
            },
        );
        entries.sort_by(|(ai, a), (bi, b)| b.delta.total_cmp(&a.delta).then_with(|| ai.cmp(bi)));
        entries.into_iter().map(|(_, entry)| entry).collect()
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}
