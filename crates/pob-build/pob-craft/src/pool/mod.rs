//! The modifiers that an item can roll, with their weights.

mod affixes;
mod tags;
mod weight;

pub use affixes::{Affix, AffixId, Slot};
pub(crate) use tags::Names;
pub use tags::{FamilyId, GroupId, TagId, TagSet};
pub use weight::{ItemTags, influence_tags, spawn_weight};

use std::collections::HashMap;

use pob_core::Game;
use pob_data_gen::game_data::AffixSource;

use crate::item::CraftItem;
use crate::{Crafting, poe1, poe2};

/// Which modifiers a roll can add, and how a method changes their weights.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct PoolRule {
    /// Tables of the modifiers.
    pub sources: Vec<AffixSource>,
    /// Only this side.
    pub slot: Option<Slot>,
    /// Lowest modifier level. A tier group ([`Affix::group`]) without such a modifier keeps its
    /// highest tier.
    pub min_level: u16,
    /// Highest modifier level.
    pub max_level: Option<u16>,
    /// Only modifiers with one of these tags, if not empty.
    pub with_any_tag: Vec<TagId>,
    /// Only modifiers without these tags.
    pub without_tags: Vec<TagId>,
    /// Only modifiers whose weight comes from one of these item tags, if not empty.
    pub weight_from: Vec<TagId>,
    /// Tags that the item has only for this roll.
    pub extra_item_tags: Vec<TagId>,
    /// Percent of the weight for each modifier tag. The percents of several tags multiply.
    pub tag_percent: Vec<(TagId, u32)>,
    /// Percent of the weight for modifiers that have at least one of the tags.
    pub any_tag_percent: Option<(Vec<TagId>, u32)>,
    /// Modifiers outside of `sources` that the roll can also add.
    pub added: Vec<AffixId>,
    /// Excludes modifiers without tags.
    pub no_tagless: bool,
}

impl PoolRule {
    /// The rule of a roll from `sources` without changes.
    #[must_use]
    pub fn of(sources: &[AffixSource]) -> Self {
        Self {
            sources: sources.to_vec(),
            ..Self::default()
        }
    }

    /// The factor on the weight of `affix`, or `None` when the rule excludes it.
    fn factor(&self, affix: &Affix) -> Option<f64> {
        let any = |tags: &[TagId]| tags.iter().any(|&tag| affix.has_tag(tag));
        let allowed = self.max_level.is_none_or(|max| affix.level <= max)
            && self.slot.is_none_or(|slot| affix.slot() == Some(slot))
            && (self.with_any_tag.is_empty() || any(&self.with_any_tag))
            && !any(&self.without_tags)
            && !(self.no_tagless && affix.mod_tags.is_empty());
        if !allowed {
            return None;
        }
        let by_tag: f64 = self
            .tag_percent
            .iter()
            .filter(|(tag, _)| affix.has_tag(*tag))
            .map(|&(_, percent)| f64::from(percent) / 100.0)
            .product();
        let by_any = match &self.any_tag_percent {
            Some((tags, percent)) if any(tags) => f64::from(*percent) / 100.0,
            _ => 1.0,
        };
        Some(by_tag * by_any)
    }
}

/// One modifier of a pool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoolEntry {
    /// The modifier.
    pub affix: AffixId,
    /// Its side.
    pub slot: Slot,
    /// Its weight.
    pub weight: f64,
}

/// The modifiers that a rule allows on an item with certain tags, before the modifiers that are on
/// the item exclude some of them.
#[derive(Debug, Clone, Default)]
pub struct Pool {
    entries: [Vec<PoolEntry>; 2],
    /// Running sums of the weights of each side.
    sums: [Vec<f64>; 2],
}

impl Pool {
    fn new(entries: [Vec<PoolEntry>; 2]) -> Self {
        let sums = entries.each_ref().map(|side| {
            side.iter()
                .scan(0.0, |sum, entry| {
                    *sum += entry.weight;
                    Some(*sum)
                })
                .collect()
        });
        Self { entries, sums }
    }

    /// The entries of one side.
    #[must_use]
    pub fn side(&self, slot: Slot) -> &[PoolEntry] {
        &self.entries[slot.index()]
    }

    /// The entries of both sides.
    pub fn entries(&self) -> impl Iterator<Item = &PoolEntry> {
        self.entries.iter().flatten()
    }

    /// The sum of the weights of one side.
    #[must_use]
    pub fn total(&self, slot: Slot) -> f64 {
        self.sums[slot.index()].last().copied().unwrap_or(0.0)
    }

