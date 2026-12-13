//! Reader for `<Items>` raw items and item sets.

use super::reader::Reader;
use super::unmodelled::{Unmodelled, part_key};
use super::{BuildXmlError, CharacterRune, ItemSet, ModRange, RawItem, SlotAssignment};

/// Items section values: active item set ID, items, and item sets.
pub(super) type ItemsSection = (u32, Vec<RawItem>, Vec<ItemSet>);

/// Reads `weaponSet`, falling back to legacy `useSecondWeaponSet` (`ItemsTab.lua:loadWeaponSet`).
fn read_weapon_set(node: &mut Reader<'_, '_>) -> Result<u32, BuildXmlError> {
    let weapon_set = node.parse::<u32>("weaponSet")?;
    let use_second = node.flag("useSecondWeaponSet", false);
    Ok(weapon_set.map_or(if use_second { 2 } else { 1 }, |set| set.clamp(1, 3)))
}

/// Reads an `<Items>` element.
///
/// Legacy files put `<Slot>` elements directly under `<Items>`. They become item set 1.
pub(super) fn read_items(items: &mut Reader<'_, '_>) -> Result<ItemsSection, BuildXmlError> {
    let active = items.parse_or("activeItemSet", 1)?;
    // Upstream writes the value of the active item set here, so the export does too.
    let weapon_set = read_weapon_set(items)?;
    let raw = items
        .children("Item")
        .into_iter()
        .map(read_item)
        .collect::<Result<_, _>>()?;
    let mut sets = items
        .children("ItemSet")
        .into_iter()
        .map(|mut set| {
            Ok(ItemSet {
                id: set.parse_or("id", 1)?,
                title: set.text("title"),
                weapon_set: read_weapon_set(&mut set)?,
                slots: read_slots(&mut set)?,
                character_runes: read_character_runes(&mut set)?,
                unmodelled: set.unmodelled()?,
            })
        })
        .collect::<Result<Vec<_>, BuildXmlError>>()?;
    if sets.is_empty() {
        let slots = read_slots(items)?;
        if !slots.is_empty() {
            sets.push(ItemSet {
                id: 1,
                title: None,
                weapon_set,
                slots,
                character_runes: Vec::new(),
                unmodelled: Unmodelled::default(),
            });
        }
    }
    Ok((active, raw, sets))
}

fn read_slots(parent: &mut Reader<'_, '_>) -> Result<Vec<SlotAssignment>, BuildXmlError> {
    parent
        .children("Slot")
        .into_iter()
        .map(|mut slot| {
            Ok(SlotAssignment {
                name: slot.required("name")?,
                item_id: slot.parse_or("itemId", 0)?,
                active: slot.flag("active", false),
                unmodelled: slot.unmodelled()?,
            })
        })
        .collect()
}

fn read_character_runes(parent: &mut Reader<'_, '_>) -> Result<Vec<CharacterRune>, BuildXmlError> {
    parent
        .children("RuneSlot")
        .into_iter()
        .map(|mut slot| {
            Ok(CharacterRune {
                slot: slot.required("slotName")?,
                rune: slot.required("runeName")?,
                unmodelled: slot.unmodelled()?,
            })
        })
        .collect()
}

fn read_item(mut node: Reader<'_, '_>) -> Result<RawItem, BuildXmlError> {
    let mut parts = Unmodelled::default();
    let mut mod_ranges = Vec::new();
    for mut range in node.children("ModRange") {
        let id = range.required("id")?;
        mod_ranges.push(ModRange {
            id,
            range: range.required_finite("range")?,
        });
        parts.add_part(part_key("ModRange", id), range.unmodelled()?);
    }
    Ok(RawItem {
        id: node.required("id")?,
        variant: node.parse("variant")?,
        variant_alt: node.parse("variantAlt")?,
        variant_alt2: node.parse("variantAlt2")?,
        variant_alt3: node.parse("variantAlt3")?,
        variant_alt4: node.parse("variantAlt4")?,
        variant_alt5: node.parse("variantAlt5")?,
        text: node.own_text().trim().to_owned(),
        mod_ranges,
        unmodelled: Unmodelled {
            parts: parts.parts,
            ..node.unmodelled()?
        },
    })
}
