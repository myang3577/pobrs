//! Harvest crafts.

use pob_data_gen::crafting::HarvestAction;

use super::influence;
use super::protection::Protection;
use super::subject::Subject;
use crate::item::{ModKind, Rarity};
use crate::method::NotUsable;
use crate::pool::{AffixId, GroupId, PoolRule, Slot, TagId};
use crate::step::{RollCount, Step};

/// The steps of one craft.
pub(super) fn steps(subject: &Subject<'_>, action: &HarvestAction) -> Result<Vec<Step>, NotUsable> {
    if subject.base.def.item_type == "Graft" {
        return Err(NotUsable::ItemClass);
    }
    match action {
        HarvestAction::ReforgeWithTag { tag } => {
            subject.check(&[Rarity::Rare])?;
            let tag = subject.crafting.tag(tag).ok_or(NotUsable::EmptyPool)?;
            reforge_with(subject, |rule| {
                Ok(PoolRule {
                    with_any_tag: vec![tag],
                    ..rule.clone()
                })
            })
        }
        HarvestAction::ReforgeWithInfluence => {
            subject.check(&[Rarity::Rare])?;
            reforge_with(subject, |rule| influence::own_rule(subject, rule))
        }
        HarvestAction::ReforgeTagAffinity { added_percent } => affinity(subject, *added_percent),
        // The client does not hold the chances of the new influences.
        HarvestAction::RerollInfluences => Err(NotUsable::UnknownChances),
        HarvestAction::ReplaceWithTag { tag } => replace_with(subject, tag),
        HarvestAction::ConvertTag { groups, from, to } => convert(subject, groups, from, to),
    }
}

/// Reforges the item. The first new modifier comes from the rule that `first` makes of the rule of
/// the other ones.
fn reforge_with(
    subject: &Subject<'_>,
    first: impl Fn(&PoolRule) -> Result<PoolRule, NotUsable>,
) -> Result<Vec<Step>, NotUsable> {
    let protection = Protection::of(subject);
    let rule = protection.rule(subject);
    let guaranteed = first(&rule)?;
    let removes = protection.removable()?;
    subject.check_rolls(&subject.rare_without(removes.as_ref()), &guaranteed)?;
    let guaranteed = Step::Roll {
        count: RollCount::Add(1),
        rule: guaranteed,
    };
    Ok(subject.reforge(removes, vec![guaranteed], rule))
}

/// Reforges the item with other weights for the modifiers that share a tag with its modifiers.
fn affinity(subject: &Subject<'_>, added_percent: i32) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[Rarity::Rare])?;
    let mut tags: Vec<TagId> = subject
        .item
        .affixes()
        .flat_map(|affix| subject.crafting.affix(affix).mod_tags.iter().copied())
        .collect();
    tags.sort_unstable();
    tags.dedup();
    if tags.is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    let percent = u32::try_from(added_percent.saturating_add(100)).unwrap_or(0);
    let protection = Protection::of(subject);
    let rule = PoolRule {
        any_tag_percent: Some((tags, percent)),
        ..protection.rule(subject)
    };
    Ok(subject.reforge(protection.removable()?, Vec::new(), rule))
}

/// Removes a random modifier and adds one with the tag.
fn replace_with(subject: &Subject<'_>, tag: &str) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    if !subject.item.influences.is_empty() {
        return Err(NotUsable::Influenced);
    }
    let protection = Protection::of(subject);
    let filter = protection.removable()?.ok_or(NotUsable::NothingToChange)?;
    let removable = filter.positions(subject.crafting, subject.item);
    if removable.is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    let rule = PoolRule {
        with_any_tag: vec![subject.crafting.tag(tag).ok_or(NotUsable::EmptyPool)?],
        ..protection.rule(subject)
    };
    let mut reason = NotUsable::EmptyPool;
    let rolls = removable.iter().any(|&at| {
        let mut left = subject.item.clone();
        left.mods.remove(at);
        subject
            .check_rolls(&left, &rule)
            .map_err(|err| reason = err)
            .is_ok()
    });
    if !rolls {
        return Err(reason);
    }
    Ok(vec![
        Step::Remove {
            count: 1,
            filter,
            lowest_level: false,
        },
        Step::Roll {
            count: RollCount::Add(1),
            rule,
        },
    ])
}

