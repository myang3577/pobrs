//! Orbs.

use pob_data_gen::crafting::CurrencyDef;
use pob_data_gen::game_data::AffixSource;

use super::omens::{OmenEffect, OmenUse, Omens};
use super::pools::{
    base_of, check_can_be_rare, check_min_level, check_roll, source_of, weight_on, with_rarity,
};
use crate::Crafting;
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::method::{NotUsable, check_open};
use crate::pool::{AffixId, PoolRule, TagId};
use crate::sampler::keep_lowest_level;
use crate::step::{CountChances, ModFilter, RollCount, Step};

const TRANSMUTE: &str = "transmute_to_magic";
const AUGMENT: &str = "add_mod_to_magic";
const ALCHEMY: &str = "transmute_to_rare";
const REGAL: &str = "upgrade_magic_to_rare";
const EXALT: &str = "add_mod_to_rare";
const CHAOS: &str = "reroll";
const ANNUL: &str = "remove_random_mod";
const FRACTURE: &str = "fracture_random_mod";
/// The action of the Vaal Orb.
pub(super) const CORRUPT: &str = "corrupt_item";

/// "Upgrades a Normal or Magic item to a Rare item with 4 random modifiers".
const ALCHEMY_MODS: u8 = 4;
/// "Fracture a random modifier on a rare item with at least 4 Fracturable modifiers".
const FRACTURE_MODS: usize = 4;

/// Whether orbs with `action` are methods.
pub(super) fn is_supported(action: &str) -> bool {
    [
        TRANSMUTE, AUGMENT, ALCHEMY, REGAL, EXALT, CHAOS, ANNUL, FRACTURE, CORRUPT,
    ]
    .contains(&action)
}

/// The use that omens name for orbs with `action`.
pub(super) fn omen_use(action: &str) -> Option<OmenUse> {
    match action {
        ALCHEMY => Some(OmenUse::Alchemy),
        REGAL => Some(OmenUse::Regal),
        EXALT => Some(OmenUse::Exalted),
        CHAOS => Some(OmenUse::Chaos),
        ANNUL => Some(OmenUse::Annulment),
        _ => None,
    }
}

/// The steps of an orb.
pub(super) fn steps(
    crafting: &Crafting,
    item: &CraftItem,
    def: &CurrencyDef,
    omens: &Omens,
) -> Result<Vec<Step>, NotUsable> {
    let base = base_of(crafting, item)?;
    let rule = PoolRule {
        slot: omens.side(),
        min_level: def.min_mod_level,
        ..PoolRule::of(&[source_of(base)])
    };
    if [ALCHEMY, REGAL, EXALT, CHAOS, FRACTURE].contains(&def.action.as_str()) {
        check_can_be_rare(crafting, base)?;
    }
    check_min_level(item, def.min_mod_level)?;
    match def.action.as_str() {
        TRANSMUTE => {
            check_open(item, &[Rarity::Normal])?;
            upgrade(crafting, item, Rarity::Magic, rule)
        }
        AUGMENT => {
            check_open(item, &[Rarity::Magic])?;
            add(crafting, item, 1, rule)
        }
        ALCHEMY => alchemy(crafting, item, rule),
        REGAL => {
            check_open(item, &[Rarity::Magic])?;
            upgrade(
                crafting,
                item,
                Rarity::Rare,
                typed(crafting, item, omens, rule)?,
            )
        }
        EXALT => {
            check_open(item, &[Rarity::Rare])?;
            let rule = typed(crafting, item, omens, rule)?;
            add(crafting, item, omens.count(), rule)
        }
        CHAOS => chaos(crafting, item, omens, rule),
        ANNUL => annul(crafting, item, omens),
        FRACTURE => fracture(crafting, item),
        CORRUPT => corrupt(crafting, item),
        _ => Err(NotUsable::Unknown),
    }
}

fn roll(count: u8, rule: PoolRule) -> Step {
    Step::Roll {
        count: RollCount::Add(count),
        rule,
    }
}

fn add(
    crafting: &Crafting,
    item: &CraftItem,
    count: u8,
    rule: PoolRule,
) -> Result<Vec<Step>, NotUsable> {
    check_roll(crafting, item, &rule)?;
    Ok(vec![roll(count, rule)])
}

/// Upgrades the rarity and adds one modifier.
fn upgrade(
    crafting: &Crafting,
    item: &CraftItem,
    rarity: Rarity,
    rule: PoolRule,
) -> Result<Vec<Step>, NotUsable> {
    check_roll(crafting, &with_rarity(item, rarity), &rule)?;
    Ok(vec![Step::SetRarity(rarity), roll(1, rule)])
}

/// Limits `rule` to the types of the modifiers on `item` when an omen says so.
fn typed(
    crafting: &Crafting,
    item: &CraftItem,
    omens: &Omens,
    mut rule: PoolRule,
) -> Result<PoolRule, NotUsable> {
    if omens.has(OmenEffect::SameType) {
        let mut tags: Vec<TagId> = item
            .affixes()
            .flat_map(|affix| crafting.affix(affix).mod_tags.iter().copied())
            .collect();
        if tags.is_empty() {
            return Err(NotUsable::EmptyPool);
        }
        tags.sort_unstable();
        tags.dedup();
        rule.with_any_tag = tags;
    }
    Ok(rule)
}

