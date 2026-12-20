//! [`ContextMenu`] opened from the keyboard, and the icons and check marks of menu items.

use gpui::{
    Bounds, Context, Entity, FocusHandle, IntoElement, Render, TestAppContext, VisualTestContext,
    Window, div, point, prelude::*, px, size,
};
use rubigo::{ContextMenu, IconName, MenuItem};

struct Harness {
    target: FocusHandle,
    outside: FocusHandle,
    pinned: bool,
    disabled: bool,
    actions: Vec<&'static str>,
}

impl Harness {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            target: cx.focus_handle().tab_stop(true),
            outside: cx.focus_handle().tab_stop(true),
            pinned: true,
            disabled: false,
            actions: Vec::new(),
        }
    }

    fn items(view: &Entity<Self>, pinned: bool) -> Vec<MenuItem> {
        let open = view.downgrade();
        let pin = view.downgrade();
        vec![
            MenuItem::action("Open", move |_, cx| {
                let _ = open.update(cx, |this, _| this.actions.push("open"));
            })
            .icon(IconName::FolderOpen),
            MenuItem::separator(),
            MenuItem::action("Pinned", move |_, cx| {
                let _ = pin.update(cx, |this, _| {
                    this.pinned = !this.pinned;
                    this.actions.push("pin");
                });
            })
            .checked(pinned),
            MenuItem::action("Delete", |_, _| {})
                .icon(IconName::Trash2)
                .danger(),
        ]
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let pinned = self.pinned;
        div()
            .w(px(240.))
            .h(px(200.))
            .child(
                ContextMenu::new(
                    "target-menu",
                    div()
                        .id("target")
                        .track_focus(&self.target)
                        .h(px(30.))
                        .child("Target"),
                    move |_, _| Self::items(&entity, pinned),
                )
                .disabled(self.disabled),
            )
            .child(
                div()
                    .id("outside")
                    .track_focus(&self.outside)
                    .h(px(30.))
                    .child("Outside"),
            )
    }
}

fn mount(cx: &mut TestAppContext) -> (Entity<Harness>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(Harness::new);
    let target = view.read_with(cx, |v, _| v.target.clone());
    cx.update(|window, cx| {
        window.activate_window();
        window.focus(&target, cx);
    });
    cx.run_until_parked();
    (view, cx)
}

fn actions(view: &Entity<Harness>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |v, _| v.actions.clone())
}

#[gpui::test]
fn shift_f10_opens_the_menu_of_the_focused_element_with_the_first_item_highlighted(
    cx: &mut TestAppContext,
) {
    let (view, cx) = mount(cx);
    cx.simulate_keystrokes("shift-f10 enter");
    assert_eq!(actions(&view, cx), ["open"]);

    // The focus comes back to the element, so the Menu key opens the menu again.
    let target = view.read_with(cx, |v, _| v.target.clone());
    assert!(cx.update(|window, _| target.is_focused(window)));
    cx.simulate_keystrokes("menu down enter");
    assert_eq!(actions(&view, cx), ["open", "pin"]);
    assert!(!view.read_with(cx, |v, _| v.pinned));

    // Escape closes the menu without an action and gives the focus back.
    cx.simulate_keystrokes("shift-f10 escape");
    assert_eq!(actions(&view, cx), ["open", "pin"]);
    assert!(cx.update(|window, _| target.is_focused(window)));
}

#[gpui::test]
fn the_menu_keys_do_nothing_outside_the_element_or_while_it_is_disabled(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    let outside = view.read_with(cx, |v, _| v.outside.clone());
    cx.update(|window, cx| window.focus(&outside, cx));
    cx.simulate_keystrokes("shift-f10 enter");
    assert_eq!(actions(&view, cx), Vec::<&str>::new());

    let target = view.read_with(cx, |v, _| v.target.clone());
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    cx.update(|window, cx| window.focus(&target, cx));
    cx.simulate_keystrokes("menu enter");
    assert_eq!(actions(&view, cx), Vec::<&str>::new());
}

#[gpui::test]
fn a_toggle_item_reports_its_check_state_to_assistive_technology(cx: &mut TestAppContext) {
    let (_, cx) = mount(cx);
    cx.simulate_accessibility_activation();
    cx.simulate_keystrokes("shift-f10");
    assert!(cx.refresh().is_ok());
    let tree = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default();
    assert!(tree.contains("\"role\": \"MenuItemCheckBox\""), "{tree}");
    assert!(tree.contains("\"toggled\": \"True\""), "{tree}");
    assert!(tree.contains("\"label\": \"Delete\""), "{tree}");
}

#[gpui::test]
fn on_keyboard_opens_at_the_given_anchor_bounds(cx: &mut TestAppContext) {
    struct ListHarness {
        focus: FocusHandle,
        picked: bool,
    }
    impl Render for ListHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let entity = cx.entity().downgrade();
            let anchor = Bounds::new(point(px(12.), px(64.)), size(px(180.), px(20.)));
            div().w(px(240.)).h(px(200.)).child(
                ContextMenu::new(
                    "list-menu",
                    div()
                        .id("list")
                        .track_focus(&self.focus)
                        .w(px(200.))
                        .h(px(150.)),
                    |_, _| Vec::new(),
                )
                .on_keyboard(move |_, _| {
                    let entity = entity.clone();
                    let items = vec![MenuItem::action("Select", move |_, cx| {
                        let _ = entity.update(cx, |this, _| this.picked = true);
                    })];
                    (Some(anchor), items)
                }),
            )
        }
    }

    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| ListHarness {
        focus: cx.focus_handle().tab_stop(true),
        picked: false,
    });
    let focus = view.read_with(cx, |v, _| v.focus.clone());
    cx.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("shift-f10");
    assert!(cx.refresh().is_ok());
    let popup = cx.debug_bounds("menu-popup");
    assert!(popup.is_some(), "Shift+F10 opens the popup");
    if let Some(popup) = popup {
        assert_eq!(popup.origin.x, px(12.));
        assert_eq!(popup.origin.y, px(84.));
    }
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.picked));
}
