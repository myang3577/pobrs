//! Applies steps to items with random results.

use std::collections::HashMap;
use std::sync::Arc;

use crate::Crafting;
use crate::item::{CraftItem, Influence, ItemMod, ModKind};
use crate::pool::{AffixId, Pool, PoolEntry, PoolRule, Slot, TagId};
use crate::rng::Rng;
use crate::step::{ModFilter, RollCount, Step};

/// Random picks that a taken family can waste before the roll lists the modifiers that fit.
const MAX_REJECTIONS: u32 = 12;

/// What a pool depends on besides its rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PoolKey {
    base: u32,
    item_level: u16,
    influences: Vec<Influence>,
    extra_tags: Vec<TagId>,
    weight_tags: Vec<TagId>,
}

/// Chooses one of the modifiers that a reveal shows, by its position.
pub type Choose<'c> = &'c dyn Fn(&CraftItem, &[AffixId]) -> usize;

/// Applies steps to items. It keeps the pools that it built, so use one for many items.
pub struct Sampler<'a> {
    crafting: &'a Crafting,
    rng: Rng,
    pools: HashMap<PoolRule, HashMap<PoolKey, Arc<Pool>>>,
}

impl<'a> Sampler<'a> {
    /// Creates a sampler. The same `seed` gives the same results.
    #[must_use]
    pub fn new(crafting: &'a Crafting, seed: u64) -> Self {
        Self {
            crafting,
            rng: Rng::new(seed),
            pools: HashMap::new(),
        }
    }

