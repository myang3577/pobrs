//! Debounced persistence of the passive tree camera and search text to build view state.

use std::time::Duration;

use gpui::{Context, Entity, Task};
use pob_session::settings::view_state::ViewStateChange;

use crate::session::SessionController;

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
        session: Entity<SessionController>,
        camera: (f64, f64, f64),
        cx: &mut Context<V>,
    ) {
        let (zoom_level, zoom_x, zoom_y) = camera;
        self.camera_task = Some(schedule_view_change(
            session,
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
        session: Entity<SessionController>,
        search: String,
        cx: &mut Context<V>,
    ) {
        self.search_task = Some(schedule_view_change(
            session,
            ViewStateChange::TreeSearch { search },
            cx,
        ));
    }
}

fn schedule_view_change<V: 'static>(
    session: Entity<SessionController>,
    change: ViewStateChange,
    cx: &mut Context<V>,
) -> Task<()> {
    let generation = session.read(cx).build_generation();
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        session.update(cx, |session, cx| {
            if session.build_generation() == generation && session.build().is_some() {
                session.set_view_state(change, cx);
            }
        });
    })
}
