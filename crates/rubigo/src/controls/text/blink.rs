//! Shared caret blink timer for focused text controls.

use std::time::Duration;

use gpui::{Context, Task, Window};

/// Time between two caret blink phases, and the time the caret stays on after an edit.
pub(super) const BLINK_INTERVAL: Duration = Duration::from_millis(500);

/// Caret visibility state and active blink task.
pub(super) struct Blink {
    pub(super) visible: bool,
    task: Option<Task<()>>,
}

impl Default for Blink {
    fn default() -> Self {
        Self {
            visible: true,
            task: None,
        }
    }
}

impl Blink {
    /// Show the caret and toggle it after each [`BLINK_INTERVAL`].
    pub(super) fn start<T: 'static>(
        &mut self,
        window: &Window,
        cx: &mut Context<T>,
        get_blink: fn(&mut T) -> &mut Self,
    ) {
        self.visible = true;
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK_INTERVAL).await;
                let blinked = this.update(cx, |this, cx| {
                    let blink = get_blink(this);
                    blink.visible = !blink.visible;
                    cx.notify();
                });
                if blinked.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    /// Stop blinking and reset the caret to visible for the next focus.
    pub(super) fn stop<T: 'static>(&mut self, cx: &mut Context<T>) {
        *self = Self::default();
        cx.notify();
    }

    /// Keep the caret visible after an edit or caret move when blinking is active.
    pub(super) fn pause<T: 'static>(
        &mut self,
        window: &Window,
        cx: &mut Context<T>,
        get_blink: fn(&mut T) -> &mut Self,
    ) {
        if self.task.is_some() {
            self.start(window, cx, get_blink);
        }
    }
}
