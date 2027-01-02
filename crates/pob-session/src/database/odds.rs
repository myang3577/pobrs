//! The odds that one new random modifier of an item is one that the player wants, from the spawn
//! weights of the modifiers.

use std::collections::{BTreeMap, BTreeSet};

use pob_build::{AffixGroupOption, AffixTierOption, AffixType};

use super::{DetailSection, PoolPart, SectionBody};

/// The most influences that an item can have.
const MAX_INFLUENCES: usize = 2;
/// The item level of a new choice. Almost every tier can roll at it.
pub const DEFAULT_ITEM_LEVEL: u32 = 86;

/// A modifier: its section, and its position in the lists of the section.
pub type AffixId = (usize, usize);

/// Which affixes the item has room for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OpenSlot {
    /// A prefix and a suffix.
    #[default]
    Any,
    /// Only a prefix.
    Prefix,
    /// Only a suffix.
    Suffix,
}

impl OpenSlot {
    /// Whether an affix of `affix_type` fits.
    #[must_use]
    pub const fn fits(self, affix_type: AffixType) -> bool {
        match self {
            Self::Any => true,
            Self::Prefix => matches!(affix_type, AffixType::Prefix),
            Self::Suffix => matches!(affix_type, AffixType::Suffix),
        }
    }
}

/// What the player chooses for the odds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OddsChoices {
    /// The item level. A tier with a higher level cannot roll.
    pub item_level: u32,
    /// The lowest level of the modifiers that the currency adds. 0 for a currency without one.
    pub min_modifier_level: u32,
    /// The room on the item.
    pub slot: OpenSlot,
    /// The sections of the influences of the item.
    influences: Vec<usize>,
    /// The wanted modifiers, each with the position of the worst tier that is good enough.
    wanted: BTreeMap<AffixId, usize>,
    blocked: BTreeSet<AffixId>,
}

impl Default for OddsChoices {
    fn default() -> Self {
        Self {
            item_level: DEFAULT_ITEM_LEVEL,
            min_modifier_level: 0,
            slot: OpenSlot::default(),
            influences: Vec::new(),
            wanted: BTreeMap::new(),
            blocked: BTreeSet::new(),
        }
    }
}

/// The odds of the wanted modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Odds {
    /// The weight of the wanted modifiers.
    pub wanted: u32,
    /// The weight of all modifiers that can roll.
    pub total: u32,
}

impl Odds {
    /// The chance of a wanted modifier, from 0 to 1.
    #[must_use]
    pub fn chance(self) -> f64 {
        chance(self.wanted, self.total)
    }

    /// How many tries give a wanted modifier with a chance of 90%. `None` when no wanted modifier
    /// can roll.
    #[must_use]
    pub fn tries(self) -> Option<f64> {
        match self.wanted {
            0 => None,
            wanted if wanted == self.total => Some(1.),
            _ => Some((0.1_f64.ln() / (1. - self.chance()).ln()).ceil()),
        }
    }
}

/// The chance of `weight` in a pool of `total`, from 0 to 1.
#[must_use]
pub fn chance(weight: u32, total: u32) -> f64 {
    if total == 0 {
        0.
    } else {
        f64::from(weight) / f64::from(total)
    }
}

/// The modifiers of `section` with their positions, when they are a part of the random pool.
fn pool_affixes(
    section: &DetailSection,
) -> Option<(PoolPart, impl Iterator<Item = (usize, &AffixGroupOption)>)> {
    match &section.body {
        SectionBody::Affixes {
            lists,
            pool: Some(part),
            ..
        } => Some((
            *part,
            lists.iter().flat_map(|list| &list.groups).enumerate(),
        )),
        _ => None,
    }
}

