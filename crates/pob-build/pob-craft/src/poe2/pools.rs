//! The pools of `PoE` 2 items, and checks that more than one method needs.

use pob_data_gen::game_data::AffixSource;

use crate::item::{CraftItem, Rarity, slot_limits};
use crate::method::NotUsable;
use crate::pool::{Affix, ItemTags, PoolRule, Slot, TagId, TagSet, spawn_weight};
use crate::{Base, Crafting};

/// The base of `item`.
pub(super) fn base_of<'a>(crafting: &'a Crafting, item: &CraftItem) -> Result<&'a Base, NotUsable> {
    crafting.base(item.base).ok_or(NotUsable::Unknown)
}

/// The table of the modifiers that `base` rolls.
pub(crate) fn source_of(base: &Base) -> AffixSource {
    match base.def.item_type.as_str() {
        "Jewel" => AffixSource::Jewel,
        "Flask" => AffixSource::Flask,
        "Charm" => AffixSource::Charm,
        "Prospero's Coin" => AffixSource::ProsperosCoin,
        _ => AffixSource::Explicit,
    }
}

/// Whether `base` is of one of the item classes `names`.
pub(super) fn is_of_class(base: &Base, names: &[String]) -> bool {
    // The item type `Staff` has the classes of staves and quarterstaves.
    let other_staff = match (base.def.item_type.as_str(), base.def.sub_type.as_deref()) {
        ("Staff", Some("Warstaff")) => "Staves",
        ("Staff", _) => "Quarterstaves",
        _ => "",
    };
    base.classes
        .iter()
        .any(|class| class != other_staff && names.contains(class))
}

/// Checks that `base` has room for the modifiers of a rare item. Flasks and charms do not.
pub(super) fn check_can_be_rare(crafting: &Crafting, base: &Base) -> Result<(), NotUsable> {
    let [prefixes, suffixes] = slot_limits(crafting.game(), &base.def, Rarity::Rare, false);
    if prefixes + suffixes >= crafting.data().rarities.rare.min_mods {
        Ok(())
    } else {
        Err(NotUsable::ItemClass)
    }
}

/// Checks the item level for currency with a lowest modifier level. `BetterCurrencyMinimumLevel`:
/// it "cannot be used on items with an item level below the Minimum Modifier Level".
pub(super) const fn check_min_level(item: &CraftItem, min_level: u16) -> Result<(), NotUsable> {
    if item.item_level < min_level {
        return Err(NotUsable::ItemLevel);
    }
    Ok(())
}

/// Checks that `rule` can add a modifier to `item`.
pub(super) fn check_roll(
    crafting: &Crafting,
    item: &CraftItem,
    rule: &PoolRule,
) -> Result<(), NotUsable> {
    if crafting.open_sides(item, rule.slot).is_empty() {
        Err(NotUsable::NoOpenSlot)
    } else if crafting.pool(item, rule).is_empty() {
        Err(NotUsable::EmptyPool)
    } else {
        Ok(())
    }
}

/// `item` with another rarity.
pub(super) fn with_rarity(item: &CraftItem, rarity: Rarity) -> CraftItem {
    CraftItem {
        rarity,
        ..item.clone()
    }
}

/// The sides that a method changes: `side`, or both.
pub(super) fn sides(side: Option<Slot>) -> impl Iterator<Item = Slot> {
    Slot::ALL
        .into_iter()
        .filter(move |slot| side.is_none_or(|side| side == *slot))
}

struct Tags(TagSet);

impl ItemTags<TagId> for Tags {
    fn has(&self, tag: TagId) -> bool {
        self.0.contains(tag)
    }

    fn is_influence_tag(&self, _tag: TagId) -> bool {
        false
    }
}

/// The spawn weight of `affix` on `item` without regard to its level, or 0 when it cannot spawn.
pub(super) fn weight_on(crafting: &Crafting, item: &CraftItem, affix: &Affix) -> u32 {
    spawn_weight(
        affix.weights.iter().copied(),
        affix.multipliers.iter().copied(),
        affix.elevated,
        &Tags(crafting.item_tags(item)),
    )
    .map_or(0, |(weight, _)| weight)
}
