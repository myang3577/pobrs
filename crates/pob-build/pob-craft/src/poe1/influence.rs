//! Influences and their modifiers.

use pob_data_gen::crafting::CurrencyDef;
use pob_data_gen::game_data::AffixSource;

use super::implicits;
use super::protection::Protection;
use super::subject::Subject;
use crate::item::{Influence, Rarity};
use crate::method::NotUsable;
use crate::pool::{Affix, AffixId, PoolRule, TagId};
use crate::step::{ModFilter, RollCount, Step};

/// `CurrencyItems.Action` of the Awakener's Orb.
pub(super) const AWAKENER: &str = "transfer_item_influence";

/// `ClientStrings`, `ItemErrorItemLevelNotHighEnough`: "Item cannot gain any Influence Modifiers
/// because its Item Level is below 68."
const MIN_ITEM_LEVEL: u16 = 68;

/// The influence that the description of an influence exalted orb names.
fn added_by(def: &CurrencyDef) -> Option<Influence> {
    let name = def
        .description
        .strip_prefix("Adds ")?
        .split_whitespace()
        .next()?;
    Influence::ALL
        .into_iter()
        .find(|&influence| influence.name() == name)
}

/// The tags that the influences of the item give it.
pub(super) fn own_tags(subject: &Subject<'_>) -> Vec<TagId> {
    subject
        .item
        .influences
        .iter()
        .flat_map(|&influence| {
            subject
                .crafting
                .influence_tag_ids(subject.item.base, influence)
        })
        .copied()
        .collect()
}

/// Whether the weights of `affix` name one of the influence tags `tags`.
pub(super) fn is_of(affix: &Affix, tags: &[TagId]) -> bool {
    affix.weights.iter().any(|(tag, _)| tags.contains(tag))
}

/// Adds an influence and one of its modifiers.
pub(super) fn exalted(subject: &Subject<'_>, def: &CurrencyDef) -> Result<Vec<Step>, NotUsable> {
    let influence = added_by(def).ok_or(NotUsable::Unknown)?;
    check_takes(subject, influence)?;
    subject.check(&[Rarity::Rare])?;
    check_can_gain(subject)?;
    if !subject.item.influences.is_empty() {
        return Err(NotUsable::Influenced);
    }
    let mut influenced = subject.item.clone();
    influenced.add_influence(influence);
    let rule = PoolRule {
        weight_from: subject
            .crafting
            .influence_tag_ids(subject.item.base, influence)
            .to_vec(),
        ..Protection::of(subject).rule(subject)
    };
    subject.check_rolls(&influenced, &rule)?;
    Ok(vec![
        Step::AddInfluence(influence),
        Step::Roll {
            count: RollCount::Add(1),
            rule,
        },
    ])
}

/// Checks that modifiers of `influence` exist for the base.
fn check_takes(subject: &Subject<'_>, influence: Influence) -> Result<(), NotUsable> {
    let tags = subject
        .crafting
        .influence_tag_ids(subject.item.base, influence);
    let exist = subject
        .sources()
        .iter()
        .flat_map(|&source| subject.crafting.affixes_of(source))
        .any(|&id| is_of(subject.crafting.affix(id), tags));
    if exist {
        Ok(())
    } else {
        Err(NotUsable::ItemClass)
    }
}

/// Checks that the item can gain influence modifiers.
///
/// Assumption: a fractured item cannot. The client has the error "Item has Fractured Mods" but does
/// not name the currency, and a Fracturing Orb refuses influenced items.
fn check_can_gain(subject: &Subject<'_>) -> Result<(), NotUsable> {
    if implicits::is_eldritch(subject) {
        return Err(NotUsable::EldritchImplicit);
    }
    if has_fractured(subject) {
        return Err(NotUsable::Fractured);
    }
    if subject.item.item_level < MIN_ITEM_LEVEL {
        return Err(NotUsable::ItemLevel);
    }
    Ok(())
}

/// Reforges the item with its influence and that of `donor`, and at least one modifier of each.
///
/// Assumptions: the description does not say "at least one modifier of each". The client has the
/// error "One or both of the items are of Normal Rarity" and does not name the currency.
pub(super) fn awakener(subject: &Subject<'_>, donor: Influence) -> Result<Vec<Step>, NotUsable> {
    check_takes(subject, donor)?;
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    check_can_gain(subject)?;
    let own = match *subject.item.influences {
        [] => return Err(NotUsable::NotInfluenced),
        [own] if own == donor => return Err(NotUsable::Contradiction),
        [own] => own,
        _ => return Err(NotUsable::Influenced),
    };
    let removes = ModFilter::default();
    let mut left = subject.rare_without(Some(&removes));
    left.add_influence(donor);
    let mut first = vec![Step::AddInfluence(donor)];
    for influence in [own, donor] {
        let rule = PoolRule {
            weight_from: subject
                .crafting
                .influence_tag_ids(subject.item.base, influence)
                .to_vec(),
            ..subject.rule()
        };
        subject.check_rolls(&left, &rule)?;
        first.push(Step::Roll {
            count: RollCount::Add(1),
            rule,
        });
    }
    Ok(subject.reforge(Some(removes), first, subject.rule()))
}

