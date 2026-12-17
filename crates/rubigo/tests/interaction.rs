//! Interaction tests for the themed controls.

use gpui::{
    Context, IntoElement, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext, Window, div,
    point, prelude::*, px,
};
use rubigo::{Button, Checkbox, Tab, Tabs, Theme};

#[gpui::test]
fn initialization_installs_hairline(cx: &mut TestAppContext) {
    cx.update(|cx| {
        assert!(!cx.has_global::<Theme>());
        assert!(rubigo::init(cx).is_ok());
        let theme = Theme::get(cx);
        assert_eq!(theme.text.family.as_ref(), "Geist");
        assert_eq!(theme.text.mono_family.as_ref(), "Geist Mono");
    });
}

#[gpui::test]
fn checkbox_clicks_toggle_the_caller_state(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| Controls::default());

    // Click the label as well as the square.
    cx.simulate_click(point(px(40.), px(12.)), Modifiers::default());
    assert!(view.read_with(cx, |view, _| view.checked));
    cx.simulate_click(point(px(7.), px(12.)), Modifiers::default());
    assert!(!view.read_with(cx, |view, _| view.checked));
}

#[gpui::test]
fn tab_click_selects_only_an_enabled_tab(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| Controls::default());

    cx.simulate_click(point(px(60.), px(38.)), Modifiers::default());
    assert_eq!(view.read_with(cx, |view, _| view.selected), 1);
    cx.simulate_click(point(px(110.), px(38.)), Modifiers::default());
    assert_eq!(view.read_with(cx, |view, _| view.selected), 1);
}

#[gpui::test]
fn disabled_button_ignores_clicks(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| Controls::default());

    cx.simulate_click(point(px(15.), px(64.)), Modifiers::default());
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 0);
    cx.simulate_click(point(px(70.), px(64.)), Modifiers::default());
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
}

#[gpui::test]
fn focused_checkbox_responds_to_space(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| Controls::default());

    cx.update(Window::focus_next);
    cx.simulate_keystrokes("space");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: "space".to_owned(),
            key_char: Some(" ".to_owned()),
            modifiers: Modifiers::default(),
        },
    });
    assert!(view.read_with(cx, |view, _| view.checked));
}

#[derive(Default)]
struct Controls {
    checked: bool,
    selected: usize,
    clicks: usize,
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                Checkbox::new("check", "Check", self.checked)
                    .h(px(26.))
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.checked = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Tabs::new("tabs").h(px(26.)).children(
                    ["First", "Second", "Third"]
                        .into_iter()
                        .enumerate()
                        .map(|(index, label)| {
                            Tab::new(("tab", index), label)
                                .w(px(48.))
                                .selected(self.selected == index)
                                .disabled(index == 2)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected = index;
                                    cx.notify();
                                }))
                        }),
                ),
            )
            .child(
                div().flex().h(px(26.)).children(
                    ["Disabled", "Enabled"]
                        .into_iter()
                        .enumerate()
                        .map(|(index, label)| {
                            Button::new(("button", index), label)
                                .w(px(60.))
                                .disabled(index == 0)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clicks += 1;
                                    cx.notify();
                                }))
                        }),
                ),
            )
    }
}
