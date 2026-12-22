//! The item with a candidate anoint, which the Anoint Item dialog compares on hover (upstream
//! `ItemsTabClass:AppendAnointTooltip`).

use super::super::affix::comparison_slot;
use super::rewrite_item_anoint;
use crate::build_state::items::display::build_item_id;
use crate::{BuildError, BuildState, ItemAffixPreviews};

impl BuildState {
    /// The text of `item_id` with anoint number `slot` (zero-based) set to each notable of
    /// `notables`, and the slot that compares them.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing build, item, or game data.
    pub fn anoint_previews(
        &self,
        item_id: u32,
        slot: usize,
        notables: &[String],
    ) -> Result<ItemAffixPreviews, BuildError> {
        let (doc, game_data, raw) = self.item_and_data(item_id)?;
        let texts = notables
            .iter()
            .map(|notable| {
                let item = rewrite_item_anoint(doc.game, raw, Some(game_data), slot, Some(notable));
                Some(item.text)
            })
            .collect();
        Ok(ItemAffixPreviews {
            slot: comparison_slot(
                self,
                doc,
                build_item_id(self, item_id),
                raw,
                &game_data.data,
            ),
            base: raw.text.clone(),
            texts,
        })
    }
}