/// The rule that adds an influence modifier to the influenced item.
pub(super) fn own_rule(subject: &Subject<'_>, rule: &PoolRule) -> Result<PoolRule, NotUsable> {
    let weight_from = own_tags(subject);
    if weight_from.is_empty() {
        return Err(NotUsable::NotInfluenced);
    }
    Ok(PoolRule {
        weight_from,
        ..rule.clone()
    })
}

/// Removes an influence modifier and upgrades another one.
pub(super) fn dominance(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    // "Can be used on Body Armours, Boots, Gloves and Helmets".
    if !matches!(
        subject.base.def.item_type.as_str(),
        "Body Armour" | "Boots" | "Gloves" | "Helmet"
    ) {
        return Err(NotUsable::ItemClass);
    }
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    let tags = own_tags(subject);
    if tags.is_empty() {
        return Err(NotUsable::NotInfluenced);
    }
    let protection = Protection::of(subject);
    let mut influenced = Vec::new();
    for item_mod in subject.item.mods.iter().filter(|own| !own.is_fractured()) {
        let own = item_mod.affix().filter(|&id| {
            let affix = subject.crafting.affix(id);
            affix.source == AffixSource::Explicit && is_of(affix, &tags)
        });
        if let Some(own) = own
            && !protection.is_locked(item_mod.slot())?
        {
            influenced.push(own);
        }
    }
    if influenced.len() < 2 {
        return Err(NotUsable::NothingToChange);
    }
    let pairs = influenced
        .iter()
        .filter_map(|&id| Some((id, upgrade(subject, id, &tags)?)))
        .collect();
    Ok(vec![
        Step::Remove {
            count: 1,
            filter: ModFilter {
                among: influenced,
                ..ModFilter::default()
            },
            lowest_level: false,
        },
        Step::ReplaceOneOf(pairs),
    ])
}

/// The next tier of an influence modifier, or the elevated modifier after the highest tier. An
/// elevated modifier stays: the orb only rolls its values again.
pub(super) fn upgrade(subject: &Subject<'_>, id: AffixId, tags: &[TagId]) -> Option<AffixId> {
    let crafting = subject.crafting;
    let own = crafting.affix(id);
    if own.elevated {
        return Some(id);
    }
    let shared: Vec<TagId> = own
        .weights
        .iter()
        .map(|&(tag, _)| tag)
        .filter(|tag| tags.contains(tag))
        .collect();
    let alike = || {
        crafting
            .affixes_of(own.source)
            .iter()
            .copied()
            .filter(|&other| {
                let other = crafting.affix(other);
                other.kind == own.kind && other.shares_family(own) && is_of(other, &shared)
            })
    };
    alike()
        .filter(|&other| {
            let other = crafting.affix(other);
            !other.elevated && other.group == own.group && other.level > own.level
        })
        .min_by_key(|&other| crafting.affix(other).level)
        .or_else(|| {
            let elevated = alike()
                .filter(|&other| crafting.affix(other).elevated)
                .collect();
            elevated_of(subject, own, elevated)
        })
}

/// The one of the elevated modifiers of a family that belongs to `own`. Some families hold several
/// modifiers, such as damage over time of each type. The client names then tell which one it is:
/// the group gets the suffix `Maven`, or the number in the id becomes `Maven`.
fn elevated_of(subject: &Subject<'_>, own: &Affix, mut among: Vec<AffixId>) -> Option<AffixId> {
    let crafting = subject.crafting;
    let group = crafting.group_name(own.group);
    let stem = own
        .id
        .trim_end_matches('_')
        .trim_end_matches(|c: char| c.is_ascii_digit());
    let same_group = |affix: &Affix| {
        let other = crafting.group_name(affix.group);
        other.strip_suffix("Maven").unwrap_or(other) == group
    };
    let same_stem = |affix: &Affix| {
        affix
            .id
            .strip_prefix(stem)
            .is_some_and(|rest| rest.starts_with("Maven"))
    };
    for rule in [&same_group as &dyn Fn(&Affix) -> bool, &same_stem] {
        if among.len() > 1 && among.iter().any(|&id| rule(crafting.affix(id))) {
            among.retain(|&id| rule(crafting.affix(id)));
        }
    }
    match *among {
        [only] => Some(only),
        _ => None,
    }
}

fn has_fractured(subject: &Subject<'_>) -> bool {
    subject.item.mods.iter().any(|own| own.is_fractured())
}

/// `ClientStrings`, `ItemErrorCannotFractureSpecialItems`: "Cannot Fracture Influenced or
/// Fractured Items."
pub(super) fn check_can_fracture(subject: &Subject<'_>) -> Result<(), NotUsable> {
    if !subject.item.influences.is_empty() {
        return Err(NotUsable::Influenced);
    }
    if has_fractured(subject) {
        return Err(NotUsable::Fractured);
    }
    Ok(())
}
