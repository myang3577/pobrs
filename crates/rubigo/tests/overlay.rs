//! Surfaces over the page: the toast stack (order, title and body, Dismiss, removal by ID) and
//! button tooltips.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, IntoElement, Modifiers, Render, Subscription, TestAppContext, VisualTestContext,
    Window, div, point, prelude::*, px,
};
use rubigo::{Button, ToastAction, ToastStack, Toasts};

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

fn page(cx: &mut Context<Page>) -> Page {
    Page {
        _toasts: cx.observe_global::<Toasts>(|_, cx| cx.notify()),
    }
}

fn open(cx: &mut TestAppContext) -> &mut VisualTestContext {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|_, cx| page(cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx
}

fn messages(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| Toasts::messages(window.window_handle().window_id(), cx))
        .into_iter()
        .map(|message| message.to_string())
        .collect()
}

#[gpui::test]
fn stacks_the_toasts_upward_and_dismiss_hides_one(cx: &mut TestAppContext) {
    let cx = open(cx);
    let first = cx.update(|window, cx| {
        Toasts::add(
            window.window_handle().window_id(),
            "Update Available\nAn update is ready",
            cx,
        )
    });
    cx.update(|window, cx| Toasts::add(window.window_handle().window_id(), "Second", cx));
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

    let dismiss = older.top_right() + point(px(-24.), px(22.));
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
    let id = cx.update(|window, cx| {
        Toasts::add(
            window.window_handle().window_id(),
            "Building Power Report...",
            cx,
        )
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("toast-1").is_some());
    cx.update(|_, cx| Toasts::remove(id, cx));
    cx.run_until_parked();
    assert_eq!(messages(cx), Vec::<String>::new());
    assert!(cx.debug_bounds("toast-1").is_none());
}

#[gpui::test]
fn a_toast_shows_only_in_its_window_and_closes_with_it(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let first = cx.add_window(|_, cx| page(cx));
    let second = cx.add_window(|_, cx| page(cx));
    let mut first_cx = VisualTestContext::from_window(first.into(), cx);
    let mut second_cx = VisualTestContext::from_window(second.into(), cx);
    first_cx.update(|window, cx| {
        Toasts::add(window.window_handle().window_id(), "First window", cx);
    });
    first_cx.run_until_parked();
    second_cx.run_until_parked();
    assert_eq!(messages(&mut first_cx), ["First window"]);
    assert!(first_cx.debug_bounds("toast-1").is_some());
    assert_eq!(messages(&mut second_cx), Vec::<String>::new());
    assert!(second_cx.debug_bounds("toast-1").is_none());

    let closed = first.window_id();
    first_cx.update(|window, _| window.remove_window());
    first_cx.run_until_parked();
    assert!(
        cx.update(|cx| Toasts::messages(closed, cx)).is_empty(),
        "a closed window keeps no toast"
    );
}

#[gpui::test]
fn toast_action_runs_and_dismisses_the_toast(cx: &mut TestAppContext) {
    let cx = open(cx);
    let clicked = Rc::new(Cell::new(false));
    let on_click = Rc::clone(&clicked);
    cx.update(|window, cx| {
        Toasts::add_with_action(
            window.window_handle().window_id(),
            "Agent: Level 42",
            ToastAction::new("View", move |_, _| on_click.set(true)),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(messages(cx), ["Agent: Level 42"]);

    let action = cx.debug_bounds("toast-action-1");
    assert!(action.is_some(), "the toast action button shows");
    if let Some(bounds) = action {
        cx.simulate_click(bounds.center(), Modifiers::none());
    }
    cx.run_until_parked();
    assert!(clicked.get(), "clicking the action ran its callback");
    assert!(
        messages(cx).is_empty(),
        "clicking the action dismissed the toast"
    );
}

#[gpui::test]
fn a_progress_toast_fills_its_bar_and_stays_hidden_after_a_dismiss(cx: &mut TestAppContext) {
    let cx = open(cx);
    let id = cx.update(|window, cx| {
        let window = window.window_handle().window_id();
        Toasts::add_with_progress(window, "Downloading\n1 of 4 MB", 25, cx)
    });
    cx.run_until_parked();
    assert!(filled(cx, 0.25), "a quarter of the bar is filled");

    cx.update(|_, cx| Toasts::set_progress(id, "Downloading\n3 of 4 MB", 75, cx));
    cx.run_until_parked();
    assert_eq!(messages(cx), ["Downloading\n3 of 4 MB"]);
    assert!(filled(cx, 0.75), "three quarters of the bar are filled");

    cx.update(|_, cx| {
        Toasts::remove(id, cx);
        Toasts::set_progress(id, "Downloading\n4 of 4 MB", 100, cx);
    });
    assert_eq!(messages(cx), Vec::<String>::new());
}

/// Whether the bar of the first toast is filled to `fraction` of its width.
fn filled(cx: &mut VisualTestContext, fraction: f32) -> bool {
    let bar = cx.debug_bounds("toast-progress-1");
    let fill = cx.debug_bounds("toast-progress-1-fill");
    let (Some(bar), Some(fill)) = (bar, fill) else {
        return false;
    };
    bar.size.width > px(200.) && (fill.size.width - bar.size.width * fraction).abs() < px(1.)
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
