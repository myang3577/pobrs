//! Interaction tests for the themed controls.

use std::time::Duration;

use gpui::{
    AccessibleAction, App, Context, Element, FontWeight, IntoElement, KeyUpEvent, Keystroke,
    Modifiers, Render, RenderOnce, Role, TestAppContext, Toggled, Window, accesskit, div, point,
    prelude::*, px,
};
use rubigo::{Button, Checkbox, IconName, Tab, Tabs, Theme};

#[gpui::test]
fn initialization_installs_the_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        assert!(!cx.has_global::<Theme>());
        assert!(rubigo::init(cx).is_ok());
        let theme = Theme::get(cx);
        assert_eq!(theme.text.family.as_ref(), "Barlow");
        assert_eq!(theme.text.heading_family.as_ref(), "Barlow Semi Condensed");
        assert_eq!(theme.text.mono_family.as_ref(), "Geist Mono");
        assert_eq!(theme.text.game_family.as_ref(), "Fontin SmallCaps");
        assert_eq!(theme.text.section_weight, FontWeight::SEMIBOLD);
        assert_eq!(theme.text.tab_weight, FontWeight::MEDIUM);
        assert_eq!(theme.text.tab_selected_weight, FontWeight::SEMIBOLD);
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

#[gpui::test]
fn disabled_controls_expose_accesskit_disabled_state(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|_, _| Controls::default());

    cx.update(|window, cx| {
        let enabled_button = a11y_node(
            Button::new("enabled-btn", "Run").on_click(|_, _, _| {}),
            Role::Button,
            window,
            cx,
        );
        assert!(!enabled_button.is_disabled());
        assert!(enabled_button.supports_action(AccessibleAction::Click));
        assert!(enabled_button.supports_action(AccessibleAction::Focus));

        let disabled_button = a11y_node(
            Button::new("disabled-btn", "Disabled")
                .disabled(true)
                .on_click(|_, _, _| {}),
            Role::Button,
            window,
            cx,
        );
        assert!(disabled_button.is_disabled());
        assert!(!disabled_button.supports_action(AccessibleAction::Click));
        assert!(!disabled_button.supports_action(AccessibleAction::Focus));

        let enabled_checkbox = a11y_node(
            Checkbox::new("enabled-cb", "Show details", true).on_change(|_, _, _| {}),
            Role::CheckBox,
            window,
            cx,
        );
        assert!(!enabled_checkbox.is_disabled());
        assert_eq!(enabled_checkbox.toggled(), Some(Toggled::True));
        assert!(enabled_checkbox.supports_action(AccessibleAction::Click));
        assert!(enabled_checkbox.supports_action(AccessibleAction::Focus));

        let named_checkbox = a11y_node(
            Checkbox::new("named-cb", "", false)
                .aria_label("Enable Default")
                .on_change(|_, _, _| {}),
            Role::CheckBox,
            window,
            cx,
        );
        assert_eq!(named_checkbox.label(), Some("Enable Default"));

        let disabled_checkbox = a11y_node(
            Checkbox::new("disabled-cb", "Disabled", false)
                .disabled(true)
                .on_change(|_, _, _| {}),
            Role::CheckBox,
            window,
            cx,
        );
        assert!(disabled_checkbox.is_disabled());
        assert_eq!(disabled_checkbox.toggled(), Some(Toggled::False));
        assert!(!disabled_checkbox.supports_action(AccessibleAction::Click));
        assert!(!disabled_checkbox.supports_action(AccessibleAction::Focus));

        let enabled_tab = a11y_node(
            Tab::new("enabled-tab", "Overview")
                .selected(true)
                .on_click(|_, _, _| {}),
            Role::Tab,
            window,
            cx,
        );
        assert!(!enabled_tab.is_disabled());
        assert_eq!(enabled_tab.is_selected(), Some(true));
        assert!(enabled_tab.supports_action(AccessibleAction::Click));
        assert!(enabled_tab.supports_action(AccessibleAction::Focus));

        let disabled_tab = a11y_node(
            Tab::new("disabled-tab", "History")
                .disabled(true)
                .on_click(|_, _, _| {}),
            Role::Tab,
            window,
            cx,
        );
        assert!(disabled_tab.is_disabled());
        assert_eq!(disabled_tab.is_selected(), Some(false));
        assert!(!disabled_tab.supports_action(AccessibleAction::Click));
        assert!(!disabled_tab.supports_action(AccessibleAction::Focus));
    });
}

#[gpui::test]
fn wrapped_controls_register_in_window_a11y_tree(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|_, _| Controls::default());

    cx.simulate_accessibility_activation();
    assert!(cx.refresh().is_ok());
    let tree = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default();
    assert!(tree.contains("\"role\": \"CheckBox\""));
    assert!(tree.contains("\"role\": \"Tab\""));
    assert!(tree.contains("\"role\": \"Button\""));
    assert!(tree.contains("\"label\": \"Disabled\""));
    assert!(tree.contains("\"label\": \"Third\""));
}

fn a11y_node(
    control: impl RenderOnce,
    expected_role: Role,
    window: &mut Window,
    cx: &mut App,
) -> accesskit::Node {
    let element = control.render(window, cx).into_element();
    assert_eq!(element.a11y_role(), Some(expected_role));
    let mut node = accesskit::Node::new(expected_role);
    element.write_a11y_info(&mut node);
    node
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

struct IconButtons {
    clicks: usize,
}

impl Render for IconButtons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_start()
            .children([true, false].map(|icon_only| {
                let button = Button::new(if icon_only { "square" } else { "wide" }, "Copy text");
                let button = if icon_only {
                    button.icon_only(IconName::Copy)
                } else {
                    button.icon(IconName::Copy).primary()
                };
                button.on_click(cx.listener(|this, _, _, cx| {
                    this.clicks += 1;
                    cx.notify();
                }))
            }))
    }
}

/// An icon-only button is square and has its label as tooltip. Both kinds run their listener.
#[gpui::test]
fn icon_buttons_are_square_without_a_label(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| IconButtons { clicks: 0 });
    let square = cx.debug_bounds("square").unwrap_or_default();
    let wide = cx.debug_bounds("wide").unwrap_or_default();
    assert!(
        (square.size.width - square.size.height).abs() <= px(1.),
        "{square:?}"
    );
    assert_eq!(square.size.height, wide.size.height);
    assert!(wide.size.width > square.size.width * 2.);
    cx.simulate_mouse_move(square.center(), None, Modifiers::default());
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tooltip-Copy text").is_some());
    for bounds in [wide, square] {
        cx.simulate_click(bounds.center(), Modifiers::default());
    }
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 2);
}
