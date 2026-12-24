//! Estimates from random items.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::{Basis, Odds, check, float};
use crate::Crafting;
use crate::item::CraftItem;
use crate::pool::AffixId;
use crate::sampler::Sampler;
use crate::step::Step;
use crate::target::Target;

const SEED: u64 = 0x5EED;
/// The fewest items of an estimate.
const MIN_ITEMS: u64 = 200_000;
/// Items between two looks at the clock and the error.
const BATCH: u64 = 10_000;
/// More items follow until the standard error is below this part of the chance.
const RELATIVE_ERROR: f64 = 0.02;
const MAX_TIME: Duration = Duration::from_secs(1);

impl Odds {
    /// The estimate from `hits` successes in `items` random items, at least one.
    pub(crate) fn sampled(hits: u64, items: u64) -> Self {
        let items_f = float(items);
        if hits == 0 {
            // The chance to see no hit in n items is below 5% when the real chance is above 3 / n.
            return Self {
                chance: (3.0 / items_f).min(1.0),
                basis: Basis::UpperBound { items },
            };
        }
        let chance = float(hits) / items_f;
        // One more hit and one more miss keep the error above 0 when every item is a hit.
        let spread = (float(hits) + 1.0) / (items_f + 2.0);
        Self {
            chance,
            basis: Basis::Sampled {
                items,
                std_error: (spread * (1.0 - spread) / items_f).sqrt(),
            },
        }
    }

    fn is_precise(&self) -> bool {
        match self.basis {
            Basis::Exact => true,
            Basis::Sampled { std_error, .. } => std_error < RELATIVE_ERROR * self.chance,
            Basis::UpperBound { .. } => false,
        }
    }
}

/// The share of random items that meet `target`. `None` after a cancel.
pub(super) fn odds(
    crafting: &Crafting,
    item: &CraftItem,
    steps: &[Step],
    target: &Target,
    cancel: &AtomicBool,
) -> Option<Odds> {
    let start = Instant::now();
    let mut sampler = Sampler::new(crafting, SEED);
    let mut hits = 0;
    let mut items = 0;
    loop {
        for _ in 0..BATCH {
            check(cancel).ok()?;
            let mut item = item.clone();
            sampler.apply(&mut item, steps, &|item, shown| target.choose(item, shown));
            hits += u64::from(target.met(&item));
        }
        items += BATCH;
        let odds = Odds::sampled(hits, items);
        if items >= MIN_ITEMS && (odds.is_precise() || start.elapsed() >= MAX_TIME) {
            return Some(odds);
        }
    }
}

/// The share of random items that have each modifier. It lists those of `pool` without a hit too.
/// `None` after a cancel.
pub(super) fn chance_by_affix(
    crafting: &Crafting,
    item: &CraftItem,
    steps: &[Step],
    pool: &BTreeSet<AffixId>,
    cancel: &AtomicBool,
) -> Option<Vec<(AffixId, Odds)>> {
    let mut sampler = Sampler::new(crafting, SEED);
    let mut hits: BTreeMap<AffixId, u64> = pool.iter().map(|&affix| (affix, 0)).collect();
    for _ in 0..MIN_ITEMS {
        check(cancel).ok()?;
        let mut item = item.clone();
        sampler.apply(&mut item, steps, &|_, _| 0);
        for affix in item.affixes().chain(item.implicits.iter().copied()) {
            *hits.entry(affix).or_default() += 1;
        }
    }
    Some(
        hits.into_iter()
            .map(|(affix, hits)| (affix, Odds::sampled(hits, MIN_ITEMS)))
            .collect(),
    )
}
