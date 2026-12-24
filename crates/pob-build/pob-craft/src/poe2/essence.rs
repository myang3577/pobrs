//! Essences, alloys, and Liquid Emotions, which guarantee a modifier.
//!
//! Assumption: none of them needs the level of the modifier that it adds.

use pob_data_gen::crafting::{CurrencyDef, EssenceDef, EssenceUse};

use super::omens::{OmenUse, Omens};
use super::pools::{base_of, check_can_be_rare, is_of_class, source_of, weight_on, with_rarity};
use crate::Crafting;
use crate::item::{CraftItem, ModKind, Rarity};
use crate::method::{NotUsable, check_open};
use crate::pool::{AffixId, Slot};
use crate::step::{ModFilter, Step};

const EMOTION: &str = "use_liquid_emotion";
const FRACTURING_EMOTION: &str = "use_liquid_emotion_then_fracture";

/// The essence with the description "with a new guaranteed Fractured Crafted modifier". The
/// crafting rules do not hold the descriptions of essences.
pub(super) const FRACTURING_ESSENCE: &str =
    "Metadata/Items/Currency/CurrencyCorruptedEssenceBreach";

/// Whether currency with `action` is a Liquid Emotion for jewels.
pub(super) fn is_emotion(action: &str) -> bool {
    [EMOTION, FRACTURING_EMOTION].contains(&action)
}

/// The use that omens name for essences with `usage`.
pub(super) fn omen_use(usage: EssenceUse) -> Option<OmenUse> {
    (usage == EssenceUse::ReplaceOnRare).then_some(OmenUse::ReplacingEssence)
}

/// The steps of an essence.
pub(super) fn essence_steps(
    crafting: &Crafting,
    item: &CraftItem,
    def: &EssenceDef,
    omens: &Omens,
) -> Result<Vec<Step>, NotUsable> {
    check_can_be_rare(crafting, base_of(crafting, item)?)?;
    let affixes = outcomes(crafting, item, def)?;
    match def.usage {
        EssenceUse::UpgradeMagic => {
            check_open(item, &[Rarity::Magic])?;
            let rare = with_rarity(item, Rarity::Rare);
            check_family(crafting, &rare, &affixes)?;
            if crafting.open_affixes(&rare, &affixes).is_empty() {
                return Err(NotUsable::NoOpenSlot);
            }
            Ok(vec![
                Step::SetRarity(Rarity::Rare),
                Step::AddOneOf {
                    affixes,
                    kind: ModKind::Rolled,
                    fractured: false,
                },
            ])
        }
        EssenceUse::ReplaceOnRare => {
            if def.base_id == FRACTURING_ESSENCE {
                check_not_crafted(item)?;
                return replace_one(
                    crafting,
                    item,
                    affixes,
                    (ModKind::Crafted, true),
                    omens.side(),
                );
            }
            replace_one(
                crafting,
                item,
                affixes,
                (ModKind::Rolled, false),
                omens.side(),
            )
        }
        EssenceUse::UpgradeNormal | EssenceUse::UpgradeNormalOrReforgeRare => {
            Err(NotUsable::Unknown)
        }
    }
}

/// The steps of a Liquid Emotion.
pub(super) fn emotion_steps(
    crafting: &Crafting,
    item: &CraftItem,
    def: &CurrencyDef,
) -> Result<Vec<Step>, NotUsable> {
    let base = base_of(crafting, item)?;
    // The client gives no weights for an emotion with two modifiers, so the chances are equal.
    let affixes: Vec<(AffixId, u32)> = crafting
        .affixes_of_item(&def.base_id)
        .iter()
        .filter(|id| crafting.affix(**id).allowed_types.contains(&base.def.name))
        .map(|&id| (id, 1))
        .collect();
    if affixes.is_empty() {
        return Err(NotUsable::ItemClass);
    }
    check_not_crafted(item)?;
    let fractured = def.action == FRACTURING_EMOTION;
    replace_one(crafting, item, affixes, (ModKind::Crafted, fractured), None)
}

/// "An item can only have one Crafted Modifier".
pub(crate) fn check_not_crafted(item: &CraftItem) -> Result<(), NotUsable> {
    if item
        .mods
        .iter()
        .any(|item_mod| item_mod.is(ModKind::Crafted))
    {
        return Err(NotUsable::TooManyCrafted);
    }
    Ok(())
}

/// The guaranteed modifiers of an essence on the class of `item`.
fn outcomes(
    crafting: &Crafting,
    item: &CraftItem,
    def: &EssenceDef,
) -> Result<Vec<(AffixId, u32)>, NotUsable> {
    let base = base_of(crafting, item)?;
    let source = source_of(base);
    let outcome = def
        .outcomes
        .iter()
        .find(|outcome| is_of_class(base, &outcome.item_classes))
        .ok_or(NotUsable::ItemClass)?;
    let mut affixes = outcome
        .mods
        .iter()
        .map(|(id, weight)| {
            let same = crafting.affixes_with_mod_id(id);
            // The entry of the pool, if there is one, so that a target finds it.
            let affix = same
                .iter()
                .find(|affix| crafting.affix(**affix).source == source)
                .or_else(|| same.first())
                .ok_or(NotUsable::Unknown)?;
            Ok((*affix, *weight))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if outcome.only_spawnable {
        affixes.retain(|&(id, _)| weight_on(crafting, item, crafting.affix(id)) > 0);
        if affixes.is_empty() {
            return Err(NotUsable::EmptyPool);
        }
    }
    Ok(affixes)
}

fn check_family(
    crafting: &Crafting,
    item: &CraftItem,
    affixes: &[(AffixId, u32)],
) -> Result<(), NotUsable> {
    if affixes.iter().any(|&(affix, _)| crafting.fits(item, affix)) {
        Ok(())
    } else {
        Err(NotUsable::TakenFamily)
    }
}

/// Removes a random modifier of a rare item and adds one of `affixes`. When these are all on one
/// full side, the removal is on this side.
fn replace_one(
    crafting: &Crafting,
    item: &CraftItem,
    affixes: Vec<(AffixId, u32)>,
    (kind, fractured): (ModKind, bool),
    side: Option<Slot>,
) -> Result<Vec<Step>, NotUsable> {
    check_open(item, &[Rarity::Rare])?;
    check_family(crafting, item, &affixes)?;
    let slots: Vec<Slot> = affixes
        .iter()
        .filter_map(|&(affix, _)| crafting.affix(affix).slot())
        .collect();
    let is_open = |slot: Slot| crafting.open_slots(item, slot) > 0;
    let one_full_side = slots
        .first()
        .copied()
        .filter(|first| slots.iter().all(|slot| slot == first) && !is_open(*first));
    let filter = ModFilter {
        slot: side.or(one_full_side),
        ..ModFilter::default()
    };
    let positions = filter.positions(crafting, item);
    if positions.is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    let opens = |slot: Slot| positions.iter().any(|&at| item.mods[at].slot() == slot);
    if !slots.iter().any(|&slot| is_open(slot) || opens(slot)) {
        return Err(NotUsable::NoOpenSlot);
    }
    Ok(vec![
        Step::Remove {
            count: 1,
            filter,
            lowest_level: false,
        },
        Step::AddOneOf {
            affixes,
            kind,
            fractured,
        },
    ])
}