    /// The random generator.
    pub const fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }

    /// Applies `steps` to `item`. `choose` picks the modifier of each reveal.
    pub fn apply(&mut self, item: &mut CraftItem, steps: &[Step], choose: Choose<'_>) {
        for step in steps {
            self.apply_step(item, step, choose);
        }
    }

    fn apply_step(&mut self, item: &mut CraftItem, step: &Step, choose: Choose<'_>) {
        match step {
            Step::SetRarity(_) | Step::AddInfluence(_) | Step::Corrupt | Step::Clear(_) => {
                step.apply_certain(self.crafting, item);
            }
            Step::Remove {
                count,
                filter,
                lowest_level,
            } => {
                for _ in 0..*count {
                    self.remove(item, filter, *lowest_level);
                }
            }
            Step::AddOneOf {
                affixes,
                kind,
                fractured,
            } => self.add_one_of(item, affixes, (*kind, *fractured)),
            Step::Roll { count, rule } => self.roll(item, count, rule),
            Step::AddUnrevealed { count, slot } => self.add_unrevealed(item, count, *slot),
            Step::Reveal {
                options,
                guaranteed,
                rerolls,
                rule,
                kind,
            } => {
                // The player rerolls only options that are not good enough, so the best one of all
                // options is the result.
                let shown: Vec<AffixId> = (0..=*rerolls)
                    .flat_map(|_| self.reveal_options(item, *options, guaranteed, rule))
                    .collect();
                if !shown.is_empty() {
                    let at = choose(item, &shown).min(shown.len() - 1);
                    reveal(item, shown[at], *kind);
                }
            }
            Step::Fracture(filter) => {
                let positions = filter.positions(self.crafting, item);
                if !positions.is_empty()
                    && let ItemMod::Known { fractured, .. } =
                        &mut item.mods[positions[self.rng.below(positions.len())]]
                {
                    *fractured = true;
                }
            }
            Step::ReplaceOneOf(pairs) => self.replace_one_of(item, pairs),
            Step::SetImplicit { removes, affixes } => {
                item.implicits.retain(|affix| !removes.contains(affix));
                let weights = affixes.iter().map(|&(_, weight)| f64::from(weight));
                if let Some(at) = self.rng.pick(weights) {
                    item.add_implicit(affixes[at].0);
                }
            }
            Step::Chance { percent, steps } => {
                if self.rng.unit() * 100.0 < f64::from(*percent) {
                    self.apply(item, steps, choose);
                }
            }
        }
    }

    fn remove(&mut self, item: &mut CraftItem, filter: &ModFilter, lowest_level: bool) {
        let mut positions = filter.positions(self.crafting, item);
        if lowest_level {
            keep_lowest_level(self.crafting, item, &mut positions);
        }
        if !positions.is_empty() {
            item.mods.remove(positions[self.rng.below(positions.len())]);
        }
    }

    fn add_one_of(
        &mut self,
        item: &mut CraftItem,
        affixes: &[(AffixId, u32)],
        (kind, fractured): (ModKind, bool),
    ) {
        let open: Vec<(AffixId, Slot, u32)> = self.crafting.open_affixes(item, affixes);
        let weights = open.iter().map(|&(_, _, weight)| f64::from(weight));
        if let Some(at) = self.rng.pick(weights) {
            let (affix, slot, _) = open[at];
            item.mods.push(ItemMod::Known {
                affix,
                slot,
                kind,
                fractured,
            });
        }
    }

    fn add_unrevealed(&mut self, item: &mut CraftItem, count: &RollCount, slot: Option<Slot>) {
        for _ in 0..self.missing(item, count) {
            let open: Vec<Slot> = self.crafting.open_sides(item, slot);
            if open.is_empty() {
                return;
            }
            let slot = open[self.rng.below(open.len())];
            item.mods.push(ItemMod::Unrevealed { slot });
        }
    }

    fn replace_one_of(&mut self, item: &mut CraftItem, pairs: &[(AffixId, AffixId)]) {
        let open = self.crafting.open_replacements(item, pairs);
        if !open.is_empty() {
            let (at, affix) = open[self.rng.below(open.len())];
            replace(item, at, affix);
        }
    }

    /// The number of modifiers that `count` adds to `item`.
    fn missing(&mut self, item: &CraftItem, count: &RollCount) -> usize {
        match count {
            RollCount::Add(count) => usize::from(*count),
            RollCount::Total(chances) => {
                let weights = chances.0.iter().map(|&(_, weight)| f64::from(weight));
                self.rng.pick(weights).map_or(0, |at| {
                    usize::from(chances.0[at].0).saturating_sub(item.mods.len())
                })
            }
        }
    }

    fn roll(&mut self, item: &mut CraftItem, count: &RollCount, rule: &PoolRule) {
        let mut left = self.missing(item, count);
        if left == 0 {
            return;
        }
        let mut pool = self.pool_of(item, rule);
        while left > 0 {
            let Some(entry) = self.pick(item, &pool) else {
                return;
            };
            item.mods.push(ItemMod::Known {
                affix: entry.affix,
                slot: entry.slot,
                kind: ModKind::Rolled,
                fractured: false,
            });
            left -= 1;
            if left > 0 && self.crafting.changes_weights(entry.affix) {
                pool = self.pool_of(item, rule);
            }
        }
    }

    /// Picks a modifier that fits, in proportion to the weights.
    fn pick(&mut self, item: &CraftItem, pool: &Pool) -> Option<PoolEntry> {
        let total_of = |slot: Slot| {
            if self.crafting.open_slots(item, slot) > 0 {
                pool.total(slot)
            } else {
                0.0
            }
        };
        let [prefixes, suffixes] = Slot::ALL.map(total_of);
        let total = prefixes + suffixes;
        if total <= 0.0 {
            return None;
        }
        // A pick that does not fit counts as no pick. This gives the same chances as a list of the
        // modifiers that fit, and it is faster because most picks fit.
        for _ in 0..MAX_REJECTIONS {
            let point = self.rng.unit() * total;
            let entry = if point < prefixes {
                pool.at(Slot::Prefix, point)
            } else {
                pool.at(Slot::Suffix, point - prefixes)
            }?;
            if self.crafting.fits(item, entry.affix) {
                return Some(entry);
            }
        }
        let open: Vec<PoolEntry> = self.crafting.open_entries(item, pool);
        let at = self.rng.pick(open.iter().map(|entry| entry.weight))?;
        Some(open[at])
    }

    /// The different modifiers that a reveal shows for the first unrevealed modifier of `item`.
    /// The first one has a tag of `guaranteed`, if not empty. Empty when the item has none.
    pub fn reveal_options(
        &mut self,
        item: &CraftItem,
        options: u8,
        guaranteed: &[TagId],
        rule: &PoolRule,
    ) -> Vec<AffixId> {
        let Some(slot) = unrevealed_slot(item) else {
            return Vec::new();
        };
        let pool = self.pool_of(item, rule);
        let mut open: Vec<PoolEntry> = pool
            .side(slot)
            .iter()
            .filter(|entry| self.crafting.fits(item, entry.affix))
            .copied()
            .collect();
        let mut shown = Vec::new();
        while shown.len() < usize::from(options) {
            let only_guaranteed = shown.is_empty() && !guaranteed.is_empty();
            let weights = open.iter().map(|entry| {
                let affix = self.crafting.affix(entry.affix);
                if only_guaranteed && !guaranteed.iter().any(|&tag| affix.has_tag(tag)) {
                    0.0
                } else {
                    entry.weight
                }
            });
            let Some(at) = self.rng.pick(weights) else {
                break;
            };
            let picked = self.crafting.affix(open[at].affix);
            shown.push(open[at].affix);
            open.retain(|entry| !self.crafting.affix(entry.affix).shares_family(picked));
        }
        shown
    }

    /// The pool of `rule` for `item`, built once for all items with the same tags and level.
    pub fn pool_of(&mut self, item: &CraftItem, rule: &PoolRule) -> Arc<Pool> {
        let key = PoolKey {
            base: item.base,
            item_level: item.item_level,
            influences: item.influences.clone(),
            extra_tags: item.extra_tags.clone(),
            weight_tags: self.crafting.weight_tags(item),
        };
        if !self.pools.contains_key(rule) {
            self.pools.insert(rule.clone(), HashMap::new());
        }
        let by_item = self.pools.entry(rule.clone()).or_default();
        Arc::clone(
            by_item
                .entry(key)
                .or_insert_with(|| Arc::new(self.crafting.build_pool(item, rule))),
        )
    }
}

