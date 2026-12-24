//! Eldritch and corrupted implicit modifiers.

use std::cmp::Ordering;

use pob_data_gen::game_data::{AffixSource, AffixType};

use super::subject::Subject;
use crate::Crafting;
use crate::item::{CraftItem, Rarity};
use crate::method::NotUsable;
use crate::pool::{Affix, Slot};
use crate::step::Step;

/// The number of eldritch tiers. The embers and ichors of strength 1 add the lowest one.
const TIERS: u8 = 6;

/// The tier of an eldritch implicit modifier; 1 is the strongest. The spawn weights name it:
/// `no_tier_6_eldritch_implicit` excludes the modifiers of tier 6.
fn tier(crafting: &Crafting, affix: &Affix) -> Option<u8> {
    affix.weights.iter().find_map(|&(tag, _)| {
        crafting
            .tag_name(tag)
            .strip_prefix("no_tier_")?
            .strip_suffix("_eldritch_implicit")?
            .parse()
            .ok()
    })
}

/// The tier of the eldritch implicit modifier of `kind` on `item`.
fn tier_on(crafting: &Crafting, item: &CraftItem, kind: AffixType) -> Option<u8> {
    item.implicits
        .iter()
        .map(|&id| crafting.affix(id))
        .find(|affix| affix.kind == kind)
        .and_then(|affix| tier(crafting, affix))
}

/// Whether the item has an eldritch implicit modifier.
pub(super) fn is_eldritch(subject: &Subject<'_>) -> bool {
    [AffixType::Exarch, AffixType::Eater]
        .into_iter()
        .any(|kind| tier_on(subject.crafting, subject.item, kind).is_some())
}

/// The side that the dominant eldritch implicit modifier selects: prefixes for The Searing Exarch,
/// suffixes for The Eater of Worlds. The stronger tier is dominant.
pub(super) fn dominant_side(subject: &Subject<'_>) -> Result<Slot, NotUsable> {
    let tier = |kind| tier_on(subject.crafting, subject.item, kind).unwrap_or(TIERS + 1);
    let (exarch, eater) = (tier(AffixType::Exarch), tier(AffixType::Eater));
    match exarch.cmp(&eater) {
        Ordering::Less => Ok(Slot::Prefix),
        Ordering::Greater => Ok(Slot::Suffix),
        Ordering::Equal => Err(NotUsable::NoDominant),
    }
}

/// Checks that the base lets methods change its implicit modifiers.
const fn check_can_change(subject: &Subject<'_>) -> Result<(), NotUsable> {
    if subject.base.fixed_implicits {
        return Err(NotUsable::ItemClass);
    }
    Ok(())
}

/// Adds an eldritch implicit modifier of `kind`. It replaces every implicit modifier except that
/// of the other kind.
pub(super) fn eldritch(
    subject: &Subject<'_>,
    kind: AffixType,
    strength: u8,
) -> Result<Vec<Step>, NotUsable> {
    check_can_change(subject)?;
    let wanted = (TIERS + 1).checked_sub(strength);
    let affixes = subject.implicit_pool(AffixSource::Eldritch, kind, |affix| {
        wanted.is_some() && tier(subject.crafting, affix) == wanted
    })?;
    subject.check(&[Rarity::Normal, Rarity::Magic, Rarity::Rare])?;
    if !subject.item.influences.is_empty() {
        return Err(NotUsable::Influenced);
    }
    let other = match kind {
        AffixType::Exarch => AffixType::Eater,
        _ => AffixType::Exarch,
    };
    let removes = subject
        .item
        .implicits
        .iter()
        .copied()
        .filter(|&id| subject.crafting.affix(id).kind != other)
        .collect();
    Ok(vec![Step::SetImplicit { removes, affixes }])
}

/// Replaces the implicit modifiers with a corrupted one and corrupts the item. The client does not
/// hold the chance of this outcome, only the weights inside it.
pub(super) fn corrupt(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    check_can_change(subject)?;
    let affixes = subject.implicit_pool(AffixSource::Corrupted, AffixType::Corrupted, |_| true)?;
    subject.check(&[Rarity::Normal, Rarity::Magic, Rarity::Rare])?;
    Ok(vec![
        Step::SetImplicit {
            removes: subject.item.implicits.clone(),
            affixes,
        },
        Step::Corrupt,
    ])
}
