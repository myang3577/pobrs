//! Interaction tests for the [`Modal`] dialog overlay.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, KeyUpEvent, Keystroke, Modifiers, Render,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use rubigo::{Button, FocusNext, FocusPrevious, Modal, Select, SelectEntry, TextInput};

/// Whether the window draws the input outside the modal.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OutsideInput {
    Drawn,
    Gone,
}

struct Harness {
    outside_input: Entity<TextInput>,
    modal_input: Entity<TextInput>,
    modal_select: Entity<Select>,
    modal_open: bool,
    outside_input_state: OutsideInput,
    close_on_escape: bool,
    focus_modal_input: bool,
    outside_clicks: usize,
    applied: usize,
}

impl Harness {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            outside_input: cx.new(|cx| TextInput::new(window, cx)),
            modal_input: cx.new(|cx| TextInput::new(window, cx)),
            modal_select: cx.new(|cx| {
                Select::new(
                    "inner-select",
                    vec![SelectEntry::option("One"), SelectEntry::option("Two")],
                    cx,
                )
                .selected(Some(0))
            }),
            modal_open: false,
            outside_input_state: OutsideInput::Drawn,
            close_on_escape: true,
            focus_modal_input: false,
            outside_clicks: 0,
            applied: 0,
        }
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close_entity = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .size_full()
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(
                Button::new("outside-btn", "Outside")
                    .w(px(120.))
                    .h(px(30.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.outside_clicks += 1;
                        cx.notify();
                    })),
            )
            .when(self.outside_input_state == OutsideInput::Drawn, |el| {
                el.child(div().w(px(160.)).child(self.outside_input.clone()))
            })
            .when(self.modal_open, |el| {
                el.child(
                    Modal::new("test-modal", "Confirm")
                        .w(px(320.))
                        .close_on_escape(self.close_on_escape)
                        .when(self.focus_modal_input, |modal| {
                            modal.initial_focus(self.modal_input.focus_handle(cx))
                        })
                        .on_close(move |_, cx| {
                            let _ = close_entity.update(cx, |this, cx| {
                                this.modal_open = false;
                                cx.notify();
                            });
                        })
                        .child(self.modal_input.clone())
                        .child(self.modal_select.clone())
                        .footer(Button::new("apply-btn", "Apply").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.applied += 1;
                                this.modal_open = false;
                                cx.notify();
                            },
                        ))),
                )
            })
    }
}

fn open_modal_window(
    cx: &mut TestAppContext,
) -> (Entity<Harness>, Entity<TextInput>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(Harness::new);
    let outside = view.read_with(cx, |v, _| v.outside_input.clone());
    let handle = outside.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.run_until_parked();
    (view, outside, cx)
}

fn show_modal(view: &Entity<Harness>, close_on_escape: bool, cx: &mut VisualTestContext) {
    view.update(cx, |this, cx| {
        this.close_on_escape = close_on_escape;
        this.modal_open = true;
        cx.notify();
    });
    cx.run_until_parked();
}

/// Press and release Enter, which a [`Button`] needs to activate.
fn press_enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: "enter".to_owned(),
            key_char: None,
            modifiers: Modifiers::default(),
        },
    });
    cx.run_until_parked();
}

fn is_focused<V: Focusable + 'static>(entity: &Entity<V>, cx: &mut VisualTestContext) -> bool {
    let handle = entity.read_with(cx, Focusable::focus_handle);
    cx.update(|window, _| handle.is_focused(window))
}

#[gpui::test]
fn modal_blocks_clicks_underneath_and_restores_focus_on_escape(cx: &mut TestAppContext) {
    let (view, outside, cx) = open_modal_window(cx);
    assert!(is_focused(&outside, cx));
    show_modal(&view, true, cx);

    // Clicking the outside button at (30, 15) is blocked by the modal backdrop.
    cx.simulate_click(point(px(30.), px(15.)), Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.outside_clicks), 0);

    // Escape closes the modal and returns focus to the outside input.
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.modal_open));
    assert!(is_focused(&outside, cx));

    // After the modal closes, the outside button receives clicks again.
    cx.simulate_click(point(px(30.), px(15.)), Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.outside_clicks), 1);
}

#[gpui::test]
fn modal_focuses_its_initial_focus_and_restores_the_earlier_focus(cx: &mut TestAppContext) {
    let (view, outside, cx) = open_modal_window(cx);
    view.update(cx, |this, _| this.focus_modal_input = true);
    show_modal(&view, true, cx);
    let modal_input = view.read_with(cx, |v, _| v.modal_input.clone());
    assert!(is_focused(&modal_input, cx));

    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.modal_open));
    assert!(is_focused(&outside, cx));
}

