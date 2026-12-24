//! Fossils in resonators.

use pob_data_gen::crafting::{FossilDef, FossilEffect, ResonatorDef};

use super::subject::Subject;
use super::{by_id, essence, implicits, influence};
use crate::Crafting;
use crate::item::{CraftItem, ModKind, Rarity};
use crate::method::NotUsable;
use crate::pool::{PoolRule, TagId};
use crate::step::{ModFilter, Step};

/// The resonator for `item` with `sockets` sockets.
pub(super) fn resonator<'a>(
    crafting: &'a Crafting,
    item: &CraftItem,
    sockets: usize,
) -> Option<&'a ResonatorDef> {
    let of_size = |def: &&ResonatorDef| usize::from(def.sockets) == sockets;
    let resonators = &crafting.data().resonators;
    let reforges_rare = item.rarity != Rarity::Normal;
    resonators
        .iter()
        .filter(of_size)
        .find(|def| def.reforges_rare == reforges_rare)
        .or_else(|| resonators.iter().find(of_size))
}

/// Reforges the item with the effects of all fossils.
pub(super) fn steps(
    subject: &Subject<'_>,
    resonator: &str,
    ids: &[String],
) -> Result<Vec<Step>, NotUsable> {
    let data = subject.crafting.data();
    let resonator = by_id(&data.resonators, |def| &def.base_id, resonator)?;
    let fossils = ids
        .iter()
        .map(|id| by_id(&data.fossils, |def| &def.base_id, id))
        .collect::<Result<Vec<_>, _>>()?;
    check_combination(&fossils, resonator)?;
    subject.check_can_be_rare()?;
    check_base(subject, &fossils)?;
    let has = |effect| {
        fossils
            .iter()
            .any(|fossil| fossil.effects.contains(&effect))
    };
    if has(FossilEffect::LuckyRolls) || has(FossilEffect::RandomWeights) {
        return Err(NotUsable::UnknownChances);
    }
    subject.check(&[if resonator.reforges_rare {
        Rarity::Rare
    } else {
        Rarity::Normal
    }])?;
    let removes = ModFilter::default();
    let first = first_steps(subject, &fossils, &subject.rare_without(Some(&removes)))?;
    let mut steps = subject.reforge(Some(removes), first, rule(subject, &fossils)?);
    if has(FossilEffect::Fractures) {
        influence::check_can_fracture(subject)?;
        steps.push(Step::Fracture(ModFilter::default()));
    }
    if has(FossilEffect::Corrupts) {
        steps.extend(implicits::corrupt(subject)?);
    }
    Ok(steps)
}

/// Checks that the resonator is full and that no fossil excludes another one.
fn check_combination(fossils: &[&FossilDef], resonator: &ResonatorDef) -> Result<(), NotUsable> {
    let full = fossils.len() == usize::from(resonator.sockets);
    let excluded = fossils.iter().enumerate().any(|(at, first)| {
        fossils[at + 1..]
            .iter()
            .any(|second| first.base_id == second.base_id || excludes(first, second))
    });
    if !full || excluded {
        return Err(NotUsable::Contradiction);
    }
    Ok(())
}

/// Whether one fossil makes a tag more likely and the other one makes it less likely. This gives
/// the same pairs as `DelveCraftingModifiers.BlockedDelveCraftingModifierDescriptions`.
fn excludes(first: &FossilDef, second: &FossilDef) -> bool {
    first.tag_weights.iter().any(|(tag, one)| {
        second
            .tag_weights
            .iter()
            .any(|(other, two)| tag == other && (*one < 100) != (*two < 100))
    })
}

fn check_base(subject: &Subject<'_>, fossils: &[&FossilDef]) -> Result<(), NotUsable> {
    let has_tag = |tags: &[String]| {
        tags.iter()
            .any(|tag| subject.base.def.tags.iter().any(|own| own == tag))
    };
    let fits = |fossil: &&FossilDef| {
        (fossil.allowed_tags.is_empty() || has_tag(&fossil.allowed_tags))
            && !has_tag(&fossil.forbidden_tags)
    };
    if subject.base.def.item_type != "Graft" && fossils.iter().all(fits) {
        Ok(())
    } else {
        Err(NotUsable::ItemClass)
    }
}

/// The modifiers that come before the rolls.
fn first_steps(
    subject: &Subject<'_>,
    fossils: &[&FossilDef],
    left: &CraftItem,
) -> Result<Vec<Step>, NotUsable> {
    let mut steps = Vec::new();
    for id in fossils.iter().flat_map(|fossil| &fossil.forced_mods) {
        let affix = subject.affix_with_mod_id(id).ok_or(NotUsable::Unknown)?;
        let affixes = vec![(affix, 1)];
        subject.check_fits(left, &affixes)?;
        steps.push(Step::AddOneOf {
            affixes,
            kind: ModKind::Rolled,
            fractured: false,
        });
    }
    for fossil in fossils {
        if fossil.corrupted_essence_chance == 0 {
            continue;
        }
        let affixes = essence::corrupted(subject);
        if affixes.is_empty() {
            return Err(NotUsable::ItemClass);
        }
        steps.push(Step::Chance {
            percent: u8::try_from(fossil.corrupted_essence_chance.min(100)).unwrap_or(100),
            steps: vec![Step::AddOneOf {
                affixes,
                kind: ModKind::Rolled,
                fractured: false,
            }],
        });
    }
    Ok(steps)
}

fn rule(subject: &Subject<'_>, fossils: &[&FossilDef]) -> Result<PoolRule, NotUsable> {
    let tag_percent: Vec<(TagId, u32)> = fossils
        .iter()
        .flat_map(|fossil| &fossil.tag_weights)
        .filter_map(|(tag, percent)| Some((subject.crafting.tag(tag)?, *percent)))
        .collect();
    let added = fossils
        .iter()
        .flat_map(|fossil| &fossil.added_mods)
        .map(|id| subject.affix_with_mod_id(id).ok_or(NotUsable::Unknown))
        .collect::<Result<_, _>>()?;
    Ok(PoolRule {
        tag_percent,
        added,
        no_tagless: fossils
            .iter()
            .any(|fossil| fossil.effects.contains(&FossilEffect::NoTaglessMods)),
        ..subject.rule()
    })
}
