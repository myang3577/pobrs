//! Collects the final items.

use std::collections::BTreeMap;

use super::Stop;
use super::model::Model;
use crate::item::CraftItem;
use crate::pool::AffixId;

/// What the target reads of an item.
#[derive(Debug, Clone, Copy)]
pub(super) struct Progress {
    /// Bits of the requirements that the item meets.
    pub(super) meets: u64,
    pub(super) blocked: bool,
}

impl Progress {
    /// The progress with one more modifier.
    pub(super) fn with(self, model: &Model<'_>, unit: usize) -> Self {
        let unit = &model.units[unit];
        Self {
            meets: self.meets | unit.meets,
            blocked: self.blocked || unit.blocked,
        }
    }
}

/// The part of an item that the result needs.
#[derive(Debug, Clone)]
pub(super) struct Summary {
    pub(super) units: Vec<usize>,
    pub(super) progress: Progress,
    implicits: Vec<AffixId>,
}

/// Sums the chances of the final items.
pub(super) struct Sink<'m, 'a> {
    model: &'m Model<'a>,
    success: f64,
    /// Chance of each unit, when the result lists each modifier. It counts an item twice that has
    /// the unit twice.
    units: Vec<f64>,
    implicits: BTreeMap<AffixId, f64>,
}

impl<'m, 'a> Sink<'m, 'a> {
    pub(super) fn new(model: &'m Model<'a>) -> Self {
        Self {
            model,
            success: 0.0,
            units: vec![0.0; model.units.len()],
            implicits: BTreeMap::new(),
        }
    }

    /// The parts of `item` that the result needs.
    pub(super) fn summary(&self, item: &CraftItem) -> Result<Summary, Stop> {
        let implicits = item.implicits.iter().copied();
        let start = Progress {
            meets: implicits
                .clone()
                .fold(0, |bits, affix| bits | self.model.meets(affix)),
            blocked: implicits.clone().any(|affix| self.model.blocks(affix)),
        };
        let units = self.model.units_on(item)?;
        Ok(Summary {
            progress: units
                .iter()
                .fold(start, |progress, &unit| progress.with(self.model, unit)),
            units,
            implicits: item.implicits.clone(),
        })
    }

    /// Adds a final item with `chance`: `start` and the units `added`, with their `progress`.
    pub(super) fn add(
        &mut self,
        start: &Summary,
        added: impl Iterator<Item = usize>,
        progress: Progress,
        chance: f64,
    ) {
        if let Some(target) = self.model.target {
            let met = progress.meets.count_ones() as usize >= target.min_required;
            if met && !progress.blocked {
                self.success += chance;
            }
            return;
        }
        for unit in start.units.iter().copied().chain(added) {
            self.units[unit] += chance;
        }
        for affix in &start.implicits {
            *self.implicits.entry(*affix).or_default() += chance;
        }
    }

    /// The chance of the target.
    pub(super) const fn success(&self) -> f64 {
        self.success
    }

    /// The chance of each modifier, by modifier.
    pub(super) fn by_affix(self) -> Vec<(AffixId, f64)> {
        let mut chances = self.implicits;
        for (unit, chance) in self.units.into_iter().enumerate() {
            for (affix, share) in self.model.members(unit) {
                *chances.entry(affix).or_default() += chance * share;
            }
        }
        chances
            .into_iter()
            .filter(|(_, chance)| *chance > 0.0)
            .collect()
    }
}
