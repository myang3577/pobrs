//! Follows every different result of the steps with its chance.

use std::collections::HashMap;
use std::collections::hash_map::Entry as Place;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};
use std::sync::atomic::AtomicBool;

use super::contexts::Source;
use super::model::{Entry, Model};
use super::reveal::Show;
use super::roll::{Output, added_counts};
use super::sink::Sink;
use super::taken::Taken;
use super::{Stop, check};
use crate::item::{CraftItem, ItemMod, ModKind};
use crate::pool::{AffixId, PoolRule, Slot};
use crate::sampler::{keep_lowest_level, replace};
use crate::step::{ModFilter, RollCount, Step};

/// The most different items that the exact way stores. A release build follows them in less than
/// 100 ms.
const MAX_ITEMS: u32 = 250_000;

/// Different items with their chances. The fixed hash gives the same sums in each run.
pub(super) type Items = HashMap<CraftItem, f64, BuildHasherDefault<DefaultHasher>>;

/// The exact way to a chance.
pub(super) struct Solver<'m, 'a> {
    pub(super) model: &'m Model<'a>,
    cancel: &'m AtomicBool,
    pub(super) items_left: u32,
}

impl<'m, 'a> Solver<'m, 'a> {
    pub(super) const fn new(model: &'m Model<'a>, cancel: &'m AtomicBool) -> Self {
        Self {
            model,
            cancel,
            items_left: MAX_ITEMS,
        }
    }

    /// The final items of `steps`.
    pub(super) fn run(mut self, item: &CraftItem, steps: &[Step]) -> Result<Sink<'m, 'a>, Stop> {
        let mut items = Items::default();
        items.insert(self.model.canonical(item.clone())?, 1.0);
        let mut sink = Sink::new(self.model);
        if let Some((Step::Roll { count, rule }, before)) = steps.split_last() {
            for (item, chance) in self.apply(items, before)? {
                self.roll(&item, chance, (count, rule), &mut Output::Final(&mut sink))?;
            }
            return Ok(sink);
        }
        for (item, chance) in self.apply(items, steps)? {
            let summary = sink.summary(&item)?;
            sink.add(&summary, std::iter::empty(), summary.progress, chance);
        }
        Ok(sink)
    }

    /// Stops after a cancel.
    pub(super) fn check(&self) -> Result<(), Stop> {
        check(self.cancel)
    }

    /// Counts one stored item of the limit.
    pub(super) fn count(&mut self) -> Result<(), Stop> {
        self.items_left = self.items_left.checked_sub(1).ok_or(Stop::TooLarge)?;
        Ok(())
    }

    /// Adds `chance` to `key`, and counts a new key.
    pub(super) fn store<Key: Eq + Hash>(
        &mut self,
        chances: &mut HashMap<Key, f64, impl BuildHasher>,
        key: Key,
        chance: f64,
    ) -> Result<(), Stop> {
        match chances.entry(key) {
            Place::Occupied(mut own) => *own.get_mut() += chance,
            Place::Vacant(place) => {
                self.count()?;
                place.insert(chance);
            }
        }
        Ok(())
    }

