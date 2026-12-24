//! The exact chances of a reveal, where the player takes the best of the modifiers that it shows.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry as Place;

use super::Stop;
use super::model::Entry;
use super::solver::{Items, Solver};
use super::taken::Taken;
use crate::item::{CraftItem, ModKind};
use crate::pool::{PoolRule, TagId};
use crate::sampler::{reveal, unrevealed_slot};

/// The units that a reveal showed, sorted, and the one that the player takes when no wanted one
/// follows.
type Shown = (Vec<usize>, Option<usize>);

/// How a reveal shows modifiers.
pub(super) struct Show<'s> {
    /// How many modifiers one round shows.
    pub(super) options: u8,
    /// The first modifier of a round has one of these tags, if not empty.
    pub(super) guaranteed: &'s [TagId],
    /// How many rounds the player can see.
    pub(super) rounds: u8,
}

/// What a reveal can show.
struct Offer<'m> {
    pool: Vec<&'m Entry>,
    /// Bits of the requirements that the item meets.
    met: u64,
    /// Whether the pool has a wanted modifier.
    has_wanted: bool,
}

/// The chances during a reveal.
#[derive(Default)]
struct Chances {
    /// By the unit that the player takes.
    chosen: BTreeMap<Option<usize>, f64>,
    /// Those that show one more modifier in this round.
    open: BTreeMap<Shown, f64>,
    /// By the unit that the player takes when no wanted one follows, after this round.
    ended: BTreeMap<Option<usize>, f64>,
}

impl Solver<'_, '_> {
    /// Reveals the first unrevealed modifier of `item`, which has `chance`. The choice is that of
    /// [`crate::target::Target::choose`].
    pub(super) fn reveal(
        &mut self,
        item: &CraftItem,
        chance: f64,
        (show, rule, kind): (&Show<'_>, &PoolRule, ModKind),
        next: &mut Items,
    ) -> Result<(), Stop> {
        let Some(slot) = unrevealed_slot(item) else {
            return self.add(next, item.clone(), chance);
        };
        let model = self.model;
        let pool = self.pool(item, rule)?.iter();
        let mut offer = Offer {
            pool: pool.filter(|entry| entry.slot == slot).collect(),
            met: item
                .affixes()
                .chain(item.implicits.iter().copied())
                .fold(0, |bits, affix| bits | model.meets(affix)),
            has_wanted: false,
        };
        offer.has_wanted = offer
            .pool
            .iter()
            .any(|entry| self.is_wanted(entry.unit, offer.met));
        let mut taken = Taken::new(model, &model.units_on(item)?);
        let mut chances = Chances::default();
        chances.ended.insert(None, chance);
        for _ in 0..show.rounds {
            self.show_round(&offer, show, &mut taken, &mut chances)?;
        }
        for (best, chance) in chances.ended {
            *chances.chosen.entry(best).or_default() += chance;
        }
        for (unit, chance) in chances.chosen {
            let mut item = item.clone();
            if let Some(unit) = unit {
                reveal(&mut item, model.units[unit].affix, kind);
            }
            self.add(next, item, chance)?;
        }
        Ok(())
    }

    /// Shows the options of one round to the items that have no wanted modifier yet.
    fn show_round(
        &mut self,
        offer: &Offer<'_>,
        show: &Show<'_>,
        taken: &mut Taken<'_, '_>,
        chances: &mut Chances,
    ) -> Result<(), Stop> {
        let Some(last) = show.options.checked_sub(1) else {
            return Ok(());
        };
        chances.open = std::mem::take(&mut chances.ended)
            .into_iter()
            .map(|(best, chance)| ((Vec::new(), best), chance))
            .collect();
        for option in 0..=last {
            let guaranteed = if option == 0 { show.guaranteed } else { &[] };
            let rule = (guaranteed, option == last);
            for (shown, chance) in std::mem::take(&mut chances.open) {
                self.check()?;
                self.show_next(offer, rule, (&shown, chance), taken, chances)?;
            }
        }
        Ok(())
    }

    /// Shows each modifier that can follow those of `shown`, with one of the tags `guaranteed` if
    /// there are any. The last ones end the round.
    fn show_next(
        &mut self,
        offer: &Offer<'_>,
        (guaranteed, is_last): (&[TagId], bool),
        ((shown, best), chance): (&Shown, f64),
        taken: &mut Taken<'_, '_>,
        chances: &mut Chances,
    ) -> Result<(), Stop> {
        taken.extend(shown);
        let fits = |entry: &Entry| {
            let affix = self
                .model
                .crafting
                .affix(self.model.units[entry.unit].affix);
            guaranteed.is_empty() || guaranteed.iter().any(|&tag| affix.has_tag(tag))
        };
        let weights: Vec<f64> = offer
            .pool
            .iter()
            .map(|entry| {
                if fits(entry) {
                    taken.weight(entry)
                } else {
                    0.0
                }
            })
            .collect();
        taken.shrink(shown.len());
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            *chances.ended.entry(*best).or_default() += chance;
            return Ok(());
        }
        let picks = offer.pool.iter().zip(weights);
        for (entry, weight) in picks.filter(|(_, weight)| *weight > 0.0) {
            let share = chance * weight / total;
            if self.is_wanted(entry.unit, offer.met) {
                *chances.chosen.entry(Some(entry.unit)).or_default() += share;
                continue;
            }
            let best = self.better(*best, entry.unit);
            if !offer.has_wanted && !self.model.units[best].blocked {
                *chances.chosen.entry(Some(best)).or_default() += share;
                continue;
            }
            if is_last {
                *chances.ended.entry(Some(best)).or_default() += share;
                continue;
            }
            let mut shown = shown.clone();
            let at = shown.partition_point(|&unit| unit < entry.unit);
            shown.insert(at, entry.unit);
            match chances.open.entry((shown, Some(best))) {
                Place::Occupied(mut own) => *own.get_mut() += share,
                Place::Vacant(place) => {
                    self.count()?;
                    place.insert(share);
                }
            }
        }
        Ok(())
    }

    /// Whether `unit` meets a requirement that is not in `met`.
    fn is_wanted(&self, unit: usize, met: u64) -> bool {
        let unit = &self.model.units[unit];
        !unit.blocked && unit.meets & !met != 0
    }

    /// The first modifier that is not blocked, else the first one.
    fn better(&self, first: Option<usize>, second: usize) -> usize {
        let blocked = |unit: usize| self.model.units[unit].blocked;
        match first {
            Some(first) if !blocked(first) || blocked(second) => first,
            _ => second,
        }
    }
}
