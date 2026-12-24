//! Crafted modifiers that protect other modifiers or exclude them from a roll.

use pob_data_gen::game_data::AffixSource;

use super::subject::Subject;
use crate::method::NotUsable;
use crate::pool::{AffixId, PoolRule, Slot, TagId};
use crate::step::ModFilter;

/// "Can have up to 3 Crafted Modifiers".
pub(super) const MORE_CRAFTED: &str = "ItemGenerationCanHaveMultipleCraftedMods";

/// Client groups of "Prefix Modifiers cannot be changed" and "Suffix Modifiers cannot be changed".
pub(super) const LOCKS: [(&str, Slot); 2] = [
    ("ItemGenerationCannotChangePrefixes", Slot::Prefix),
    ("ItemGenerationCannotChangeSuffixes", Slot::Suffix),
];

/// Client groups of "1 Prefix Modifier cannot be changed" and its variants.
pub(super) const COUNT_LOCKS: [(&str, Slot); 2] = [
    ("ItemGenerationCannotChangePrefixesCount", Slot::Prefix),
    ("ItemGenerationCannotChangeSuffixesCount", Slot::Suffix),
];

/// Client groups of "Cannot roll Attack Modifiers" and "Cannot roll Caster Modifiers".
pub(super) const EXCLUDED: [(&str, &str); 2] = [
    ("ItemGenerationCannotRollAttackAffixes", "attack"),
    ("ItemGenerationCannotRollCasterAffixes", "caster"),
];

/// A part of the client ids of "2 Prefix Modifiers cannot be changed" and its variants.
pub(super) const TWO: &str = "CannotChangeTwo";

/// What the crafted modifiers of an item protect and exclude.
#[derive(Default)]
pub(super) struct Protection {
    locked: Vec<Slot>,
    /// Sides with more modifiers than a crafted modifier protects. The client does not say which
    /// ones it protects.
    partial: Vec<Slot>,
    excluded: Vec<TagId>,
}

impl Protection {
    /// Reads the crafted modifiers of the item.
    pub(super) fn of(subject: &Subject<'_>) -> Self {
        let mut protection = Self::default();
        let crafting = subject.crafting;
        for affix in subject.item.affixes() {
            if crafting.affix(affix).source != AffixSource::Master {
                continue;
            }
            let group = crafting.group_name(crafting.affix(affix).group);
            let find = |locks: &[(&str, Slot); 2]| {
                locks
                    .iter()
                    .find(|(name, _)| *name == group)
                    .map(|&(_, slot)| slot)
            };
            if let Some(slot) = find(&LOCKS) {
                protection.locked.push(slot);
            } else if let Some(slot) = find(&COUNT_LOCKS) {
                if changeable(subject, slot) > locked_count(subject, affix) {
                    protection.partial.push(slot);
                } else {
                    protection.locked.push(slot);
                }
            } else if let Some((_, tag)) = EXCLUDED.iter().find(|(name, _)| *name == group) {
                protection.excluded.extend(crafting.tag(tag));
            }
        }
        protection
    }

    /// The modifiers that a method can remove, or `None` when both sides are protected.
    ///
    /// # Errors
    ///
    /// Returns [`NotUsable::UnknownChances`] when a side is protected in part.
    pub(super) fn removable(&self) -> Result<Option<ModFilter>, NotUsable> {
        let [prefixes, suffixes] = Slot::ALL.map(|slot| self.is_locked(slot));
        Ok(match (prefixes?, suffixes?) {
            (false, false) => Some(ModFilter::default()),
            (true, false) => Some(ModFilter::side(Slot::Suffix)),
            (false, true) => Some(ModFilter::side(Slot::Prefix)),
            (true, true) => None,
        })
    }

    /// The modifiers of one side that a method can remove.
    ///
    /// # Errors
    ///
    /// Returns [`NotUsable::UnknownChances`] when the side is protected in part.
    pub(super) fn removable_on(&self, slot: Slot) -> Result<Option<ModFilter>, NotUsable> {
        Ok((!self.is_locked(slot)?).then(|| ModFilter::side(slot)))
    }

    /// Whether the side is protected.
    ///
    /// # Errors
    ///
    /// Returns [`NotUsable::UnknownChances`] when it is protected in part.
    pub(super) fn is_locked(&self, slot: Slot) -> Result<bool, NotUsable> {
        if self.locked.contains(&slot) {
            Ok(true)
        } else if self.partial.contains(&slot) {
            Err(NotUsable::UnknownChances)
        } else {
            Ok(false)
        }
    }

    /// The rule of a normal roll without the excluded modifiers.
    pub(super) fn rule(&self, subject: &Subject<'_>) -> PoolRule {
        PoolRule {
            without_tags: self.excluded.clone(),
            ..subject.rule()
        }
    }
}

/// The modifiers of a side that are not fractured.
fn changeable(subject: &Subject<'_>, slot: Slot) -> usize {
    subject
        .item
        .mods
        .iter()
        .filter(|item_mod| item_mod.slot() == slot && !item_mod.is_fractured())
        .count()
}

/// How many modifiers the crafted modifier protects. Only its client id tells the number.
fn locked_count(subject: &Subject<'_>, affix: AffixId) -> usize {
    let id = &subject.crafting.affix(affix).id;
    let two = subject
        .crafting
        .data()
        .bench
        .iter()
        .any(|def| def.affix_id == *id && def.mod_id.contains(TWO));
    if two { 2 } else { 1 }
}
