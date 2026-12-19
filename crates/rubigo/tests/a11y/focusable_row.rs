//! Keyboard focus and activation of rows made focusable with [`FocusableRow`].

use gpui::{
    Context, FocusHandle, IntoElement, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px,
};
use rubigo::{FocusableRow, Theme};

#[gpui::test]
fn tab_focuses_rows_and_enter_or_space_clicks_them(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| Rows {
        handle: cx.focus_handle(),
        clicks: Vec::new(),
    });

    cx.update(Window::focus_next);
    press(cx, "enter", None);
    assert_eq!(view.read_with(cx, |view, _| view.clicks.clone()), [0]);

    cx.update(Window::focus_next);
    assert!(cx.update(|window, cx| view.read(cx).handle.is_focused(window)));
    press(cx, "space", Some(" "));
    assert_eq!(view.read_with(cx, |view, _| view.clicks.clone()), [0, 1]);
}

fn press(cx: &mut VisualTestContext, key: &str, key_char: Option<&str>) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: key.to_owned(),
            key_char: key_char.map(str::to_owned),
            modifiers: Modifiers::default(),
        },
    });
}

struct Rows {
    handle: FocusHandle,
    clicks: Vec<usize>,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |ix: usize, cx: &mut Context<Self>| {
            div()
                .id(("row", ix))
                .h(px(20.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.clicks.push(ix);
                    cx.notify();
                }))
        };
        let first = row(0, cx).focusable_row(Theme::get(cx));
        let second = row(1, cx).focusable_row_with(&self.handle, Theme::get(cx));
        div().flex().flex_col().child(first).child(second)
    }
}