/// The side of the first unrevealed modifier.
#[must_use]
pub fn unrevealed_slot(item: &CraftItem) -> Option<Slot> {
    item.mods.iter().find_map(|item_mod| match item_mod {
        ItemMod::Unrevealed { slot } => Some(*slot),
        ItemMod::Known { .. } => None,
    })
}

/// Puts `affix` in place of the first unrevealed modifier of `item`.
pub fn reveal(item: &mut CraftItem, affix: AffixId, kind: ModKind) {
    let hidden = item
        .mods
        .iter_mut()
        .find(|item_mod| matches!(item_mod, ItemMod::Unrevealed { .. }));
    if let Some(item_mod) = hidden {
        *item_mod = ItemMod::Known {
            affix,
            slot: item_mod.slot(),
            kind,
            fractured: false,
        };
    }
}

/// Changes the modifier at `at` into `affix`, and keeps the rest.
pub(crate) fn replace(item: &mut CraftItem, at: usize, affix: AffixId) {
    if let ItemMod::Known { affix: own, .. } = &mut item.mods[at] {
        *own = affix;
    }
}

/// Keeps the positions of the modifiers with the lowest level.
pub(crate) fn keep_lowest_level(crafting: &Crafting, item: &CraftItem, positions: &mut Vec<usize>) {
    let level = |at: usize| {
        item.mods[at]
            .affix()
            .map_or(0, |affix| crafting.affix(affix).level)
    };
    if let Some(lowest) = positions.iter().map(|&at| level(at)).min() {
        positions.retain(|&at| level(at) == lowest);
    }
}

impl Crafting {
    /// The entries of `pool` that still fit on `item`.
    #[must_use]
    pub fn open_entries(&self, item: &CraftItem, pool: &Pool) -> Vec<PoolEntry> {
        Slot::ALL
            .iter()
            .filter(|slot| self.open_slots(item, **slot) > 0)
            .flat_map(|slot| pool.side(*slot))
            .filter(|entry| self.fits(item, entry.affix))
            .copied()
            .collect()
    }

    /// The modifiers of a weighted list that still fit on `item`, with their sides.
    #[must_use]
    pub fn open_affixes(
        &self,
        item: &CraftItem,
        affixes: &[(AffixId, u32)],
    ) -> Vec<(AffixId, Slot, u32)> {
        affixes
            .iter()
            .filter_map(|&(affix, weight)| Some((affix, self.affix(affix).slot()?, weight)))
            .filter(|&(affix, slot, _)| self.open_slots(item, slot) > 0 && self.fits(item, affix))
            .collect()
    }

    /// The sides of `item` with an open slot, or only `slot`.
    #[must_use]
    pub fn open_sides(&self, item: &CraftItem, slot: Option<Slot>) -> Vec<Slot> {
        Slot::ALL
            .into_iter()
            .filter(|side| slot.is_none_or(|slot| slot == *side))
            .filter(|side| self.open_slots(item, *side) > 0)
            .collect()
    }

    /// The positions of the modifiers that a pair can change, with the new modifier.
    #[must_use]
    pub fn open_replacements(
        &self,
        item: &CraftItem,
        pairs: &[(AffixId, AffixId)],
    ) -> Vec<(usize, AffixId)> {
        let fits_at = |at: usize, new: AffixId| {
            item.mods.iter().enumerate().all(|(other, item_mod)| {
                other == at
                    || item_mod
                        .affix()
                        .is_none_or(|own| !self.affix(own).shares_family(self.affix(new)))
            })
        };
        pairs
            .iter()
            .filter_map(|&(old, new)| {
                let at = item.mods.iter().position(|item_mod| {
                    item_mod.affix() == Some(old) && !item_mod.is_fractured()
                })?;
                fits_at(at, new).then_some((at, new))
            })
            .collect()
    }
}
