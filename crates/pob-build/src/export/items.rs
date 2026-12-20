//! The `<Items>` element.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ItemSet, RawItem, part_key};

use crate::build_state::active_item_set_ref;
use crate::element::Element;

pub(super) fn items_element(doc: &BuildDocument) -> Element {
    let active_weapon_set = active_item_set_ref(doc).map(|set| set.weapon_set);
    let mut element = Element::new("Items").attr("activeItemSet", doc.active_item_set);
    element = match doc.game {
        Game::Poe1 => element.attr_opt(
            "useSecondWeaponSet",
            active_weapon_set.map(|set| set == 2).as_ref(),
        ),
        Game::Poe2 => element.attr_opt("weaponSet", active_weapon_set.as_ref()),
    };
    element
        // pobrs always shows stat differences.
        .attr("showStatDifferences", true)
        .children(doc.items.iter().map(item_element))
        .children(
            doc.item_sets
                .iter()
                .map(|set| item_set_element(doc.game, set)),
        )
}

fn item_element(item: &RawItem) -> Element {
    Element::new("Item")
        .attr("id", item.id)
        .attr_opt("variant", item.variant.as_ref())
        .attr_opt("variantAlt", item.variant_alt.as_ref())
        .attr_opt("variantAlt2", item.variant_alt2.as_ref())
        .attr_opt("variantAlt3", item.variant_alt3.as_ref())
        .attr_opt("variantAlt4", item.variant_alt4.as_ref())
        .attr_opt("variantAlt5", item.variant_alt5.as_ref())
        .text(item.text.as_str())
        .children(item.mod_ranges.iter().map(|range| {
            Element::new("ModRange")
                .attr("id", range.id)
                .attr("range", range.range)
                .unmodeled_part(&item.unmodeled, &part_key("ModRange", range.id))
        }))
        .unmodeled(&item.unmodeled)
}

fn item_set_element(game: Game, set: &ItemSet) -> Element {
    let element = Element::new("ItemSet")
        .attr("id", set.id)
        .attr_opt("title", set.title.as_ref());
    let element = match game {
        Game::Poe1 => element.attr("useSecondWeaponSet", set.weapon_set == 2),
        Game::Poe2 => element.attr("weaponSet", set.weapon_set),
    };
    element
        .children(set.slots.iter().map(|slot| {
            Element::new("Slot")
                .attr("name", &slot.name)
                .attr("itemId", slot.item_id)
                .attr("active", slot.active)
                .unmodeled(&slot.unmodeled)
        }))
        .children(set.character_runes.iter().map(|rune| {
            Element::new("RuneSlot")
                .attr("slotName", &rune.slot)
                .attr("runeName", &rune.rune)
                .unmodeled(&rune.unmodeled)
        }))
        .unmodeled(&set.unmodeled)
}
