//! Essences.

use pob_data_gen::crafting::{EssenceDef, EssenceUse};

use super::subject::Subject;
use crate::item::{ModKind, Rarity};
use crate::method::NotUsable;
use crate::pool::{AffixId, PoolRule};
use crate::step::{ModFilter, Step};

/// The essences with `EssenceType.CorruptOnly`, by the end of `BaseItemTypes.Id`.
pub(super) const CORRUPTED: [&str; 5] = [
    "/CurrencyEssenceHysteria1",
    "/CurrencyEssenceInsanity1",
    "/CurrencyEssenceHorror1",
    "/CurrencyEssenceDelirium1",
    "/CurrencyEssenceUber1",
];

/// The modifiers that `def` can guarantee on the item, with their weights.
fn guaranteed(subject: &Subject<'_>, def: &EssenceDef) -> Vec<(AffixId, u32)> {
    def.outcomes
        .iter()
        .filter(|outcome| subject.has_class(&outcome.item_classes))
        .flat_map(|outcome| &outcome.mods)
        .filter_map(|(id, weight)| Some((subject.affix_with_mod_id(id)?, *weight)))
        .collect()
}

/// The modifiers of the corrupted essences on the item. Assumption: the Glyphic Fossil adds each of
/// them with the same chance, because the client does not hold their chances.
pub(super) fn corrupted(subject: &Subject<'_>) -> Vec<(AffixId, u32)> {
    subject
        .crafting
        .data()
        .essences
        .iter()
        .filter(|def| CORRUPTED.iter().any(|id| def.base_id.ends_with(id)))
        .flat_map(|def| guaranteed(subject, def))
        .collect()
}

/// Reforges the item with the guaranteed modifier of `def`.
pub(super) fn steps(subject: &Subject<'_>, def: &EssenceDef) -> Result<Vec<Step>, NotUsable> {
    let affixes = guaranteed(subject, def);
    if affixes.is_empty() {
        return Err(NotUsable::ItemClass);
    }
    match def.usage {
        EssenceUse::UpgradeNormal => subject.check(&[Rarity::Normal])?,
        EssenceUse::UpgradeNormalOrReforgeRare => subject.check(&[Rarity::Normal, Rarity::Rare])?,
        EssenceUse::UpgradeMagic | EssenceUse::ReplaceOnRare => return Err(NotUsable::Unknown),
    }
    let removes = ModFilter::default();
    subject.check_fits(&subject.rare_without(Some(&removes)), &affixes)?;
    let guaranteed = Step::AddOneOf {
        affixes,
        kind: ModKind::Rolled,
        fractured: false,
    };
    let rule = PoolRule {
        max_level: def.max_mod_level,
        ..subject.rule()
    };
    Ok(subject.reforge(Some(removes), vec![guaranteed], rule))
}
