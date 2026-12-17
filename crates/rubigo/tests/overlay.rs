//! Surfaces over the page: the toast stack (order, title and body, Dismiss, removal by ID) and
//! button tooltips.

use std::time::Duration;

use gpui::{
    Context, IntoElement, Modifiers, Render, Subscription, TestAppContext, VisualTestContext,
    Window, div, point, prelude::*, px,
};
use rubigo::{Button, ToastStack, Toasts};

/// A page with a toast stack and two buttons with tooltips.
struct Page {
    _toasts: Subscription,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .items_start()
            .gap(px(40.))
            .p(px(40.))
            .child(Button::new("save", "Save").tooltip("Save the file"))
            .child(
                Button::new("undo", "Undo")
                    .tooltip("Undo the edit")
                    .disabled(true),
            )
            .child(ToastStack::new("toasts").w(px(312.)))
    }
}

fn open(cx: &mut TestAppContext) -> &mut VisualTestContext {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|_, cx| Page {
        _toasts: cx.observe_global::<Toasts>(|_, cx| cx.notify()),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx
}

fn messages(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| Toasts::messages(cx))
        .into_iter()
        .map(|message| message.to_string())
        .collect()
}

#[gpui::test]
fn stacks_the_toasts_upward_and_dismiss_hides_one(cx: &mut TestAppContext) {
    let cx = open(cx);
    let first = cx.update(|_, cx| Toasts::add("Update Available\nAn update is ready", cx));
    cx.update(|_, cx| Toasts::add("Second", cx));
    cx.run_until_parked();
    assert_eq!(
        messages(cx),
        ["Update Available\nAn update is ready", "Second"]
    );

    let (older, newer) = (cx.debug_bounds("toast-1"), cx.debug_bounds("toast-2"));
    assert!(older.is_some() && newer.is_some(), "both toasts show");
    let (Some(older), Some(newer)) = (older, newer) else {
        return;
    };
    assert!(
        older.top() > newer.top(),
        "the oldest toast is at the bottom"
    );
    assert!(older.size.height > newer.size.height, "a body adds a line");

    let dismiss = older.bottom_left() + point(px(20.), px(-12.));
    cx.simulate_click(dismiss, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(messages(cx), ["Second"]);
    assert!(cx.debug_bounds("toast-1").is_none());

    cx.update(|_, cx| Toasts::remove(first, cx));
    assert_eq!(messages(cx), ["Second"], "a hidden ID does nothing");
}

#[gpui::test]
fn removes_a_toast_by_its_id(cx: &mut TestAppContext) {
    let cx = open(cx);
    let id = cx.update(|_, cx| Toasts::add("Building Power Report...", cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("toast-1").is_some());
    cx.update(|_, cx| Toasts::remove(id, cx));
    cx.run_until_parked();
    assert_eq!(messages(cx), Vec::<String>::new());
    assert!(cx.debug_bounds("toast-1").is_none());
}

/// Rests the pointer on the button `id` until a tooltip can show.
fn rest_on(id: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(id);
    assert!(bounds.is_some(), "{id} shows");
    if let Some(bounds) = bounds {
        cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    }
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
}

#[gpui::test]
fn a_button_shows_its_tooltip_while_the_pointer_rests_on_it(cx: &mut TestAppContext) {
    let cx = open(cx);
    rest_on("save", cx);
    assert!(cx.debug_bounds("tooltip-Save the file").is_some());

    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tooltip-Save the file").is_none());

    rest_on("undo", cx);
    assert!(
        cx.debug_bounds("tooltip-Undo the edit").is_some(),
        "a disabled button tells what it does"
    );
}
