//! Equipment slots for the charms of a `PoE` 2 build.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use std::sync::Arc;

use super::{active_item_set_mut, active_item_set_ref};
use crate::{BuildState, UnifiedCalcOutput, evaluate_build, evaluate_shown_build};

#[cfg(test)]
mod tests;

pub(super) const CHARM_SLOTS: [&str; 6] = [
    "Charm 1", "Charm 2", "Charm 3", "Charm 4", "Charm 5", "Charm 6",
];

const PLANNING_SLOTS: u32 = 3;

fn slot_number(slot: &str) -> Option<u32> {
    (1..=6)
        .zip(CHARM_SLOTS)
        .find_map(|(index, name)| (name == slot).then_some(index))
}

pub(super) fn visible(slot: &str, limit: f64) -> bool {
    slot_number(slot).is_none_or(|index| f64::from(index) <= limit.max(f64::from(PLANNING_SLOTS)))
}

pub(super) fn limit(output: &UnifiedCalcOutput) -> f64 {
    output
        .stat("CharmLimit")
        .unwrap_or_default()
        .clamp(0.0, 6.0)
        .floor()
}

/// Reports active charm assignments above the charm capacity.
#[must_use]
pub fn charm_slot_warning(doc: &BuildDocument, output: &UnifiedCalcOutput) -> Option<String> {
    let set = active_item_set_ref(doc).filter(|_| doc.game == Game::Poe2)?;
    let enabled = (1_u32..=6)
        .zip(CHARM_SLOTS)
        .filter(|&(_, name)| {
            set.slots.iter().any(|slot| {
                slot.name == name
                    && slot.active
                    && slot.item_id != 0
                    && doc.items.iter().any(|item| item.id == slot.item_id)
            })
        })
        .count();
    let enabled = u32::try_from(enabled).ok()?;
    let available = limit(output);
    (f64::from(enabled) > available).then(|| format!(
        "Enabled charms exceed available charm slots ({enabled} enabled, {available:.0} available)."
    ))
}

impl BuildState {
    /// Unequips excess charms as part of the edit that lowered the slot capacity (upstream
    /// `ItemsTab:ReconcileCharmSlots`). Returns the calculation of the build when the build kept
    /// its charms, so that the edit does not calculate the build again.
    pub(in crate::build_state) fn reconcile_charm_slots(
        &mut self,
        before: Option<&BuildDocument>,
    ) -> Option<Arc<UnifiedCalcOutput>> {
        let doc = self.active_build().filter(|doc| doc.game == Game::Poe2)?;
        if before == Some(doc) {
            return None;
        }
        let set = active_item_set_ref(doc).filter(|set| {
            set.slots
                .iter()
                .any(|slot| slot.item_id != 0 && slot_number(&slot.name).is_some())
        })?;
        let data = self.game_data(doc.game)?;
        let output = evaluate_shown_build(doc, data).ok()?;
        let new_limit = limit(&output);
        let previous_limit = before
            .filter(|old| active_item_set_ref(old).is_some_and(|old| old.id == set.id))
            .and_then(|old| {
                self.cached_active_output_arc()
                    .or_else(|| evaluate_build(old, data).ok().map(Arc::new))
            })
            .map_or(new_limit, |out| limit(&out));
        let keep = if new_limit < previous_limit {
            new_limit
        } else {
            new_limit.max(f64::from(PLANNING_SLOTS))
        };
        let set = self
            .build
            .as_mut()
            .and_then(|(doc, _)| active_item_set_mut(doc))?;
        let mut kept = true;
        for slot in &mut set.slots {
            if slot.item_id != 0
                && slot_number(&slot.name).is_some_and(|index| f64::from(index) > keep)
            {
                slot.item_id = 0;
                slot.active = false;
                kept = false;
            }
        }
        if !kept {
            // An unequipped charm can take away the skills that it granted.
            self.sync_granted_groups();
        }
        kept.then(|| Arc::new(output))
    }
}