fn alchemy(crafting: &Crafting, item: &CraftItem, rule: PoolRule) -> Result<Vec<Step>, NotUsable> {
    check_open(item, &[Rarity::Normal, Rarity::Magic])?;
    let mut empty = with_rarity(item, Rarity::Rare);
    empty.mods.retain(|item_mod| item_mod.is_fractured());
    check_roll(crafting, &empty, &rule)?;
    let mut steps = vec![
        Step::Clear(ModFilter::default()),
        Step::SetRarity(Rarity::Rare),
    ];
    let either_side = PoolRule {
        slot: None,
        ..rule.clone()
    };
    if let Some(slot) = rule.slot {
        let open = u8::try_from(crafting.open_slots(&empty, slot)).unwrap_or(ALCHEMY_MODS);
        steps.push(roll(open.min(ALCHEMY_MODS), rule));
    }
    steps.push(Step::Roll {
        count: RollCount::Total(CountChances::exactly(ALCHEMY_MODS)),
        rule: either_side,
    });
    Ok(steps)
}

fn chaos(
    crafting: &Crafting,
    item: &CraftItem,
    omens: &Omens,
    rule: PoolRule,
) -> Result<Vec<Step>, NotUsable> {
    check_open(item, &[Rarity::Rare])?;
    let filter = ModFilter {
        slot: omens.side(),
        ..ModFilter::default()
    };
    let lowest_level = omens.has(OmenEffect::LowestLevel);
    let mut positions = filter.positions(crafting, item);
    if lowest_level {
        if has_unrevealed(item) {
            return Err(NotUsable::Unrevealed);
        }
        keep_lowest_level(crafting, item, &mut positions);
    }
    if positions.is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    // The omens limit only the removal: "will remove only prefix modifiers".
    let rule = PoolRule { slot: None, ..rule };
    let can_add = positions.into_iter().any(|at| {
        let mut rest = item.clone();
        rest.mods.remove(at);
        check_roll(crafting, &rest, &rule).is_ok()
    });
    if !can_add {
        return Err(NotUsable::EmptyPool);
    }
    Ok(vec![
        Step::Remove {
            count: 1,
            filter,
            lowest_level,
        },
        roll(1, rule),
    ])
}

fn annul(crafting: &Crafting, item: &CraftItem, omens: &Omens) -> Result<Vec<Step>, NotUsable> {
    check_open(item, &[Rarity::Magic, Rarity::Rare])?;
    let only_desecrated = omens.has(OmenEffect::OnlyDesecrated);
    if only_desecrated && has_unrevealed(item) {
        return Err(NotUsable::Unrevealed);
    }
    let filter = ModFilter {
        slot: omens.side(),
        kind: only_desecrated.then_some(ModKind::Desecrated),
        ..ModFilter::default()
    };
    if filter.positions(crafting, item).is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    Ok(vec![Step::Remove {
        count: omens.count(),
        filter,
        lowest_level: false,
    }])
}

fn fracture(crafting: &Crafting, item: &CraftItem) -> Result<Vec<Step>, NotUsable> {
    check_open(item, &[Rarity::Rare])?;
    if item.mods.iter().any(|item_mod| item_mod.is_fractured()) {
        return Err(NotUsable::Fractured);
    }
    if has_unrevealed(item) {
        return Err(NotUsable::Unrevealed);
    }
    // "Desecrated Modifiers cannot be Fractured."
    let filter = ModFilter {
        without_kind: Some(ModKind::Desecrated),
        known: true,
        ..ModFilter::default()
    };
    if filter.positions(crafting, item).len() < FRACTURE_MODS {
        return Err(NotUsable::NothingToChange);
    }
    Ok(vec![Step::Fracture(filter)])
}

/// Only the outcome that adds a corruption enchantment: the client does not hold the chances of the
/// outcomes.
fn corrupt(crafting: &Crafting, item: &CraftItem) -> Result<Vec<Step>, NotUsable> {
    check_open(item, &[Rarity::Normal, Rarity::Magic, Rarity::Rare])?;
    let affixes: Vec<(AffixId, u32)> = crafting
        .affixes_of(AffixSource::Corrupted)
        .iter()
        .filter(|id| crafting.affix(**id).level <= item.item_level)
        .map(|&id| (id, weight_on(crafting, item, crafting.affix(id))))
        .filter(|&(_, weight)| weight > 0)
        .collect();
    if affixes.is_empty() {
        return Err(NotUsable::EmptyPool);
    }
    Ok(vec![
        Step::SetImplicit {
            removes: Vec::new(),
            affixes,
        },
        Step::Corrupt,
    ])
}

fn has_unrevealed(item: &CraftItem) -> bool {
    item.mods
        .iter()
        .any(|item_mod| matches!(item_mod, ItemMod::Unrevealed { .. }))
}