    /// The list of `rule` for `item`.
    pub(super) fn pool(&self, item: &CraftItem, rule: &PoolRule) -> Result<&'m [Entry], Stop> {
        self.model.entries(&Source::Pool {
            rule,
            influences: item.influences.clone(),
            tags: self.model.crafting.weight_tags(item),
        })
    }

    fn apply(&mut self, mut items: Items, steps: &[Step]) -> Result<Items, Stop> {
        for step in steps {
            let mut next = Items::default();
            if let Step::Chance { percent, steps } = step {
                let chance = f64::from(*percent).min(100.0) / 100.0;
                let mut taken = Items::default();
                for (item, own) in &items {
                    self.store(&mut taken, item.clone(), own * chance)?;
                }
                next = self.apply(taken, steps)?;
                for (item, own) in items {
                    self.store(&mut next, item, own * (1.0 - chance))?;
                }
            } else {
                for (item, chance) in items {
                    self.check()?;
                    self.step(item, chance, step, &mut next)?;
                }
            }
            items = next;
        }
        Ok(items)
    }

    fn step(
        &mut self,
        mut item: CraftItem,
        chance: f64,
        step: &Step,
        next: &mut Items,
    ) -> Result<(), Stop> {
        let crafting = self.model.crafting;
        match step {
            Step::SetRarity(_) | Step::AddInfluence(_) | Step::Corrupt | Step::Clear(_) => {
                step.apply_certain(crafting, &mut item);
            }
            Step::Remove {
                count,
                filter,
                lowest_level,
            } => return self.remove(item, chance, (*count, filter, *lowest_level), next),
            Step::AddOneOf {
                affixes,
                kind,
                fractured,
            } => {
                return self.add_one_of(&item, chance, (affixes, *kind, *fractured), next);
            }
            Step::Roll { count, rule } => {
                return self.roll(&item, chance, (count, rule), &mut Output::Items(next));
            }
            Step::AddUnrevealed { count, slot } => {
                return self.add_unrevealed(item, chance, (count, *slot), next);
            }
            Step::Reveal {
                options,
                guaranteed,
                rerolls,
                rule,
                kind,
            } => {
                let show = Show {
                    options: *options,
                    guaranteed,
                    rounds: rerolls.saturating_add(1),
                };
                return self.reveal(&item, chance, (&show, rule, *kind), next);
            }
            Step::Fracture(filter) => {
                let positions = filter.positions(crafting, &item);
                return self.split(&item, chance, &positions, next, |item, &at| {
                    if let ItemMod::Known { fractured, .. } = &mut item.mods[at] {
                        *fractured = true;
                    }
                });
            }
            Step::ReplaceOneOf(pairs) => {
                let open = crafting.open_replacements(&item, pairs);
                return self.split(&item, chance, &open, next, |item, &(at, affix)| {
                    replace(item, at, affix);
                });
            }
            Step::SetImplicit { removes, affixes } => {
                item.implicits.retain(|affix| !removes.contains(affix));
                return self.add_implicit(&item, chance, affixes, next);
            }
            // `apply` does it, because its steps start from a part of the chance.
            Step::Chance { .. } => return Err(Stop::TooLarge),
        }
        self.add(next, item, chance)
    }

    /// Adds an item to `next`.
    pub(super) fn add(
        &mut self,
        next: &mut Items,
        item: CraftItem,
        chance: f64,
    ) -> Result<(), Stop> {
        let item = self.model.canonical(item)?;
        self.store(next, item, chance)
    }

    /// Changes `item` in one of the `ways`, each with the same chance, or not without a way.
    fn split<T>(
        &mut self,
        item: &CraftItem,
        chance: f64,
        ways: &[T],
        next: &mut Items,
        apply: impl Fn(&mut CraftItem, &T),
    ) -> Result<(), Stop> {
        if ways.is_empty() {
            return self.add(next, item.clone(), chance);
        }
        let share = chance / f64::from(u32::try_from(ways.len()).map_err(|_| Stop::TooLarge)?);
        for way in ways {
            let mut item = item.clone();
            apply(&mut item, way);
            self.add(next, item, share)?;
        }
        Ok(())
    }

    fn add_unrevealed(
        &mut self,
        item: CraftItem,
        chance: f64,
        (count, slot): (&RollCount, Option<Slot>),
        next: &mut Items,
    ) -> Result<(), Stop> {
        let counts = added_counts(count, item.mods.len());
        let mut left: f64 = counts.iter().sum();
        let mut items = Items::from_iter([(item, chance)]);
        for own in counts {
            for (item, chance) in &items {
                self.add(next, item.clone(), chance * own)?;
            }
            left -= own;
            if left <= f64::EPSILON {
                break;
            }
            let mut added = Items::default();
            for (item, chance) in items {
                self.check()?;
                let sides = self.model.crafting.open_sides(&item, slot);
                self.split(&item, chance, &sides, &mut added, |item, slot| {
                    item.mods.push(ItemMod::Unrevealed { slot: *slot });
                })?;
            }
            items = added;
        }
        Ok(())
    }

    fn remove(
        &mut self,
        item: CraftItem,
        chance: f64,
        (count, filter, lowest_level): (u8, &ModFilter, bool),
        next: &mut Items,
    ) -> Result<(), Stop> {
        let mut items = Items::default();
        items.insert(item, chance);
        for _ in 0..count {
            let mut left = Items::default();
            for (item, chance) in items {
                self.check()?;
                let mut positions = filter.positions(self.model.crafting, &item);
                if lowest_level {
                    keep_lowest_level(self.model.crafting, &item, &mut positions);
                }
                self.split(&item, chance, &positions, &mut left, |item, &at| {
                    item.mods.remove(at);
                })?;
            }
            items = left;
        }
        for (item, chance) in items {
            self.add(next, item, chance)?;
        }
        Ok(())
    }

    fn add_one_of(
        &mut self,
        item: &CraftItem,
        chance: f64,
        (affixes, kind, fractured): (&[(AffixId, u32)], ModKind, bool),
        next: &mut Items,
    ) -> Result<(), Stop> {
        let taken = Taken::new(self.model, &self.model.units_on(item)?);
        let open = Slot::ALL.map(|slot| self.model.crafting.open_slots(item, slot) > 0);
        let entries: Vec<(&Entry, f64)> = self
            .model
            .entries(&Source::List(affixes))?
            .iter()
            .filter(|entry| open[entry.slot.index()])
            .map(|entry| (entry, taken.weight(entry)))
            .collect();
        let total: f64 = entries.iter().map(|(_, weight)| weight).sum();
        if total <= 0.0 {
            return self.add(next, item.clone(), chance);
        }
        for (entry, weight) in entries.into_iter().filter(|(_, weight)| *weight > 0.0) {
            let mut item = item.clone();
            item.mods.push(ItemMod::Known {
                affix: self.model.units[entry.unit].affix,
                slot: entry.slot,
                kind,
                fractured,
            });
            self.add(next, item, chance * weight / total)?;
        }
        Ok(())
    }

    fn add_implicit(
        &mut self,
        item: &CraftItem,
        chance: f64,
        affixes: &[(AffixId, u32)],
        next: &mut Items,
    ) -> Result<(), Stop> {
        let total: f64 = affixes.iter().map(|&(_, weight)| f64::from(weight)).sum();
        if total <= 0.0 {
            return self.add(next, item.clone(), chance);
        }
        for &(affix, weight) in affixes.iter().filter(|(_, weight)| *weight > 0) {
            let mut item = item.clone();
            item.add_implicit(affix);
            self.add(next, item, chance * f64::from(weight) / total)?;
        }
        Ok(())
    }
}
