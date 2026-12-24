//! Bones, which add an unrevealed desecrated modifier, and its reveal.

use pob_data_gen::crafting::BoneDef;
use pob_data_gen::game_data::AffixSource;

use super::omens::{OmenEffect, Omens};
use super::pools::{base_of, check_min_level, is_of_class, sides, source_of};
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::method::{Assumptions, NotUsable, check_open};
use crate::pool::{PoolRule, Slot, TagId};
use crate::step::{ModFilter, RollCount, Step};
use crate::{Base, Crafting};

/// Options of a reveal. Assumption: the client data does not hold this number.
const OPTIONS: u8 = 3;

/// "Items with Desecrated Modifiers cannot be Desecrated again."
pub(crate) fn check_not_desecrated(item: &CraftItem) -> Result<(), NotUsable> {
    let is_desecrated = |item_mod: &ItemMod| {
        item_mod.is(ModKind::Desecrated) || matches!(item_mod, ItemMod::Unrevealed { .. })
    };
    if item.mods.iter().any(is_desecrated) {
        return Err(NotUsable::TooManyCrafted);
    }
    Ok(())
}

/// The steps of a bone and of the reveal.
pub(super) fn steps(
    crafting: &Crafting,
    item: &CraftItem,
    def: &BoneDef,
    omens: &Omens,
    assumptions: &Assumptions,
) -> Result<Vec<Step>, NotUsable> {
    let base = base_of(crafting, item)?;
    if !is_of_class(base, &def.item_classes) {
        return Err(NotUsable::ItemClass);
    }
    check_open(item, &[Rarity::Rare])?;
    if def.max_item_level.is_some_and(|max| item.item_level > max) {
        return Err(NotUsable::ItemLevel);
    }
    check_min_level(item, def.min_mod_level)?;
    check_not_desecrated(item)?;
    let rule = pool_rule(crafting, base, def)?;
    if omens.has(OmenEffect::HideAll) {
        return hide_all(crafting, item, omens, assumptions, &rule);
    }
    let guaranteed = lich_tag(crafting, base, omens)?;
    let pool = crafting.build_pool(item, &rule);
    let can_reveal = |slot: Slot| {
        let mut entries = pool.side(slot).iter();
        entries.any(|entry| {
            crafting.fits(item, entry.affix)
                && guaranteed.is_none_or(|tag| crafting.affix(entry.affix).has_tag(tag))
        })
    };
    // A guaranteed modifier decides the side when it exists on only one of them.
    let slot = match sides(omens.side())
        .filter(|slot| can_reveal(*slot))
        .collect::<Vec<_>>()[..]
    {
        [] => return Err(NotUsable::EmptyPool),
        [slot] => Some(slot),
        _ => None,
    };
    let mut steps = Vec::new();
    // "If modifiers are full then a random modifier is also removed."
    if crafting.open_sides(item, slot).is_empty() {
        let filter = ModFilter {
            slot,
            ..ModFilter::default()
        };
        if filter.positions(crafting, item).is_empty() {
            return Err(NotUsable::NothingToChange);
        }
        steps.push(Step::Remove {
            count: 1,
            filter,
            lowest_level: false,
        });
    }
    steps.push(Step::AddUnrevealed {
        count: RollCount::Add(1),
        slot,
    });
    let rerolls = u8::from(omens.has(OmenEffect::Reroll));
    steps.push(reveal(rule, guaranteed, rerolls));
    Ok(steps)
}

/// The modifiers that a reveal can show: desecrated ones, and those that the item rolls.
fn pool_rule(crafting: &Crafting, base: &Base, def: &BoneDef) -> Result<PoolRule, NotUsable> {
    // When no weight reads the tag, the data does not have the modifiers of the bone.
    let extra_item_tags = def
        .tag
        .iter()
        .map(|name| {
            crafting
                .tag(name)
                .filter(|tag| crafting.is_weight_tag(*tag))
                .ok_or(NotUsable::Unknown)
        })
        .collect::<Result<_, _>>()?;
    Ok(PoolRule {
        min_level: def.min_mod_level,
        extra_item_tags,
        ..PoolRule::of(&[AffixSource::Desecrated, source_of(base)])
    })
}

/// The tag of the guaranteed modifier. The omens work on "Weapon or Jewellery Desecration".
fn lich_tag(crafting: &Crafting, base: &Base, omens: &Omens) -> Result<Option<TagId>, NotUsable> {
    let Some(name) = omens.lich() else {
        return Ok(None);
    };
    let is_armour = base.def.tags.iter().any(|tag| tag == "armour");
    if is_armour || base.def.item_type == "Jewel" {
        return Err(NotUsable::ItemClass);
    }
    crafting.tag(name).map(Some).ok_or(NotUsable::Unknown)
}

fn reveal(rule: PoolRule, guaranteed: Option<TagId>, rerolls: u8) -> Step {
    Step::Reveal {
        options: OPTIONS,
        guaranteed: guaranteed.into_iter().collect(),
        rerolls,
        rule,
        kind: ModKind::Desecrated,
    }
}

/// Replaces every modifier with unrevealed ones, reveals them, and corrupts the item. The client
/// says "up to 6", so the count has the chances of a new rare item.
fn hide_all(
    crafting: &Crafting,
    item: &CraftItem,
    omens: &Omens,
    assumptions: &Assumptions,
    rule: &PoolRule,
) -> Result<Vec<Step>, NotUsable> {
    let mut empty = item.clone();
    empty.mods.retain(|item_mod| item_mod.is_fractured());
    if crafting.pool(&empty, rule).is_empty() {
        return Err(NotUsable::EmptyPool);
    }
    let mut steps = vec![
        Step::Clear(ModFilter::default()),
        Step::AddUnrevealed {
            count: RollCount::Total(assumptions.rare_mods.clone()),
            slot: None,
        },
    ];
    // "the next time you reveal Desecrated modifiers you can reroll the options once"
    let first_rerolls = u8::from(omens.has(OmenEffect::Reroll));
    let reveals = 0..crafting.data().rarities.rare.max_mods;
    steps.extend(reveals.map(|at| {
        let rerolls = if at == 0 { first_rerolls } else { 0 };
        reveal(rule.clone(), None, rerolls)
    }));
    steps.push(Step::Corrupt);
    Ok(steps)
}
