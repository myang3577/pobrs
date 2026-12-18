//! Interaction tests for the multi-line [`TextArea`] control.

mod editing;
mod ime;
mod large_and_colors;
mod mouse;
mod navigation;
mod no_wrap;
mod owner;

use std::ops::Range;

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Pixels, Render, Subscription,
    TestAppContext, VisualTestContext, Window, div, prelude::*, px,
};
use rubigo::{FocusNext, FocusPrevious, TextArea, TextAreaEvent};

struct Form {
    areas: Vec<Entity<TextArea>>,
    events: Vec<TextAreaEvent>,
    width: Pixels,
    height: Pixels,
    _subscriptions: Vec<Subscription>,
}

impl Form {
    fn new(width: Pixels, height: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let areas = vec![
            cx.new(|cx| TextArea::new(window, cx).placeholder("Notes")),
            cx.new(|cx| TextArea::new(window, cx).tab_inserts_tab(true)),
            cx.new(|cx| {
                TextArea::new(window, cx)
                    .read_only()
                    .text_content("fixed line one\nfixed line two")
            }),
            cx.new(|cx| {
                let mut area = TextArea::new(window, cx);
                area.set_disabled(true, cx);
                area
            }),
        ];
        let subscriptions = areas
            .iter()
            .map(|area| cx.subscribe(area, |this, _, event, _| this.events.push(*event)))
            .collect();
        Self {
            areas,
            events: Vec::new(),
            width,
            height,
            _subscriptions: subscriptions,
        }
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut column = div()
            .flex()
            .flex_col()
            .w(self.width)
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx));
        for area in &self.areas {
            column = column.child(div().w(self.width).h(self.height).child(area.clone()));
        }
        column
    }
}

fn numbered_lines(count: usize, suffix: &str) -> String {
    (0..count)
        .map(|ix| format!("Row {ix:02}{suffix}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Open a form with 180x96 text areas and the first area focused.
fn open(cx: &mut TestAppContext) -> (Entity<Form>, Entity<TextArea>, &mut VisualTestContext) {
    open_sized(px(180.), px(96.), cx)
}

fn open_sized(
    width: Pixels,
    height: Pixels,
    cx: &mut TestAppContext,
) -> (Entity<Form>, Entity<TextArea>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (form, cx) = cx.add_window_view(|window, cx| Form::new(width, height, window, cx));
    let area = form.read_with(cx, |form, _| form.areas[0].clone());
    cx.update(|window, _| window.activate_window());
    focus(&area, cx);
    (form, area, cx)
}

fn focus(area: &Entity<TextArea>, cx: &mut VisualTestContext) {
    let handle = area.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.run_until_parked();
}

fn text(area: &Entity<TextArea>, cx: &mut VisualTestContext) -> String {
    area.read_with(cx, |area, _| area.text().to_string())
}

fn is_focused(area: &Entity<TextArea>, cx: &mut VisualTestContext) -> bool {
    let handle = area.read_with(cx, Focusable::focus_handle);
    cx.update(|window, _| handle.is_focused(window))
}

fn selection(area: &Entity<TextArea>, cx: &mut VisualTestContext) -> Range<usize> {
    area.read_with(cx, |area, _| area.selection())
}

fn areas(form: &Entity<Form>, cx: &mut VisualTestContext) -> Vec<Entity<TextArea>> {
    form.read_with(cx, |form, _| form.areas.clone())
}

fn scroll_y(area: &Entity<TextArea>, cx: &mut VisualTestContext) -> Pixels {
    area.read_with(cx, |area, _| -area.scroll_handle().offset().y)
}
