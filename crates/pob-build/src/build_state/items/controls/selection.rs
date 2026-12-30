//! The choice of the variant, the base, and the version of an item.

use pob_core::build_xml::RawItem;
use pob_poe1::item::ParsedItem;
use pob_poe2::item::Item as Poe2Item;

use super::VariantSlot;
use super::rewrite::rewrite_selection;
use crate::build_state::BuildState;
use crate::build_state::items::display::{edited_item_mut, edited_item_ref};
use crate::build_state::items::reader::ItemReader;
use crate::{BuildError, GameModParser};

impl ItemReader<'_> {
    /// `raw` with variant `variant_id` of the selector `slot`.
    ///
    /// # Errors
    ///
    /// Returns an error if the item does not have the selector or the variant.
    pub fn select_variant(
        &self,
        raw: &RawItem,
        slot: VariantSlot,
        variant_id: u32,
    ) -> Result<RawItem, BuildError> {
        let meta = self.controls(raw);
        let options = match slot {
            VariantSlot::Primary => (!meta.uses_variant_groups).then_some(&meta.variant_options),
            VariantSlot::Alt(slot) => {
                let mut alternates = meta.alt_variants.iter();
                alternates.find(|s| s.slot == slot).map(|s| &s.options)
            }
            VariantSlot::Base => meta.base_variant.as_ref().map(|s| &s.options),
            VariantSlot::Version => meta.version.as_ref().map(|s| &s.options),
        };
        if !options.is_some_and(|options| options.iter().any(|opt| opt.id == variant_id)) {
            return Err(BuildError::InvalidInput(format!(
                "variant {variant_id} is unavailable for {slot:?} on item {}",
                raw.id
            )));
        }
        let group = match slot {
            VariantSlot::Alt(slot) if meta.uses_variant_groups => {
                let groups = match self.mod_parser() {
                    GameModParser::Poe1(parser) => {
                        ParsedItem::from_raw_item(raw, self.poe1_options(), parser)
                            .variant_selection
                    }
                    GameModParser::Poe2(parser) => {
                        Poe2Item::from_raw_item(raw, self.data(), parser).variant_selection
                    }
                };
                groups.groups.contains_key(&u32::from(slot))
            }
            _ => false,
        };
        let mut item = raw.clone();
        rewrite_selection(&mut item, slot, variant_id, group);
        Ok(item)
    }
}

impl BuildState {
    /// Sets the primary variant selection of `item_id` by 1-based variant ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, `item_id` is missing, the item uses grouped or
    /// versioned variants, or `variant` is not a valid primary variant ID for the item.
    pub fn set_item_variant(&mut self, item_id: u32, variant: u32) -> Result<(), BuildError> {
        self.set_item_variant_slot(item_id, VariantSlot::Primary, variant)
    }

    /// Sets one alternate variant by its 1-based slot and variant ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the item, selector, or option is unavailable.
    pub fn set_item_alt_variant(
        &mut self,
        item_id: u32,
        alt_slot: u8,
        variant_id: u32,
    ) -> Result<(), BuildError> {
        self.set_item_variant_slot(item_id, VariantSlot::Alt(alt_slot), variant_id)
    }

    /// Sets a primary, alternate, or base variant or a version and records the edit for undo.
    ///
    /// The primary selection is saved in the XML variant attribute and in a selection that the item
    /// text has. Alternate selections are saved in the XML variant attributes and item text.
    /// The base, group, and version selections are stored in the item text.
    ///
    /// # Errors
    ///
    /// Returns an error if the item, selector, or option is unavailable.
    pub fn set_item_variant_slot(
        &mut self,
        item_id: u32,
        slot: VariantSlot,
        variant_id: u32,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let raw = edited_item_ref(state, item_id)?;
            let reader = ItemReader::new(game, state.game_data(game));
            let updated = reader.select_variant(raw, slot, variant_id)?;
            *edited_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }
}
