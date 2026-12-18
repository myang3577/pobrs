//! Debounced persistence of the passive tree camera and search text to build view state.

use std::time::Duration;

use gpui::{Context, Entity, Task};
use pob_workbench::settings::view_state::ViewStateChange;

use crate::workbench::WorkbenchStore;

/// Delay before persisting camera or search changes to `<TreeView>`.
const SAVE_DELAY: Duration = Duration::from_millis(400);

/// Tracks debounced camera and search persistence for the active build generation.
#[derive(Default)]
pub(crate) struct SavedViewSync {
    camera_task: Option<Task<()>>,
    search_task: Option<Task<()>>,
}

impl SavedViewSync {
    /// Cancels any pending save timers (for example when switching builds).
    pub(crate) fn clear(&mut self) {
        self.camera_task = None;
        self.search_task = None;
    }

    /// Schedules a debounced save of `(zoom_level, zoom_x, zoom_y)` for the current build.
    pub(crate) fn schedule_camera<V: 'static>(
        &mut self,
        store: Entity<WorkbenchStore>,
        camera: (f64, f64, f64),
        cx: &mut Context<V>,
    ) {
        let (zoom_level, zoom_x, zoom_y) = camera;
        self.camera_task = Some(schedule_view_change(
            store,
            ViewStateChange::TreeCamera {
                zoom_level,
                zoom_x,
                zoom_y,
            },
            cx,
        ));
    }

    /// Schedules a debounced save of the tree search text for the current build.
    pub(crate) fn schedule_search<V: 'static>(
        &mut self,
        store: Entity<WorkbenchStore>,
        search: String,
        cx: &mut Context<V>,
    ) {
        self.search_task = Some(schedule_view_change(
            store,
            ViewStateChange::TreeSearch { search },
            cx,
        ));
    }
}

fn schedule_view_change<V: 'static>(
    store: Entity<WorkbenchStore>,
    change: ViewStateChange,
    cx: &mut Context<V>,
) -> Task<()> {
    let generation = store.read(cx).build_generation();
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        store.update(cx, |store, cx| {
            if store.build_generation() == generation && store.build().is_some() {
                store.set_view_state(change, cx);
            }
        });
    })
}
