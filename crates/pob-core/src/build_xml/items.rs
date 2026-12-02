//! Reader for `<Items>` raw items and item sets.

use roxmltree::Node;

use super::BuildXmlError;
use super::attrs::{elements, flag, own_text, parse, parse_or, required, required_finite, text};
use super::{ItemSet, ModRange, RawItem, SlotAssignment};

/// Items section values: active item set ID, items, and item sets.
pub(super) type ItemsSection = (u32, Vec<RawItem>, Vec<ItemSet>);

/// Reads an `<Items>` element.
///
/// Legacy files put `<Slot>` elements directly under `<Items>`. They become item set 1.
pub(super) fn read_items(items: Node<'_, '_>) -> Result<ItemsSection, BuildXmlError> {
    let active = parse_or(items, "activeItemSet", 1)?;
    let raw = elements(items)
        .filter(|n| n.has_tag_name("Item"))
        .map(read_item)
        .collect::<Result<_, _>>()?;
    let mut sets = elements(items)
        .filter(|n| n.has_tag_name("ItemSet"))
        .map(|set| {
            Ok(ItemSet {
                id: parse_or(set, "id", 1)?,
                title: text(set, "title"),
                use_second_weapon_set: flag(set, "useSecondWeaponSet", false),
                slots: read_slots(set)?,
            })
        })
        .collect::<Result<Vec<_>, BuildXmlError>>()?;
    let legacy = read_slots(items)?;
    if sets.is_empty() && !legacy.is_empty() {
        sets.push(ItemSet {
            id: 1,
            title: None,
            use_second_weapon_set: flag(items, "useSecondWeaponSet", false),
            slots: legacy,
        });
    }
    Ok((active, raw, sets))
}

fn read_slots(parent: Node<'_, '_>) -> Result<Vec<SlotAssignment>, BuildXmlError> {
    elements(parent)
        .filter(|n| n.has_tag_name("Slot"))
        .map(|slot| {
            Ok(SlotAssignment {
                name: required(slot, "name")?,
                item_id: parse_or(slot, "itemId", 0)?,
                active: flag(slot, "active", false),
            })
        })
        .collect()
}

fn read_item(node: Node<'_, '_>) -> Result<RawItem, BuildXmlError> {
    Ok(RawItem {
        id: required(node, "id")?,
        variant: parse(node, "variant")?,
        variant_alt: parse(node, "variantAlt")?,
        variant_alt2: parse(node, "variantAlt2")?,
        variant_alt3: parse(node, "variantAlt3")?,
        variant_alt4: parse(node, "variantAlt4")?,
        variant_alt5: parse(node, "variantAlt5")?,
        text: own_text(node).trim().to_owned(),
        mod_ranges: elements(node)
            .filter(|n| n.has_tag_name("ModRange"))
            .map(|range| {
                Ok(ModRange {
                    id: required(range, "id")?,
                    range: required_finite(range, "range")?,
                })
            })
            .collect::<Result<_, BuildXmlError>>()?,
    })
}
