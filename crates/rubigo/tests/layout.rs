//! Control sizes that must match the Hairline layout.

use gpui::{
    AppContext, Context, Entity, IntoElement, Pixels, Render, TestAppContext, VisualTestContext,
    Window, div, prelude::*, px,
};
use rubigo::{Button, Checkbox, Menu, Select, SelectEntry, Tab, Tabs, TextInput};

struct Controls {
    input: Entity<TextInput>,
    select: Entity<Select>,
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let measured = |name: &'static str, control: gpui::AnyElement| {
            div()
                .flex()
                .w(px(200.))
                .debug_selector(move || name.to_owned())
                .child(control)
        };
        div()
            .flex()
            .flex_col()
            .child(measured(
                "button",
                Button::new("button", "Button").into_any_element(),
            ))
            .child(measured(
                "tabs",
                Tabs::new("tabs")
                    .child(Tab::new("tab", "Tab"))
                    .into_any_element(),
            ))
            .child(measured(
                "checkbox",
                Checkbox::new("checkbox", "Check box", false).into_any_element(),
            ))
            .child(measured("input", self.input.clone().into_any_element()))
            .child(measured("select", self.select.clone().into_any_element()))
            .child(measured(
                "menu",
                Menu::new("menu", "Menu", |_, _| Vec::new()).into_any_element(),
            ))
    }
}

fn height(selector: &'static str, cx: &mut VisualTestContext) -> Pixels {
    cx.debug_bounds(selector)
        .map_or(px(0.), |bounds| bounds.size.height)
}

/// Every control uses the line height of Geist, as `line-height: normal` does in CSS: a 14 px
/// line is 18.2 px high. The padding of each control comes on top. Layout rounds the edges to
/// whole pixels.
#[gpui::test]
fn controls_use_the_theme_line_height(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|window, cx| Controls {
        input: cx.new(|cx| TextInput::new(window, cx)),
        select: cx.new(|cx| {
            Select::new("select", vec![SelectEntry::option("Option")], cx).selected(Some(0))
        }),
    });
    cx.run_until_parked();

    let expected = [
        ("button", 18.2 + 2. * 4.8),
        ("tabs", 18.2 + 2. * 7.2),
        ("checkbox", 18.2),
        ("input", 18.2 + 2. * 4.),
        ("select", 18.2 + 2. * 4.),
        ("menu", 18.2 + 2. * 4.8),
    ];
    for (selector, expected) in expected {
        let height = f32::from(height(selector, cx));
        assert!(
            (height - expected).abs() < 1.,
            "{selector}: height {height}, expected {expected}"
        );
    }
}
