//! The exact chances of a roll that adds modifiers one after the other.
//!
//! The pick does not depend on how many modifiers the roll adds in the end, so one pass over the
//! items with 0, 1, 2, ... added modifiers serves every count.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use super::Stop;
use super::contexts::Source;
use super::model::{Entry, Unit};
use super::sink::{Progress, Sink, Summary};
use super::solver::{Items, Solver};
use super::taken::Taken;
use crate::item::{CraftItem, ItemMod, ModKind};
use crate::pool::{PoolRule, Slot, TagId};
use crate::step::RollCount;

/// The most modifiers that a roll can add: three prefixes and three suffixes, and some reserve.
const MAX_ADDED: usize = 8;
const FREE: u16 = u16::MAX;

/// Where the items after a roll go.
pub(super) enum Output<'o, 'm, 'a> {
    /// To the next step.
    Items(&'o mut Items),
    /// To the result, because the roll is the last step.
    Final(&'o mut Sink<'m, 'a>),
}

/// The units that a roll added, sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Added([u16; MAX_ADDED]);

impl Added {
    const NONE: Self = Self([FREE; MAX_ADDED]);

    fn units(&self) -> impl Iterator<Item = usize> {
        let used = self.0.iter().take_while(|unit| **unit != FREE);
        used.map(|unit| usize::from(*unit))
    }

    fn with(mut self, unit: usize) -> Result<Self, Stop> {
        let mut unit = u16::try_from(unit).map_err(|_| Stop::TooLarge)?;
        for own in &mut self.0 {
            if unit < *own {
                std::mem::swap(own, &mut unit);
            }
        }
        if unit == FREE {
            Ok(self)
        } else {
            Err(Stop::TooLarge)
        }
    }
}

/// A fast hash for [`Added`]. Its keys are not from outside of the solver.
#[derive(Default)]
struct UnitHasher(u64);

impl Hasher for UnitHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            let mixed = self.0.rotate_left(23) ^ u64::from_le_bytes(word);
            self.0 = mixed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            self.0 ^= self.0 >> 29;
        }
    }
}

type Layer = HashMap<Added, f64, BuildHasherDefault<UnitHasher>>;

/// The item before a roll, and the roll.
struct Roll<'i, 'm> {
    item: &'i CraftItem,
    summary: Summary,
    /// The slots of each side without a modifier ([`crate::Crafting::room`]).
    room: [isize; 2],
    /// Tags of the modifiers of `item` that weights read.
    tags: Vec<TagId>,
    rule: &'i PoolRule,
    pool: &'m [Entry],
    /// The chance to add 0, 1, 2, ... modifiers.
    counts: Vec<f64>,
}

impl<'m, 'a> Solver<'m, 'a> {
    /// Rolls modifiers on `item`, which has `chance`.
    pub(super) fn roll(
        &mut self,
        item: &CraftItem,
        chance: f64,
        (count, rule): (&RollCount, &PoolRule),
        output: &mut Output<'_, 'm, 'a>,
    ) -> Result<(), Stop> {
        let crafting = self.model.crafting;
        let roll = Roll {
            item,
            summary: Sink::new(self.model).summary(item)?,
            room: Slot::ALL.map(|slot| crafting.room(item, slot)),
            tags: crafting.weight_tags(item),
            rule,
            pool: self.pool(item, rule)?,
            counts: added_counts(count, item.mods.len()),
        };
        let mut taken = Taken::new(self.model, &roll.summary.units);
        let mut layer = Layer::default();
        layer.insert(Added::NONE, chance);
        for count in 0..roll.counts.len() {
            let mut next = Layer::default();
            for item in layer {
                self.check()?;
                self.add_next(&roll, count, item, &mut taken, (&mut next, output))?;
            }
            layer = next;
        }
        Ok(())
    }