    /// The entry of `slot` at `point`, a number from 0 up to [`Self::total`].
    #[must_use]
    pub fn at(&self, slot: Slot, point: f64) -> Option<PoolEntry> {
        let sums = &self.sums[slot.index()];
        let index = sums.partition_point(|&sum| sum <= point);
        self.side(slot)
            .get(index.min(sums.len().saturating_sub(1)))
            .copied()
    }
}

/// The tags of an item for one roll.
struct RollTags<'a> {
    all: &'a TagSet,
    influence: &'a TagSet,
}

impl ItemTags<TagId> for RollTags<'_> {
    fn has(&self, tag: TagId) -> bool {
        self.all.contains(tag)
    }

    fn is_influence_tag(&self, tag: TagId) -> bool {
        self.influence.contains(tag)
    }
}

/// One line of the pool list of the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoolChance {
    /// The modifier, its side, and its weight.
    pub entry: PoolEntry,
    /// Chance that the next single roll adds it.
    pub chance: f64,
}

impl Crafting {
    /// The rule of a normal roll on `item`: the modifiers of its base. `None` when the data has no
    /// such base.
    #[must_use]
    pub fn base_rule(&self, item: &CraftItem) -> Option<PoolRule> {
        let base = self.base(item.base)?;
        Some(match self.game {
            Game::Poe1 => PoolRule::of(poe1::sources_of(base)),
            Game::Poe2 => PoolRule::of(&[poe2::source_of(base)]),
        })
    }

    /// The pool of `rule` for `item`, without regard to the slots and families that are taken.
    #[must_use]
    pub fn build_pool(&self, item: &CraftItem, rule: &PoolRule) -> Pool {
        let influence = self.influence_tag_set(item);
        let mut all = self.item_tags(item);
        for &tag in &rule.extra_item_tags {
            all.insert(tag);
        }
        let tags = RollTags {
            all: &all,
            influence: &influence,
        };
        let mut entries = [Vec::new(), Vec::new()];
        let in_sources = rule
            .sources
            .iter()
            .flat_map(|source| self.affixes_of(*source).iter().copied());
        for id in in_sources.chain(rule.added.iter().copied()) {
            let affix = self.affix(id);
            let Some(slot) = affix.slot() else {
                continue;
            };
            if affix.level > item.item_level {
                continue;
            }
            let Some(factor) = rule.factor(affix).filter(|factor| *factor > 0.0) else {
                continue;
            };
            // Upstream gives elevated modifiers a weight, but no roll adds them.
            let Some((weight, from)) = spawn_weight(
                affix.weights.iter().copied(),
                affix.multipliers.iter().copied(),
                false,
                &tags,
            ) else {
                continue;
            };
            if !rule.weight_from.is_empty() && !rule.weight_from.contains(&from) {
                continue;
            }
            entries[slot.index()].push(PoolEntry {
                affix: id,
                slot,
                weight: f64::from(weight) * factor,
            });
        }
        if rule.min_level > 0 {
            for side in &mut entries {
                self.keep_high_tiers(side, rule.min_level);
            }
        }
        Pool::new(entries)
    }

    /// Removes the modifiers of a side with a level below `min_level`.
    ///
    /// `BetterCurrencyMinimumLevel`: "except if a specific Modifier type would be excluded entirely
    /// from being able to roll". Assumption: such a type keeps the highest tier that the item level
    /// allows, because the client does not say which tiers stay.
    fn keep_high_tiers(&self, side: &mut Vec<PoolEntry>, min_level: u16) {
        let mut highest: HashMap<GroupId, u16> = HashMap::new();
        for entry in &*side {
            let affix = self.affix(entry.affix);
            let level = highest.entry(affix.group).or_default();
            *level = affix.level.max(*level);
        }
        side.retain(|entry| {
            let affix = self.affix(entry.affix);
            affix.level >= min_level.min(highest[&affix.group])
        });
    }

    /// The modifiers that the next roll of `rule` can add to `item`, with their chances.
    #[must_use]
    pub fn pool(&self, item: &CraftItem, rule: &PoolRule) -> Vec<PoolChance> {
        let pool = self.build_pool(item, rule);
        let open: Vec<PoolEntry> = pool
            .entries()
            .filter(|entry| self.open_slots(item, entry.slot) > 0 && self.fits(item, entry.affix))
            .copied()
            .collect();
        let total: f64 = open.iter().map(|entry| entry.weight).sum();
        open.into_iter()
            .map(|entry| PoolChance {
                entry,
                chance: entry.weight / total,
            })
            .collect()
    }
}
