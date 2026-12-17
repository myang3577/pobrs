//! Caret blink of a focused [`TextInput`] in the active window.

use std::time::Duration;

use gpui::{Context, Task, Window};

use super::TextInput;

/// Time between two caret blink phases, and the time the caret stays on after an edit.
pub(super) const BLINK_INTERVAL: Duration = Duration::from_millis(500);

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

impl TextInput {
    /// Show the caret and blink it after [`BLINK_INTERVAL`]. A new start replaces the running
    /// blink, so the caret stays on while the user types or moves it.
    pub(super) fn start_blinking(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.blink.visible = true;
        self.blink.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK_INTERVAL).await;
                let blinked = this.update(cx, |this, cx| {
                    this.blink.visible = !this.blink.visible;
                    cx.notify();
                });
                if blinked.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    pub(super) fn stop_blinking(&mut self, cx: &mut Context<Self>) {
        self.blink = Blink::default();
        cx.notify();
    }

    /// Keep the caret on after an edit or a caret move.
    pub(super) fn pause_blinking(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.blink.task.is_some() {
            self.start_blinking(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        AppContext, Context, Entity, Focusable, IntoElement, Render, TestAppContext,
        VisualTestContext, Window, div, prelude::*,
    };

    use super::{BLINK_INTERVAL, TextInput};

    struct Root {
        input: Entity<TextInput>,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(self.input.clone())
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<TextInput>, &mut VisualTestContext) {
        assert!(cx.update(crate::init).is_ok());
        let (root, cx) = cx.add_window_view(|window, cx| Root {
            input: cx.new(|cx| TextInput::new(window, cx)),
        });
        let input = root.read_with(cx, |root, _| root.input.clone());
        let handle = input.read_with(cx, Focusable::focus_handle);
        cx.update(|window, cx| {
            window.activate_window();
            window.focus(&handle, cx);
        });
        cx.run_until_parked();
        (input, cx)
    }

    fn visible(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> bool {
        input.read_with(cx, |input, _| input.blink.visible)
    }

    #[gpui::test]
    fn caret_blinks_and_stays_on_while_typing(cx: &mut TestAppContext) {
        let (input, cx) = open(cx);

        assert!(visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL);
        assert!(!visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL);
        assert!(visible(&input, cx));

        cx.executor().advance_clock(BLINK_INTERVAL);
        cx.simulate_input("a");
        assert!(visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL / 2);
        cx.simulate_input("b");
        cx.executor().advance_clock(BLINK_INTERVAL / 2);
        assert!(visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL / 2);
        assert!(!visible(&input, cx));
    }

    #[gpui::test]
    fn caret_stops_blinking_in_an_inactive_window(cx: &mut TestAppContext) {
        let (input, cx) = open(cx);

        cx.deactivate_window();
        for _ in 0..3 {
            cx.executor().advance_clock(BLINK_INTERVAL);
            assert!(visible(&input, cx));
        }
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.executor().advance_clock(BLINK_INTERVAL);
        assert!(!visible(&input, cx));
    }
}
