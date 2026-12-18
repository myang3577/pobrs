//! Areas whose owner handles Enter as a submit and keeps the undo history.

use gpui::{
    AppContext, Context, Entity, IntoElement, Render, Subscription, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px,
};
use rubigo::{TextArea, TextAreaEvent, TextInput};

use super::{focus, text};

struct Owner {
    area: Entity<TextArea>,
    input: Entity<TextInput>,
    events: Vec<TextAreaEvent>,
    _subscription: Subscription,
}

impl Render for Owner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(220.))
            .child(
                div()
                    .debug_selector(|| "owner-area".to_owned())
                    .child(self.area.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "owner-input".to_owned())
                    .child(self.input.clone()),
            )
    }
}

fn open_owner(
    cx: &mut TestAppContext,
) -> (Entity<Owner>, Entity<TextArea>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (owner, cx) = cx.add_window_view(|window, cx| {
        let area = cx.new(|cx| {
            TextArea::new(window, cx)
                .soft_wrap(false)
                .rows(1)
                .submit_on_enter(true)
                .external_undo(true)
                .lined()
        });
        let input = cx.new(|cx| TextInput::new(window, cx));
        let subscription = cx.subscribe(&area, |owner: &mut Owner, _, event, _| {
            owner.events.push(*event);
        });
        Owner {
            area,
            input,
            events: Vec::new(),
            _subscription: subscription,
        }
    });
    let area = owner.read_with(cx, |owner, _| owner.area.clone());
    cx.update(|window, _| window.activate_window());
    focus(&area, cx);
    (owner, area, cx)
}

fn events(owner: &Entity<Owner>, cx: &mut VisualTestContext) -> Vec<TextAreaEvent> {
    owner.read_with(cx, |owner, _| owner.events.clone())
}

#[gpui::test]
fn enter_submits_and_shift_enter_inserts_a_line_break(cx: &mut TestAppContext) {
    let (owner, area, cx) = open_owner(cx);

    cx.simulate_input("code");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&area, cx), "code");
    assert_eq!(events(&owner, cx).last(), Some(&TextAreaEvent::Submit));

    cx.simulate_keystrokes("shift-enter");
    assert_eq!(text(&area, cx), "code\n");
    assert_eq!(events(&owner, cx).last(), Some(&TextAreaEvent::Change));
}

#[gpui::test]
fn undo_and_redo_go_to_the_owner_and_keep_the_text(cx: &mut TestAppContext) {
    let (owner, area, cx) = open_owner(cx);

    cx.simulate_input("abc");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "abc");
    assert_eq!(events(&owner, cx).last(), Some(&TextAreaEvent::Undo));

    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(text(&area, cx), "abc");
    assert_eq!(events(&owner, cx).last(), Some(&TextAreaEvent::Redo));
}

#[gpui::test]
fn enter_inserts_a_line_break_by_default(cx: &mut TestAppContext) {
    let (_, area, cx) = super::open(cx);
    cx.simulate_input("a");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&area, cx), "a\n");
}

#[gpui::test]
fn a_lined_row_is_as_high_as_a_text_input(cx: &mut TestAppContext) {
    let (_, _, cx) = open_owner(cx);
    let height = |selector: &'static str, cx: &mut VisualTestContext| {
        cx.debug_bounds(selector)
            .map_or(px(0.), |bounds| bounds.size.height)
    };
    let area = height("owner-area", cx);
    let input = height("owner-input", cx);
    assert!(input > px(20.), "input height {input:?}");
    assert!(
        (area - input).abs() <= px(1.),
        "area {area:?}, input {input:?}"
    );
}
