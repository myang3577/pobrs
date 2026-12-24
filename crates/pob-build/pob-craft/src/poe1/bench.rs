//! Crafting bench options.

use pob_data_gen::crafting::BenchDef;

use super::protection::MORE_CRAFTED;
use super::subject::Subject;
use crate::Crafting;
use crate::item::{CraftItem, ModKind, Rarity};
use crate::method::NotUsable;
use crate::pool::AffixId;
use crate::step::{ModFilter, Step};

/// "Can have up to 3 Crafted Modifiers".
const MOST_CRAFTED: usize = 3;

/// The modifier of the bench option `id` (`BenchDef::affix_id`).
pub(super) fn affix(crafting: &Crafting, id: &str) -> Option<AffixId> {
    crafting.affixes_with_mod_id(id).first().copied()
}

/// Checks that `item` can have one more crafted modifier.
pub(crate) fn check_crafted(crafting: &Crafting, item: &CraftItem) -> Result<(), NotUsable> {
    let crafted = item.mods.iter().filter(|own| own.is(ModKind::Crafted));
    let more = item
        .affixes()
        .any(|affix| crafting.group_name(crafting.affix(affix).group) == MORE_CRAFTED);
    if crafted.count() >= if more { MOST_CRAFTED } else { 1 } {
        return Err(NotUsable::TooManyCrafted);
    }
    Ok(())
}

/// Adds the crafted modifier of `def`.
pub(super) fn steps(subject: &Subject<'_>, def: &BenchDef) -> Result<Vec<Step>, NotUsable> {
    if !subject.has_class(&def.item_classes) {
        return Err(NotUsable::ItemClass);
    }
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    let affix = affix(subject.crafting, &def.affix_id).ok_or(NotUsable::Unknown)?;
    let item = subject.item;
    check_crafted(subject.crafting, item)?;
    let affixes = vec![(affix, 1)];
    subject.check_fits(item, &affixes)?;
    Ok(vec![Step::AddOneOf {
        affixes,
        kind: ModKind::Crafted,
        fractured: false,
    }])
}

/// Removes every crafted modifier.
pub(super) fn remove_crafted(subject: &Subject<'_>) -> Result<Vec<Step>, NotUsable> {
    subject.check(&[Rarity::Magic, Rarity::Rare])?;
    let filter = ModFilter::of_kind(ModKind::Crafted);
    if filter.positions(subject.crafting, subject.item).is_empty() {
        return Err(NotUsable::NothingToChange);
    }
    Ok(vec![Step::Clear(filter)])
}
