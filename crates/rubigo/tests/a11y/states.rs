//! Accessible names and states of buttons, tabs, and list rows.

use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*};
use rubigo::{Button, Tab, Tabs};

struct Controls;

impl Render for Controls {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Button::new("note", "~")
                    .aria_label("Edit the slot note")
                    .pressed(true)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Tabs::new("sets")
                    .child(
                        Tab::new("set-1", "I")
                            .aria_label("Weapon set 1")
                            .selected(true),
                    )
                    .child(Tab::new("set-2", "II").aria_label("Weapon set 2")),
            )
    }
}

#[gpui::test]
fn symbol_controls_have_names_and_states(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|_, _| Controls);
    cx.simulate_accessibility_activation();
    assert!(cx.refresh().is_ok());
    let tree = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default();
    for expected in [
        "\"label\": \"Edit the slot note\"",
        "\"label\": \"Weapon set 1\"",
        "\"label\": \"Weapon set 2\"",
    ] {
        assert!(tree.contains(expected), "{expected} in {tree}");
    }
    assert!(!tree.contains("\"label\": \"~\""), "{tree}");
    assert!(
        tree.contains("\"toggled\""),
        "the note button is pressed: {tree}"
    );
    assert!(tree.contains("\"selected\": true"), "{tree}");
}