#[gpui::test]
fn modal_does_not_restore_focus_to_an_element_that_is_gone(cx: &mut TestAppContext) {
    let (view, outside, cx) = open_modal_window(cx);
    show_modal(&view, true, cx);
    view.update(cx, |this, cx| {
        this.outside_input_state = OutsideInput::Gone;
        cx.notify();
    });
    cx.run_until_parked();

    // The input keeps its focus handle, but the window does not draw it, so it takes no keys.
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.modal_open));
    assert!(!is_focused(&outside, cx));
}

#[gpui::test]
fn modal_restores_focus_when_closed_by_footer_button(cx: &mut TestAppContext) {
    let (view, outside, cx) = open_modal_window(cx);
    assert!(is_focused(&outside, cx));
    show_modal(&view, true, cx);

    // Shift-Tab from the first modal control (Close) wraps to the Apply footer button; Enter
    // (KeyDown + KeyUp) activates Apply, closing the modal without going through on_close.
    cx.simulate_keystrokes("shift-tab");
    press_enter(cx);
    // Flush entities dropped by the test-mode frame redraw so release observers run.
    cx.update(|_, _| {});
    assert!(!view.read_with(cx, |v, _| v.modal_open));
    assert_eq!(view.read_with(cx, |v, _| v.applied), 1);
    assert!(is_focused(&outside, cx));
}

#[gpui::test]
fn modal_traps_tab_focus_inside_dialog(cx: &mut TestAppContext) {
    let (view, outside, cx) = open_modal_window(cx);
    let modal_input = view.read_with(cx, |v, _| v.modal_input.clone());
    let modal_select = view.read_with(cx, |v, _| v.modal_select.clone());
    show_modal(&view, true, cx);

    // Tabbing through every stop inside the modal never lands on the outside input.
    let mut saw_input = false;
    let mut saw_select = false;
    for _ in 0..8 {
        assert!(!is_focused(&outside, cx));
        saw_input |= is_focused(&modal_input, cx);
        saw_select |= is_focused(&modal_select, cx);
        cx.simulate_keystrokes("tab");
    }
    assert!(saw_input);
    assert!(saw_select);

    // Shift-Tab also stays trapped inside the modal.
    for _ in 0..8 {
        assert!(!is_focused(&outside, cx));
        cx.simulate_keystrokes("shift-tab");
    }
}

#[gpui::test]
fn modal_respects_close_on_escape_false_and_inner_popover_escape(cx: &mut TestAppContext) {
    let (view, _, cx) = open_modal_window(cx);
    let modal_select = view.read_with(cx, |v, _| v.modal_select.clone());

    // With close_on_escape(false), Escape does not close the modal.
    show_modal(&view, false, cx);

    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.modal_open));

    // Re-enable close_on_escape, open the inner Select, and press Escape:
    // the first Escape closes only the Select; the second Escape closes the Modal.
    view.update(cx, |this, cx| {
        this.close_on_escape = true;
        cx.notify();
    });
    cx.run_until_parked();

    let select_focus = modal_select.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&select_focus, cx));
    cx.run_until_parked();

    cx.simulate_keystrokes("enter");
    assert!(modal_select.read_with(cx, |s, _| s.is_open()));
    assert!(view.read_with(cx, |v, _| v.modal_open));

    cx.simulate_keystrokes("escape");
    assert!(!modal_select.read_with(cx, |s, _| s.is_open()));
    assert!(view.read_with(cx, |v, _| v.modal_open));

    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.modal_open));
}

#[gpui::test]
fn tab_from_open_select_in_modal_focuses_next_control(cx: &mut TestAppContext) {
    let (view, outside, cx) = open_modal_window(cx);
    let modal_select = view.read_with(cx, |v, _| v.modal_select.clone());
    show_modal(&view, true, cx);
    let select_focus = modal_select.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&select_focus, cx));
    cx.run_until_parked();

    // Tab closes the list and moves on to Apply, the control after the select.
    cx.simulate_keystrokes("enter tab");
    assert!(!modal_select.read_with(cx, |s, _| s.is_open()));
    assert!(!is_focused(&outside, cx));
    press_enter(cx);
    assert_eq!(view.read_with(cx, |v, _| v.applied), 1);
}
