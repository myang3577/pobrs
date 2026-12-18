//! Paint order and pointer handling for overlapping deferred draws.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext, Context, Deferred, Entity, Focusable, IntoElement, Modifiers, MouseButton, Render,
    TestAppContext, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use rubigo::{Select, SelectEntry, Theme, layers};

struct PaintOrder(Rc<RefCell<Vec<&'static str>>>);

impl PaintOrder {
    fn record(&self, name: &'static str, layer: usize) -> Deferred {
        let order = Rc::clone(&self.0);
        deferred(
            canvas(
                |_, _, _| (),
                move |_, (), _, _| order.borrow_mut().push(name),
            )
            .absolute()
            .size(px(40.)),
        )
        .with_priority(layer)
    }
}

impl Render for PaintOrder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.borrow_mut().clear();
        div()
            .child(self.record("tooltip", layers::TOOLTIP))
            .child(self.record("menu", layers::MENU))
            .child(
                deferred(div().child(self.record("popover", layers::POPOVER)))
                    .with_priority(layers::FLOATING_PANEL),
            )
            .child(self.record("panel", layers::FLOATING_PANEL + layers::LAYER_SIZE - 1))
            .child(self.record("modal", layers::MODAL))
    }
}

#[gpui::test]
fn deferred_draws_paint_in_layer_order_even_when_nested(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(Vec::new()));
    let (_, visual) = cx.add_window_view(|_, _| PaintOrder(Rc::clone(&order)));
    assert!(visual.refresh().is_ok());
    assert_eq!(
        *order.borrow(),
        ["modal", "panel", "popover", "menu", "tooltip"]
    );
}

struct Harness {
    select: Entity<Select>,
    panel_clicks: usize,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div().size(px(400.)).occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.panel_clicks += 1;
                cx.notify();
            }),
        );
        div()
            .child(
                div()
                    .w(px(200.))
                    .debug_selector(|| "trigger".to_owned())
                    .child(self.select.clone()),
            )
            .child(
                deferred(anchored().position(point(px(0.), px(0.))).child(panel))
                    .with_priority(layers::FLOATING_PANEL),
            )
    }
}

#[gpui::test]
fn a_select_list_takes_clicks_over_a_floating_panel(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| Harness {
        select: cx.new(|cx| {
            let entries = ["Alpha", "Bravo", "Charlie"].map(SelectEntry::option);
            Select::new("select", entries.to_vec(), cx).selected(Some(0))
        }),
        panel_clicks: 0,
    });
    cx.update(|window, _| window.activate_window());
    let select = view.read_with(cx, |harness, _| harness.select.clone());
    let handle = select.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_keystrokes("enter");
    assert!(select.read_with(cx, |select, _| select.is_open()));

    // The middle of the last row of the list, which the floating panel also covers.
    let trigger = cx.debug_bounds("trigger");
    assert!(trigger.is_some(), "the trigger shows");
    let trigger = trigger.unwrap_or_default();
    let row_height = cx.update(|_, cx| Theme::get(cx).space.row_height);
    let row = point(trigger.center().x, trigger.bottom() + row_height * 2.5);
    cx.simulate_click(row, Modifiers::default());

    assert_eq!(view.read_with(cx, |harness, _| harness.panel_clicks), 0);
    assert!(!select.read_with(cx, |select, _| select.is_open()));
    assert_eq!(
        select.read_with(cx, |select, _| select.selected_label().map(str::to_owned)),
        Some("Charlie".to_owned())
    );
}