impl OddsChoices {
    /// Whether the player wants or blocks a modifier.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.wanted.is_empty() && self.blocked.is_empty() && self.influences.is_empty()
    }

    /// The number of wanted and of blocked modifiers.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (self.wanted.len(), self.blocked.len())
    }

    /// Forgets the wanted and the blocked modifiers, and the influences.
    pub fn clear(&mut self) {
        *self = Self {
            item_level: self.item_level,
            min_modifier_level: self.min_modifier_level,
            slot: self.slot,
            ..Self::default()
        };
    }

    /// Whether the item has the influence of `section`.
    #[must_use]
    pub fn has_influence(&self, section: usize) -> bool {
        self.influences.contains(&section)
    }

    /// Adds or removes the influence of `section`. A third influence replaces the first one.
    pub fn toggle_influence(&mut self, section: usize) {
        if self.has_influence(section) {
            self.influences.retain(|known| *known != section);
        } else {
            self.influences = self.with_influence(section);
        }
    }

    /// The influences after the player adds the one of `section`.
    fn with_influence(&self, section: usize) -> Vec<usize> {
        let mut influences = self.influences.clone();
        if !influences.contains(&section) {
            influences.push(section);
        }
        let extra = influences.len().saturating_sub(MAX_INFLUENCES);
        influences.split_off(extra)
    }

    /// Whether the modifier cannot roll by the choice of the player.
    #[must_use]
    pub fn is_blocked(&self, id: AffixId) -> bool {
        self.blocked.contains(&id)
    }

    /// Blocks a modifier, or allows it again. The player does not want a blocked modifier.
    pub fn toggle_blocked(&mut self, id: AffixId) {
        if !self.blocked.remove(&id) {
            self.blocked.insert(id);
            self.wanted.remove(&id);
        }
    }

    /// The position of the worst tier that the player wants of a modifier.
    #[must_use]
    pub fn wanted_tier(&self, id: AffixId) -> Option<usize> {
        self.wanted.get(&id).copied()
    }

    /// Wants the tiers of a modifier up to the position `tier`, or stops wanting them. A modifier
    /// of an influence of `sections` adds the influence.
    pub fn toggle_wanted(&mut self, sections: &[DetailSection], id: AffixId, tier: usize) {
        if self.wanted.get(&id) == Some(&tier) {
            self.wanted.remove(&id);
            return;
        }
        self.blocked.remove(&id);
        self.wanted.insert(id, tier);
        let part = sections.get(id.0).and_then(pool_affixes);
        if part.is_some_and(|(part, _)| part == PoolPart::Influence) {
            self.influences = self.with_influence(id.0);
        }
    }

    /// Whether the item level is high enough for the currency.
    #[must_use]
    pub const fn can_use_currency(&self) -> bool {
        self.item_level >= self.min_modifier_level
    }

    /// Whether `tier` of `group` can roll at the item level and with the currency. An elevated tier
    /// has no weight and never rolls. The currency never excludes the best tier that the item level
    /// allows.
    #[must_use]
    pub fn allows(&self, group: &AffixGroupOption, tier: &AffixTierOption) -> bool {
        let fits_item =
            |tier: &AffixTierOption| tier.weight > 0 && u32::from(tier.level) <= self.item_level;
        let has_better = || {
            let mut tiers = group.tiers.iter();
            tiers.any(|other| other.level > tier.level && fits_item(other))
        };
        self.can_use_currency()
            && fits_item(tier)
            && (u32::from(tier.level) >= self.min_modifier_level || !has_better())
    }

    /// The weight of `group`: the sum of the tiers that can roll, or 0 when it is blocked.
    #[must_use]
    pub fn weight(&self, id: AffixId, group: &AffixGroupOption) -> u32 {
        if self.is_blocked(id) {
            return 0;
        }
        let tiers = group.tiers.iter().filter(|tier| self.allows(group, tier));
        tiers.map(|tier| tier.weight).sum()
    }

    /// The weight of all modifiers that can roll on an item with `influences`.
    fn total_with(&self, sections: &[DetailSection], influences: &[usize]) -> u32 {
        let sections = sections.iter().enumerate();
        let affixes = sections
            .filter_map(|(index, section)| Some((index, pool_affixes(section)?)))
            .filter(|(index, (part, _))| *part == PoolPart::Normal || influences.contains(index))
            .flat_map(|(index, (_, affixes))| {
                affixes.map(move |(position, group)| ((index, position), group))
            });
        affixes
            .filter(|(_, group)| self.slot.fits(group.affix_type))
            .map(|(id, group)| self.weight(id, group))
            .sum()
    }

    /// The weight of the pool that the modifiers of `section` roll in. For an influence that the
    /// item does not have, this is the pool after the player adds it.
    #[must_use]
    pub fn total_for(&self, sections: &[DetailSection], section: usize) -> u32 {
        let part = sections.get(section).and_then(pool_affixes);
        match part {
            Some((PoolPart::Influence, _)) => {
                self.total_with(sections, &self.with_influence(section))
            }
            _ => self.total_with(sections, &self.influences),
        }
    }

    /// The odds of the wanted modifiers of `sections`.
    #[must_use]
    pub fn odds(&self, sections: &[DetailSection]) -> Odds {
        let wanted = self.wanted.iter().filter_map(|(id, worst)| {
            let (part, mut affixes) = sections.get(id.0).and_then(pool_affixes)?;
            let (_, group) = affixes.find(|(position, _)| *position == id.1)?;
            let can_roll = part == PoolPart::Normal || self.has_influence(id.0);
            if !can_roll || !self.slot.fits(group.affix_type) {
                return None;
            }
            let tiers = group.tiers.iter().take(worst + 1);
            let tiers = tiers.filter(|tier| self.allows(group, tier));
            Some(tiers.map(|tier| tier.weight).sum::<u32>())
        });
        Odds {
            wanted: wanted.sum(),
            total: self.total_with(sections, &self.influences),
        }
    }
}
