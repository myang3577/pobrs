//! Omens, which change one use of a currency.

use crate::Crafting;
use crate::method::NotUsable;
use crate::pool::Slot;

/// The use of a currency that an omen changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OmenUse {
    /// Orb of Alchemy.
    Alchemy,
    /// Chaos Orb.
    Chaos,
    /// Regal Orb.
    Regal,
    /// Exalted Orb.
    Exalted,
    /// Orb of Annulment.
    Annulment,
    /// An essence or alloy that replaces a modifier.
    ReplacingEssence,
    /// A bone, or the reveal of its modifier.
    Desecration,
}

/// What an omen changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OmenEffect {
    /// Removes or adds only modifiers of this side. With an Orb of Alchemy, the item gets as many
    /// of them as it can have.
    Side(Slot),
    /// Removes the modifier with the lowest level.
    LowestLevel,
    /// Removes or adds two modifiers.
    Two,
    /// Adds a modifier with a type of one that is on the item.
    SameType,
    /// Removes only desecrated modifiers.
    OnlyDesecrated,
    /// Guarantees an option with this modifier tag.
    Lich(&'static str),
    /// Gives new options once.
    Reroll,
    /// Replaces every modifier with unrevealed ones, and corrupts the item.
    HideAll,
}

/// The effect of the omen `base_id`, or `None` when it has no effect on the modifiers or when the
/// client does not hold its chances.
pub(super) fn effect_of(base_id: &str) -> Option<(OmenUse, OmenEffect)> {
    use OmenEffect::{HideAll, Lich, LowestLevel, OnlyDesecrated, Reroll, SameType, Side, Two};
    use OmenUse::{Alchemy, Annulment, Chaos, Desecration, Exalted, Regal, ReplacingEssence};
    let id = base_id.rsplit('/').next().unwrap_or(base_id);
    if let Some((_, lich)) = id.split_once("LichTypeMod") {
        return lich_tag(lich).map(|tag| (Desecration, Lich(tag)));
    }
    Some(match id {
        "OmenOnChaosLowestLevelMod" => (Chaos, LowestLevel),
        "OmenOnChaosPrefix" => (Chaos, Side(Slot::Prefix)),
        "OmenOnChaosSuffix" => (Chaos, Side(Slot::Suffix)),
        "OmenOnAlchemyMaximumPrefixes" => (Alchemy, Side(Slot::Prefix)),
        "OmenOnAlchemyMaximumSuffixes" => (Alchemy, Side(Slot::Suffix)),
        "OmenOnRegalPrefix" => (Regal, Side(Slot::Prefix)),
        "OmenOnRegalSuffix" => (Regal, Side(Slot::Suffix)),
        "OmenOnRegalAddExistingModType" => (Regal, SameType),
        "OmenOnExaltAddTwoMods" => (Exalted, Two),
        "OmenOnExaltAddPrefixes" => (Exalted, Side(Slot::Prefix)),
        "OmenOnExaltAddSuffixes" => (Exalted, Side(Slot::Suffix)),
        "OmenOnExaltAddExistingModType" => (Exalted, SameType),
        "OmenOnAnnulRemoveTwoMods" => (Annulment, Two),
        "OmenOnAnnulRemovePrefixes" => (Annulment, Side(Slot::Prefix)),
        "OmenOnAnnulRemoveSuffixes" => (Annulment, Side(Slot::Suffix)),
        "OmenOnAnnulRemoveAbyssMod" => (Annulment, OnlyDesecrated),
        "OmenOnPerfectEssencePrefix" => (ReplacingEssence, Side(Slot::Prefix)),
        "OmenOnPerfectEssenceSuffix" => (ReplacingEssence, Side(Slot::Suffix)),
        "OmenOnAbyssAddPrefixes" => (Desecration, Side(Slot::Prefix)),
        "OmenOnAbyssAddSuffixes" => (Desecration, Side(Slot::Suffix)),
        "OmenOnAbyssRerollOptions" => (Desecration, Reroll),
        "OmenOnAbyssVeilAllAndCorrupt" => (Desecration, HideAll),
        _ => return None,
    })
}

/// The modifier tag of the lich with a number in the omen ids, as the omen descriptions name it.
fn lich_tag(number: &str) -> Option<&'static str> {
    match number {
        "1" => Some("ulaman_mod"),
        "2" => Some("amanamu_mod"),
        "3" => Some("kurgal_mod"),
        _ => None,
    }
}

/// The effects of the omens of one use.
#[derive(Debug, Default)]
pub(super) struct Omens(Vec<OmenEffect>);

impl Omens {
    pub(super) fn has(&self, effect: OmenEffect) -> bool {
        self.0.contains(&effect)
    }

    /// The only side that the use changes.
    pub(super) fn side(&self) -> Option<Slot> {
        self.0.iter().find_map(|effect| match effect {
            OmenEffect::Side(slot) => Some(*slot),
            _ => None,
        })
    }

    /// The tag of the guaranteed lich modifier.
    pub(super) fn lich(&self) -> Option<&'static str> {
        self.0.iter().find_map(|effect| match effect {
            OmenEffect::Lich(tag) => Some(*tag),
            _ => None,
        })
    }

    /// The number of modifiers that the use changes.
    pub(super) fn count(&self) -> u8 {
        if self.has(OmenEffect::Two) { 2 } else { 1 }
    }
}

/// The effects of the omens `ids` on a currency with the use `usage`.
pub(super) fn resolve(
    crafting: &Crafting,
    ids: &[String],
    usage: Option<OmenUse>,
) -> Result<Omens, NotUsable> {
    let mut omens = Omens::default();
    for id in ids {
        if !crafting.data().omens.iter().any(|omen| omen.base_id == *id) {
            return Err(NotUsable::Unknown);
        }
        let (of, effect) = effect_of(id).ok_or(NotUsable::UnknownChances)?;
        let excluded = omens.0.iter().any(|other| excludes(*other, effect));
        if Some(of) != usage || excluded {
            return Err(NotUsable::Contradiction);
        }
        omens.0.push(effect);
    }
    let one_by_one = omens.side().is_some() || omens.lich().is_some();
    if omens.has(OmenEffect::HideAll) && one_by_one {
        // The client does not say what these omens do to several modifiers.
        return Err(NotUsable::UnknownChances);
    }
    Ok(omens)
}

/// Whether one use cannot have both effects.
fn excludes(first: OmenEffect, second: OmenEffect) -> bool {
    use OmenEffect::{Lich, Side};
    first == second || matches!((first, second), (Side(_), Side(_)) | (Lich(_), Lich(_)))
}