    /// Adds each modifier that can follow the `count` ones of `added`.
    fn add_next(
        &mut self,
        roll: &Roll<'_, 'm>,
        count: usize,
        (added, chance): (Added, f64),
        taken: &mut Taken<'m, 'a>,
        (next, output): (&mut Layer, &mut Output<'_, 'm, 'a>),
    ) -> Result<(), Stop> {
        let progress = added.units().fold(roll.summary.progress, |own, unit| {
            own.with(self.model, unit)
        });
        let stops = roll.counts[count];
        if stops > 0.0 {
            self.finish(roll, added, progress, chance * stops, output)?;
        }
        let goes_on: f64 = roll.counts[count + 1..].iter().sum();
        if goes_on <= 0.0 {
            return Ok(());
        }
        let left = roll.counts.len() - 1 - count;
        let units: Vec<usize> = added.units().collect();
        let open = self.open_after(roll, &units);
        taken.extend(&units);
        let is_final = matches!(output, Output::Final(_));
        let picks = if is_final && self.is_decided(taken, open, progress, left) {
            Vec::new()
        } else {
            picks(self.pool_after(roll, &units)?, taken, open)
        };
        taken.shrink(units.len());
        if picks.is_empty() {
            return self.finish(roll, added, progress, chance * goes_on, output);
        }
        let total: f64 = picks.iter().map(|(_, weight)| weight).sum();
        for (unit, weight) in picks {
            let share = chance * weight / total;
            match output {
                Output::Final(sink) if left == 1 => {
                    let units = added.units().chain([unit]);
                    let progress = progress.with(self.model, unit);
                    sink.add(&roll.summary, units, progress, share * goes_on);
                }
                _ => self.store(next, added.with(unit)?, share)?,
            }
        }
        Ok(())
    }

    /// Ends the roll for the items with the modifiers `added`.
    fn finish(
        &mut self,
        roll: &Roll<'_, '_>,
        added: Added,
        progress: Progress,
        chance: f64,
        output: &mut Output<'_, 'm, 'a>,
    ) -> Result<(), Stop> {
        match output {
            Output::Final(sink) => {
                sink.add(&roll.summary, added.units(), progress, chance);
                Ok(())
            }
            Output::Items(items) => {
                let mut item = roll.item.clone();
                for unit in added.units() {
                    let affix = self.model.units[unit].affix;
                    if let Some(slot) = self.model.crafting.affix(affix).slot() {
                        item.mods.push(ItemMod::Known {
                            affix,
                            slot,
                            kind: ModKind::Rolled,
                            fractured: false,
                        });
                    }
                }
                self.add(items, item, chance)
            }
        }
    }

    /// The open slots of each side after the roll added `units`.
    fn open_after(&self, roll: &Roll<'_, '_>, units: &[usize]) -> [usize; 2] {
        let mut room = roll.room;
        for unit in units.iter().map(|&unit| &self.model.units[unit]) {
            for (room, more) in room.iter_mut().zip(unit.allowed_slots) {
                *room += isize::from(more);
            }
            if let Some(slot) = self.model.crafting.affix(unit.affix).slot() {
                room[slot.index()] -= 1;
            }
        }
        room.map(|room| usize::try_from(room).unwrap_or(0))
    }

    /// The pool after the roll added `units`.
    fn pool_after(&self, roll: &Roll<'_, 'm>, units: &[usize]) -> Result<&'m [Entry], Stop> {
        let units = units.iter().map(|&unit| &self.model.units[unit]);
        let mut tags: Vec<TagId> = units.flat_map(|unit| unit.tags.iter().copied()).collect();
        if tags.is_empty() {
            return Ok(roll.pool);
        }
        tags.extend(&roll.tags);
        tags.sort_unstable();
        tags.dedup();
        self.model.entries(&Source::Pool {
            rule: roll.rule,
            influences: roll.item.influences.clone(),
            tags,
        })
    }

    /// Whether `left` more modifiers cannot change if the item is a success.
    fn is_decided(
        &self,
        taken: &Taken<'_, '_>,
        open: [usize; 2],
        progress: Progress,
        left: usize,
    ) -> bool {
        let Some(target) = self.model.target else {
            return false;
        };
        if progress.blocked {
            return true;
        }
        let met = progress.meets.count_ones() as usize;
        if met >= target.min_required {
            return self.model.units.iter().all(|unit| !unit.blocked);
        }
        // A later modifier could open more slots.
        let more_slots = |unit: &Unit| unit.allowed_slots.iter().any(|&more| more > 0);
        if self.model.units.iter().any(more_slots) {
            return false;
        }
        // The most requirements that the open slots can still meet.
        let mut reach = [0_u64; 2];
        let mut most_of_one = 0;
        for &(unit, slot) in &self.model.wanted {
            let entry = &self.model.units[unit];
            let more = entry.meets & !progress.meets;
            if more != 0 && open[slot.index()] > 0 && taken.free(unit, entry.class) > 0 {
                reach[slot.index()] |= more;
                most_of_one = most_of_one.max(more.count_ones() as usize);
            }
        }
        let by_side: usize = reach
            .iter()
            .zip(open)
            .map(|(bits, open)| (bits.count_ones() as usize).min(open * most_of_one))
            .sum();
        met + by_side.min(left * most_of_one) < target.min_required
    }
}

/// The units of `pool` that still fit, with their weights.
fn picks(pool: &[Entry], taken: &Taken<'_, '_>, open: [usize; 2]) -> Vec<(usize, f64)> {
    pool.iter()
        .filter(|entry| open[entry.slot.index()] > 0)
        .map(|entry| (entry.unit, taken.weight(entry)))
        .filter(|(_, weight)| *weight > 0.0)
        .collect()
}

/// The chance to add 0, 1, 2, ... modifiers to an item with `present` ones.
pub(super) fn added_counts(count: &RollCount, present: usize) -> Vec<f64> {
    let (chances, present) = match count {
        RollCount::Add(count) => (&[(*count, 1)][..], 0),
        RollCount::Total(chances) => (&chances.0[..], present),
    };
    let total: f64 = chances.iter().map(|&(_, weight)| f64::from(weight)).sum();
    let mut counts = vec![0.0];
    if total <= 0.0 {
        counts[0] = 1.0;
        return counts;
    }
    for &(count, weight) in chances.iter().filter(|(_, weight)| *weight > 0) {
        let added = usize::from(count).saturating_sub(present);
        if counts.len() <= added {
            counts.resize(added + 1, 0.0);
        }
        counts[added] += f64::from(weight) / total;
    }
    counts
}