/// Changes a modifier of the element `from` into the similar tier of the element `to`.
fn convert(
    subject: &Subject<'_>,
    groups: &[String],
    from: &str,
    to: &str,
) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    let protection = Protection::of(subject);
    let targets = target_groups(subject, from, to);
    let similar: Vec<(Slot, (AffixId, AffixId))> = subject
        .item
        .mods
        .iter()
        .filter(|item_mod| !item_mod.is_fractured() && !item_mod.is(ModKind::Crafted))
        .filter_map(|item_mod| {
            let own = item_mod.affix()?;
            let group = subject
                .crafting
                .group_name(subject.crafting.affix(own).group);
            if !groups.iter().any(|name| name == group) {
                return None;
            }
            let key = neutral_name(group);
            let similar: Vec<GroupId> = targets
                .iter()
                .filter(|(name, _)| *name == key)
                .map(|&(_, group)| group)
                .collect();
            let new = similar_tier(subject, own, &similar)?;
            Some((item_mod.slot(), (own, new)))
        })
        .collect();
    let mut pairs = Vec::new();
    for (slot, pair) in similar {
        if !protection.is_locked(slot)? {
            pairs.push(pair);
        }
    }
    if pairs.is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    if subject
        .crafting
        .open_replacements(subject.item, &pairs)
        .is_empty()
    {
        return Err(NotUsable::TakenFamily);
    }
    Ok(vec![Step::ReplaceOneOf(pairs)])
}

/// The groups that a craft from `from` to `to` can give, with their neutral names. The crafts of
/// the other direction list them.
fn target_groups(subject: &Subject<'_>, from: &str, to: &str) -> Vec<(String, GroupId)> {
    subject
        .crafting
        .data()
        .harvest
        .iter()
        .filter_map(|def| match &def.action {
            HarvestAction::ConvertTag {
                groups,
                from: other_from,
                to: other_to,
            } if other_from == to && other_to == from => Some(groups),
            _ => None,
        })
        .flatten()
        .filter_map(|name| Some((neutral_name(name), subject.crafting.group(name)?)))
        .collect()
}

/// The name of a group without its element, so that the groups of the three elements compare equal.
/// The client names of some groups also differ in more than the element.
fn neutral_name(group: &str) -> String {
    let mut name = group
        .replace("BaseChanceTo", "ChanceTo")
        .replace("Resistance", "Resist");
    for element in ["Fire", "Cold", "Lightning"] {
        name = name.replace(element, "~");
    }
    for ailment in ["Ignite", "Freeze", "Shock"] {
        name = name.replace(ailment, "!");
    }
    // `FireDamageWithBowsJewel` is the counterpart of `AddedColdDamageWithBows`.
    if name == "~DamageWithBowsJewel" {
        "Added~DamageWithBows".clone_into(&mut name);
    }
    name
}

/// The modifier of `groups` whose position is that of `own` in its group. When the groups differ in
/// their number of tiers, the one with the closest level that is not above the level of `own`.
///
/// Assumption: this is the "similar-tier modifier" of the description. The item level limits it.
fn similar_tier(subject: &Subject<'_>, own: AffixId, groups: &[GroupId]) -> Option<AffixId> {
    let crafting = subject.crafting;
    let level = |id: AffixId| crafting.affix(id).level;
    let own_tiers = tiers(subject, own, &[crafting.affix(own).group]);
    let new_tiers = tiers(subject, own, groups);
    let limit = subject.item.item_level;
    let same_position = own_tiers
        .iter()
        .position(|&id| id == own)
        .filter(|_| own_tiers.len() == new_tiers.len())
        .map(|at| new_tiers[at]);
    let highest = match same_position {
        Some(id) if level(id) <= limit => return Some(id),
        Some(_) => limit,
        None => level(own).min(limit),
    };
    new_tiers.into_iter().rev().find(|&id| level(id) <= highest)
}

/// The modifiers of `groups` on the side of `own` that can spawn on the item, by level.
fn tiers(subject: &Subject<'_>, own: AffixId, groups: &[GroupId]) -> Vec<AffixId> {
    let crafting = subject.crafting;
    let kind = crafting.affix(own).kind;
    let of_groups = subject
        .sources()
        .iter()
        .flat_map(|&source| crafting.affixes_of(source))
        .copied()
        .filter(|&id| {
            let affix = crafting.affix(id);
            affix.kind == kind && groups.contains(&affix.group)
        });
    let mut tiers: Vec<AffixId> = subject
        .spawnable(of_groups)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    tiers.sort_by_key(|&id| crafting.affix(id).level);
    tiers
}
