//! Mouse selection: clicks, double clicks, and drags.

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, Render, TestAppContext, TextRun, VisualTestContext, Window, black, div, font,
    point, prelude::*, px,
};
use rubigo::{TextInput, Theme};

use super::{open, selection};

fn double_click(position: Point<Pixels>, cx: &mut VisualTestContext) {
    for click_count in 1..=2 {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count,
        });
    }
}

/// The window x of the end of `prefix` in the first input, before any scroll.
fn text_x(prefix: &str, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, cx| {
        let theme = Theme::get(cx);
        let run = TextRun {
            len: prefix.len(),
            font: font(theme.text.family.clone()),
            color: black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(
            prefix.to_owned().into(),
            theme.text.size,
            &[run],
            None,
        );
        theme.space.input_x + line.width
    })
}

#[gpui::test]
fn double_click_selects_a_word(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("alpha beta");
    double_click(point(px(15.), px(12.)), cx);
    assert_eq!(selection(&input, cx), 0..5);
}

#[gpui::test]
fn double_click_on_the_end_of_a_word_selects_the_word(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("alpha beta");
    // The right half of the last character is nearer to the space than to the character start.
    let x = text_x("alpha", cx) - px(1.);
    double_click(point(x, px(12.)), cx);
    assert_eq!(selection(&input, cx), 0..5);
}

#[gpui::test]
fn long_text_scrolls_to_keep_the_caret_visible(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("the quick brown fox jumps over the lazy dog");
    // The start of the text scrolled out of view, so the left edge shows a later character.
    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert!(input.read_with(cx, |input, _| input.selection().start) > 0);
    cx.simulate_keystrokes("home");
    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert_eq!(selection(&input, cx), 0..0);
}

#[gpui::test]
fn drag_selection_scrolls_past_the_field_edges(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);
    let long = "the quick brown fox jumps over the lazy dog";
    let none = Modifiers::default();

    cx.simulate_input(long);
    cx.simulate_keystrokes("home");
    cx.simulate_mouse_down(point(px(8.), px(12.)), MouseButton::Left, none);
    // The form is 120 px wide; the pointer leaves it to the right.
    cx.simulate_mouse_move(point(px(400.), px(12.)), MouseButton::Left, none);
    assert_eq!(selection(&input, cx), 0..long.len());
    cx.simulate_mouse_up(point(px(400.), px(12.)), MouseButton::Left, none);

    cx.simulate_mouse_down(point(px(100.), px(12.)), MouseButton::Left, none);
    let end = selection(&input, cx).end;
    assert!(end > 0);
    cx.simulate_mouse_move(point(px(-300.), px(12.)), MouseButton::Left, none);
    assert_eq!(selection(&input, cx), 0..end);
    cx.simulate_mouse_up(point(px(-300.), px(12.)), MouseButton::Left, none);

    // A move without the button pressed does not change the selection.
    cx.simulate_mouse_move(point(px(400.), px(12.)), None, none);
    assert_eq!(selection(&input, cx), 0..end);
}

struct CodeField {
    input: Entity<TextInput>,
}

impl Render for CodeField {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(120.)).child(self.input.clone())
    }
}

#[gpui::test]
fn a_click_into_a_select_all_field_selects_all_text(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|window, cx| CodeField {
        input: cx.new(|cx| {
            let mut input = TextInput::new(window, cx).read_only().select_all_on_click();
            input.set_text("code", cx);
            input
        }),
    });
    cx.update(|window, _| window.activate_window());
    let input = view.read_with(cx, |view, _| view.input.clone());

    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert_eq!(input.read_with(cx, |input, _| input.selection()), 0..4);

    // A click in the focused field places the caret, so part of the code can be selected.
    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert_eq!(input.read_with(cx, |input, _| input.selection()), 0..0);
}
