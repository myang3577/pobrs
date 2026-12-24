//! Which families the modifiers of an item exclude.

use super::model::{Entry, Model};

/// The units on an item.
pub(super) struct Taken<'m, 'a> {
    model: &'m Model<'a>,
    /// Number of modifiers of each class.
    counts: Vec<u32>,
    units: Vec<usize>,
}

impl<'m, 'a> Taken<'m, 'a> {
    pub(super) fn new(model: &'m Model<'a>, units: &[usize]) -> Self {
        let mut taken = Self {
            model,
            counts: vec![0; model.class_sizes.len()],
            units: Vec::new(),
        };
        taken.extend(units);
        taken
    }

    pub(super) fn extend(&mut self, units: &[usize]) {
        for &unit in units {
            self.counts[self.model.units[unit].class] += 1;
            self.units.push(unit);
        }
    }

    /// Takes back the last `count` units.
    pub(super) fn shrink(&mut self, count: usize) {
        for unit in self.units.drain(self.units.len().saturating_sub(count)..) {
            self.counts[self.model.units[unit].class] -= 1;
        }
    }

    /// The weight of the families of `entry` that still fit.
    pub(super) fn weight(&self, entry: &Entry) -> f64 {
        entry.weight * f64::from(self.free(entry.unit, entry.class))
    }

    /// The number of families of `class` whose `unit` still fits.
    pub(super) fn free(&self, unit: usize, class: usize) -> u32 {
        let size = self.model.class_sizes[class];
        let taken = self.counts[class];
        if taken == 0 || size > 1 {
            return size.saturating_sub(taken);
        }
        // The units of linked families exclude only some of the others.
        let crafting = self.model.crafting;
        let own = crafting.affix(self.model.units[unit].affix);
        let excluded = self.units.iter().any(|&other| {
            let other = &self.model.units[other];
            other.class == class && crafting.affix(other.affix).shares_family(own)
        });
        u32::from(!excluded)
    }
}
