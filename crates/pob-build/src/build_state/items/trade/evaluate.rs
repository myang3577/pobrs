//! The rating of the listings of a trade search in the slot of the search
//! (`TradeQuery:GetResultEvaluation`, `FilterToSafeItems`, and `Item:NormaliseQuality`).

use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::BaseItemDef;

use super::slot::{TradeSlot, evaluate_in_slot};
use super::stat_weights::{TradeStatChange, TradeStatWeight, stat_changes, weighted_ratio};
use crate::build_state::items::craft::identity::{raw_base_name, resolve_base};
use crate::build_state::items::pool::compatible_build_item_slots;
use crate::build_state::items::{new_raw_item, next_item_id};
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::{BuildError, BuildState, CancelToken, GameData, evaluate_build};

const MAX_WORKERS: usize = 16;
/// The quality that the buyer of an item gives it (`defaultItemQuality`).
const NORMAL_QUALITY: u32 = 20;

/// How much a listing improves the build.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeListingRating {
    /// The item text that the rating used, with the quality that the buyer can give it.
    pub item_text: String,
    /// The weighted sum of the ratios of the weighted stats to the build without the item.
    pub weight: f64,
    /// The change of each weighted stat.
    pub changes: Vec<TradeStatChange>,
}

/// Copy of the build and its game data to rate listings outside the build state lock.
#[derive(Debug, Clone)]
pub struct TradeListingSnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    slot: TradeSlot,
    stat_weights: Vec<TradeStatWeight>,
    texts: Vec<String>,
}

impl BuildState {
    /// Copies the build and its game data to rate the items `texts` in `slot` by `stat_weights`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or its game data is not loaded.
    pub fn trade_listing_snapshot(
        &self,
        slot: TradeSlot,
        stat_weights: Vec<TradeStatWeight>,
        texts: Vec<String>,
    ) -> Result<TradeListingSnapshot, BuildError> {
        let doc = self.active_build_ref()?.clone();
        let game_data = self
            .game_data_shared(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok(TradeListingSnapshot {
            doc,
            game_data,
            slot,
            stat_weights,
            texts,
        })
    }
}

/// Whether the buyer can raise the quality of an item of `base` with currency.
fn takes_quality(game: Game, base: &BaseItemDef) -> bool {
    match game {
        Game::Poe1 => {
            base.armor.is_some()
                || base.weapon.is_some()
                || base.flask.is_some()
                || base.tincture.is_some()
        }
        Game::Poe2 => base.quality.is_some() && base.item_type != "Charm",
    }
}

/// `text` with a quality below 20 raised to 20, as the buyer can do: not for a unique, a
/// corrupted, a mirrored, or a split item (`NormaliseQuality`).
fn normalized_quality(game: Game, text: &str, base: &BaseItemDef) -> String {
    let fixed = text.lines().any(|line| {
        let line = line.trim();
        matches!(line, "Corrupted" | "Twice Corrupted" | "Mirrored" | "Split")
            || matches!(
                line,
                "Rarity: UNIQUE" | "Rarity: Unique" | "Rarity: RELIC" | "Rarity: Relic"
            )
    });
    if fixed || !takes_quality(game, base) {
        return text.to_owned();
    }
    let lines = text.lines().map(|line| {
        let quality = line
            .trim()
            .strip_prefix("Quality: ")
            .map(|value| value.trim_start_matches('+').trim_end_matches('%'))
            .and_then(|value| value.parse::<u32>().ok());
        match quality {
            Some(quality) if quality < NORMAL_QUALITY => format!("Quality: {NORMAL_QUALITY}"),
            _ => line.to_owned(),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

impl TradeListingSnapshot {
    /// The item text to rate, or `None` for an item that the parser does not know or that does
    /// not fit the slot.
    fn usable_text(&self, text: &str) -> Option<String> {
        let data = &self.game_data.data;
        let base = resolve_base(&raw_base_name(text), data)?;
        let fits = match &self.slot {
            TradeSlot::Slot(name) => {
                let raw = new_raw_item(0, text);
                let slots = [name.clone()];
                !compatible_build_item_slots(&self.doc, Some(&self.game_data), &raw, &slots)
                    .is_empty()
            }
            TradeSlot::Socket(_) => base.item_type == "Jewel",
        };
        fits.then(|| normalized_quality(self.doc.game, text, base))
    }

    /// Rates each item in the slot, in the order of the texts. An item that does not fit the
    /// slot or whose calculation fails has no rating.
    ///
    /// # Errors
    ///
    /// Returns the error of the calculation of the build, or [`BuildError::Canceled`] when
    /// `cancel` is canceled.
    pub fn compute(
        &self,
        cancel: &CancelToken,
    ) -> Result<Vec<Option<TradeListingRating>>, BuildError> {
        cancel.check()?;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let id = next_item_id(&self.doc);
        let indexed: Vec<(usize, &String)> = self.texts.iter().enumerate().collect();
        let results = evaluate_parallel(
            &indexed,
            available_workers(MAX_WORKERS),
            || (),
            |(), (index, text)| {
                if cancel.is_canceled() {
                    return None;
                }
                let item_text = self.usable_text(text)?;
                let item = new_raw_item(id, &item_text);
                let output =
                    evaluate_in_slot(&self.doc, &self.game_data, &self.slot, &item).ok()?;
                let rating = TradeListingRating {
                    weight: weighted_ratio(&baseline, &output, &self.stat_weights),
                    changes: stat_changes(&baseline, &output, &self.stat_weights),
                    item_text,
                };
                Some((*index, rating))
            },
        );
        cancel.check()?;
        let mut ratings = vec![None; self.texts.len()];
        for (index, rating) in results {
            ratings[index] = Some(rating);
        }
        Ok(ratings)
    }
}
