//! Queued reads and changes of the items that all builds of a game share.
//!
//! The shared items file has no lock, so every read and change runs in the edit queue. Two
//! changes then never read the same old file, and each list comes back in queue order.

use gpui::{App, Context};
use pob_workbench::library::SharedItemView;
use pob_workbench::{Workbench, WorkbenchError};

use super::WorkbenchStore;

/// The shared items, each with the slots of the active build that accept it.
pub type SharedItemList = Vec<(SharedItemView, Vec<String>)>;

/// Lists the shared items after `change`, with the slots of `slots` that accept each.
fn listed(
    workbench: &Workbench,
    change: impl FnOnce(&Workbench) -> Result<Vec<SharedItemView>, WorkbenchError>,
    slots: &[String],
) -> Result<SharedItemList, WorkbenchError> {
    Ok(change(workbench)?
        .into_iter()
        .map(|item| {
            let fits = workbench
                .item_text_slots(&item.raw, slots)
                .unwrap_or_default();
            (item, fits)
        })
        .collect())
}

impl WorkbenchStore {
    /// Lists the shared items after earlier changes. `slots` are the slots to check for fit.
    pub fn list_shared_items(
        &mut self,
        slots: Vec<String>,
        on_done: impl FnOnce(Result<SharedItemList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.change_shared_items(None, Workbench::list_shared_items, slots, on_done, cx);
    }

    /// Adds a copy of item `id` of the active build to the shared items.
    pub fn share_item(
        &mut self,
        id: u32,
        slots: Vec<String>,
        on_done: impl FnOnce(Result<SharedItemList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self.build_generation();
        let change = move |wb: &Workbench| wb.share_item(id);
        self.change_shared_items(Some(generation), change, slots, on_done, cx);
    }

    /// Adds item text to the shared items.
    pub fn share_item_text(
        &mut self,
        raw: String,
        slots: Vec<String>,
        on_done: impl FnOnce(Result<SharedItemList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let change = move |wb: &Workbench| wb.share_item_text(&raw);
        self.change_shared_items(None, change, slots, on_done, cx);
    }

    /// Removes shared item `id`.
    pub fn delete_shared_item(
        &mut self,
        id: u32,
        slots: Vec<String>,
        on_done: impl FnOnce(Result<SharedItemList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let change = move |wb: &Workbench| wb.delete_shared_item(id);
        self.change_shared_items(None, change, slots, on_done, cx);
    }

    fn change_shared_items(
        &mut self,
        expected_generation: Option<u64>,
        change: impl FnOnce(&Workbench) -> Result<Vec<SharedItemView>, WorkbenchError> + Send + 'static,
        slots: Vec<String>,
        on_done: impl FnOnce(Result<SharedItemList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_serialized(
            false,
            expected_generation,
            move |wb| Ok((listed(wb, change, &slots)?, None)),
            on_done,
            cx,
        );
    }
}
