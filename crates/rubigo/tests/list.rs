//! Interaction tests for the virtual [`List`] control.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, Render, Subscription, TestAppContext, VisualTestContext, Window, div, point,
    prelude::*, px,
};
use rubigo::{List, ListEvent};

const NAMES: &[&str] = &[
    "Alpha", "Beta", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India",
    "Juliet", "Kilo",
];

struct Harness {
    list: Entity<List>,
    events: Vec<ListEvent>,
    _sub: Subscription,
}

impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| {
            List::new(
                "test-list",
                NAMES.len(),
                |ix, _, _, _| div().child(NAMES[ix]).into_any_element(),
                cx,
            )
            .row_height(px(24.))
            .selected(Some(0))
            .row_disabled(|ix, _| ix == 1)
            .type_to_find(|ix, _| NAMES[ix].into())
        });
        let sub = cx.subscribe(&list, |this, _, event, _| this.events.push(*event));
        Self {
            list,
            events: Vec::new(),
            _sub: sub,
        }
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // 5 visible rows (120 px)
        div().w(px(200.)).h(px(120.)).child(self.list.clone())
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Harness>, Entity<List>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    let list = view.read_with(cx, |v, _| v.list.clone());
    let handle = list.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.run_until_parked();
    (view, list, cx)
}

#[gpui::test]
fn keyboard_navigation_skips_disabled_rows_and_activates(cx: &mut TestAppContext) {
    let (view, list, cx) = open(cx);

    // Row 1 ("Beta") is disabled, so Down jumps from 0 to 2.
    cx.simulate_keystrokes("down");
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(2));

    cx.simulate_keystrokes("end");
    assert_eq!(
        list.read_with(cx, |l, _| l.selected_index()),
        Some(NAMES.len() - 1)
    );

    cx.simulate_keystrokes("pageup");
    let after_page_up = list.read_with(cx, |l, _| l.selected_index());
    assert!(after_page_up < Some(NAMES.len() - 1));

    cx.simulate_keystrokes("pagedown");
    assert_eq!(
        list.read_with(cx, |l, _| l.selected_index()),
        Some(NAMES.len() - 1)
    );

    cx.simulate_keystrokes("home");
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(0));

    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.events.contains(&ListEvent::Activate(0))));
}

#[gpui::test]
fn double_click_selects_and_activates_a_row(cx: &mut TestAppContext) {
    let (view, list, cx) = open(cx);

    // Row 2 sits at y = 48..72 (plus 1 px border).
    let pos = point(px(50.), px(60.));
    for click_count in 1..=2 {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: pos,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: pos,
            modifiers: Modifiers::default(),
            click_count,
        });
    }
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(2));
    assert!(view.read_with(cx, |v, _| v.events.contains(&ListEvent::Activate(2))));
}

#[gpui::test]
fn type_to_find_jumps_to_matching_enabled_row(cx: &mut TestAppContext) {
    let (_, list, cx) = open(cx);

    cx.simulate_keystrokes("d e");
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(4));

    // Moving with a navigation key resets the type-ahead buffer; "Beta" (index 1) is disabled,
    // so typing "b" lands on "Bravo" (index 2).
    cx.simulate_keystrokes("home b");
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(2));
}

#[gpui::test]
fn outline_selected_frames_only_the_selected_row(cx: &mut TestAppContext) {
    let (_, plain, cx) = open(cx);
    assert_eq!(plain.read_with(cx, |l, _| l.selected_index()), Some(0));
    assert!(
        cx.debug_bounds("list-selected-outline").is_none(),
        "a list frames no row by default"
    );

    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut harness = Harness::new(cx);
        harness.list = cx.new(|cx| {
            List::new(
                "outlined-list",
                NAMES.len(),
                |ix, _, _, _| div().child(NAMES[ix]).into_any_element(),
                cx,
            )
            .row_height(px(24.))
            .outline_selected()
        });
        harness
    });
    let list = view.read_with(cx, |v, _| v.list.clone());
    assert!(cx.debug_bounds("list-selected-outline").is_none());
    list.update(cx, |list, cx| list.set_selected(Some(2), cx));
    cx.run_until_parked();
    let outline = cx.debug_bounds("list-selected-outline");
    // Row 2 sits at y = 48..72 inside the 1 px border of the list.
    assert_eq!(
        outline.map(|b| (b.origin.y, b.size.height)),
        Some((px(49.), px(24.)))
    );
}

#[gpui::test]
fn select_by_moves_like_the_arrow_keys_and_reset_selects_the_first(cx: &mut TestAppContext) {
    let (view, list, cx) = open(cx);

    // Row 1 is disabled, so one step down from row 0 selects row 2.
    list.update(cx, |list, cx| list.select_by(1, cx));
    cx.run_until_parked();
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(2));
    assert_eq!(
        view.read_with(cx, |v, _| v.events.last().copied()),
        Some(ListEvent::Select(Some(2)))
    );
    list.update(cx, |list, cx| list.select_by(-1, cx));
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(0));

    list.update(cx, |list, cx| {
        list.set_selected(Some(5), cx);
        list.reset(3, cx);
    });
    assert_eq!(
        list.read_with(cx, |l, _| (l.count(), l.selected_index())),
        (3, Some(0))
    );
    list.update(cx, |list, cx| list.reset(0, cx));
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), None);
}

#[gpui::test]
fn header_rows_are_skipped_and_not_clickable(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut harness = Harness::new(cx);
        harness.list = cx.new(|cx| {
            List::new(
                "header-list",
                NAMES.len(),
                |ix, _, _, _| {
                    div()
                        .debug_selector(move || format!("header-list-{ix}"))
                        .child(NAMES[ix])
                        .into_any_element()
                },
                cx,
            )
            .row_height(px(24.))
            .header_rows(|ix, _| ix == 0 || ix == 3)
        });
        harness
    });
    let list = view.read_with(cx, |v, _| v.list.clone());

    // Reset selects the first row that is not a header, and the keys step over headers.
    list.update(cx, |list, cx| list.reset(NAMES.len(), cx));
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(1));
    list.update(cx, |list, cx| list.select_by(-1, cx));
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(1));
    list.update(cx, |list, cx| list.select_by(2, cx));
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(4));

    // A click on header row 3 (y = 72..96) changes nothing.
    cx.run_until_parked();
    cx.simulate_click(point(px(50.), px(84.)), Modifiers::default());
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(4));

    // Up from the bottom to row 4 shows header row 3 above it.
    list.update(cx, |list, cx| list.set_selected(Some(NAMES.len() - 1), cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("header-list-3").is_none(),
        "row 3 is out of view"
    );
    for _ in 0..7 {
        list.update(cx, |list, cx| list.select_by(-1, cx));
        cx.run_until_parked();
    }
    assert_eq!(list.read_with(cx, |l, _| l.selected_index()), Some(4));
    assert!(
        cx.debug_bounds("header-list-3").is_some(),
        "the header shows"
    );
}
