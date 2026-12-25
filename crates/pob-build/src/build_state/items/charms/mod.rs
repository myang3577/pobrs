//! Equipment slots for the charms of a `PoE` 2 build.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use std::sync::Arc;

use super::pool::misplaced_flask_slots;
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
    /// Unequips the flasks that the belt of the edited build does not allow in their slots.
    pub(in crate::build_state) fn unequip_misplaced_flasks(&mut self) {
        let Some(doc) = self.active_build() else {
            return;
        };
        let slots = self
            .game_data(doc.game)
            .map_or_else(Vec::new, |data| misplaced_flask_slots(doc, data));
        if slots.is_empty() {
            return;
        }
        if let Some((doc, _)) = &mut self.open.build
            && let Some(set) = active_item_set_mut(doc)
        {
            for slot in &mut set.slots {
                if slots.contains(&slot.name.as_str()) {
                    slot.item_id = 0;
                    slot.active = false;
                }
            }
        }
        self.sync_granted_groups();
    }

    /// Unequips excess charms as part of the edit that lowered the slot capacity (upstream
    /// `ItemsTab:ReconcileCharmSlots`). `output` is the calculation of the edited build when the
    /// edit has one. Returns the calculation of the build after this, or `None` when that is not
    /// known, so that the edit calculates the build at most once when it keeps its charms.
    pub(in crate::build_state) fn reconcile_charm_slots(
        &mut self,
        before: &BuildDocument,
        output: Option<Arc<UnifiedCalcOutput>>,
    ) -> Option<Arc<UnifiedCalcOutput>> {
        let Some((keep, output)) = self.charm_capacity(before, output.clone()) else {
            return output;
        };
        let set = self
            .open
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
        kept.then_some(output)
    }

    /// The number of charm slots that keep their charms after the edit from `before`, and the
    /// calculation of the edited build. `None` when the edited build has no equipped charm.
    fn charm_capacity(
        &self,
        before: &BuildDocument,
        output: Option<Arc<UnifiedCalcOutput>>,
    ) -> Option<(f64, Arc<UnifiedCalcOutput>)> {
        let doc = self.active_build().filter(|doc| doc.game == Game::Poe2)?;
        let set = active_item_set_ref(doc).filter(|set| {
            set.slots
                .iter()
                .any(|slot| slot.item_id != 0 && slot_number(&slot.name).is_some())
        })?;
        let data = self.game_data(doc.game)?;
        let output = match output {
            Some(output) => output,
            None => Arc::new(evaluate_shown_build(doc, data).ok()?),
        };
        let new_limit = limit(&output);
        let previous_limit = active_item_set_ref(before)
            .filter(|old| old.id == set.id)
            .and_then(|_| {
                self.cached_active_output_arc()
                    .or_else(|| evaluate_build(before, data).ok().map(Arc::new))
            })
            .map_or(new_limit, |out| limit(&out));
        let keep = if new_limit < previous_limit {
            new_limit
        } else {
            new_limit.max(f64::from(PLANNING_SLOTS))
        };
        Some((keep, output))
    }
}
