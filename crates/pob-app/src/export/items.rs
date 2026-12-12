//! The `<Items>` element.

use pob_core::build_xml::{BuildDocument, ItemSet, RawItem, part_key};

use crate::element::Element;
use crate::state::active_item_set_ref;

pub(super) fn items_element(doc: &BuildDocument) -> Element {
    let use_second_weapon_set = active_item_set_ref(doc).map(|set| set.use_second_weapon_set);
    Element::new("Items")
        .attr("activeItemSet", doc.active_item_set)
        .attr_opt("useSecondWeaponSet", use_second_weapon_set.as_ref())
        .attr("showStatDifferences", doc.show_item_stat_differences)
        .children(doc.items.iter().map(item_element))
        .children(doc.item_sets.iter().map(item_set_element))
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
                .unmodelled_part(&item.unmodelled, &part_key("ModRange", range.id))
        }))
        .unmodelled(&item.unmodelled)
}

fn item_set_element(set: &ItemSet) -> Element {
    Element::new("ItemSet")
        .attr("id", set.id)
        .attr_opt("title", set.title.as_ref())
        .attr("useSecondWeaponSet", set.use_second_weapon_set)
        .children(set.slots.iter().map(|slot| {
            Element::new("Slot")
                .attr("name", &slot.name)
                .attr("itemId", slot.item_id)
                .attr("active", slot.active)
                .unmodelled(&slot.unmodelled)
        }))
        .children(set.character_runes.iter().map(|rune| {
            Element::new("RuneSlot")
                .attr("slotName", &rune.slot)
                .attr("runeName", &rune.rune)
                .unmodelled(&rune.unmodelled)
        }))
        .unmodelled(&set.unmodelled)
}
