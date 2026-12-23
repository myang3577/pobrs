//! Control sizes that must match the Hairline layout.

use gpui::{
    AppContext, Context, Entity, IntoElement, Pixels, Render, TestAppContext, VisualTestContext,
    Window, div, prelude::*, px,
};
use rubigo::{
    Button, Checkbox, Menu, NumberField, OptionIcon, Select, SelectEntry, SelectOption, Tab, Tabs,
    TextInput,
};

struct Controls {
    input: Entity<TextInput>,
    select: Entity<Select>,
    compact_input: Entity<TextInput>,
    compact_number: Entity<NumberField>,
    compact_select: Entity<Select>,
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
                "compact-input",
                self.compact_input.clone().into_any_element(),
            ))
            .child(measured(
                "compact-number",
                self.compact_number.clone().into_any_element(),
            ))
            .child(measured(
                "compact-select",
                self.compact_select.clone().into_any_element(),
            ))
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
        compact_input: cx.new(|cx| TextInput::new(window, cx).compact()),
        compact_number: cx.new(|cx| NumberField::new(Some(100.), window, cx).compact(cx)),
        compact_select: cx.new(|cx| {
            Select::new("compact-select", vec![SelectEntry::option("Option")], cx)
                .selected(Some(0))
                .compact()
        }),
    });
    cx.run_until_parked();

    let expected = [
        ("button", 18.2 + 2. * 4.8),
        ("tabs", 18.2 + 2. * 7.2),
        ("checkbox", 18.2),
        ("input", 18.2 + 2. * 4.),
        ("select", 18.2 + 2. * 4.),
        ("compact-input", 13. * 1.3 + 2. * 2.4),
        ("compact-number", 13. * 1.3 + 2. * 2.4),
        ("compact-select", 13. * 1.3 + 2. * 2.4),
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

struct FitSelects {
    selects: Vec<(&'static str, Entity<Select>)>,
}

impl Render for FitSelects {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .children(self.selects.iter().map(|(name, select)| {
                let name = *name;
                div()
                    .flex()
                    .debug_selector(move || name.to_owned())
                    .child(select.clone())
            }))
    }
}

fn width(selector: &'static str, cx: &mut VisualTestContext) -> f32 {
    cx.debug_bounds(selector)
        .map_or(0., |bounds| f32::from(bounds.size.width))
}

/// A select that fits its widest option is as wide as a select that shows that option, whatever
/// option it shows, up to its maximum width.
#[gpui::test]
fn a_select_that_fits_its_widest_option_keeps_that_width(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let entries = || {
        vec![
            SelectEntry::option("A"),
            SelectEntry::option("A much longer option"),
        ]
    };
    let (_, cx) = cx.add_window_view(|_, cx| {
        let with_icon = cx.new(|cx| {
            let mut option = SelectOption::new("A much longer option");
            option.icon = Some(OptionIcon::Asset("icon.webp".into()));
            let entries = vec![SelectEntry::option("A"), SelectEntry::Option(option)];
            Select::new("icon", entries, cx)
                .selected(Some(0))
                .fit_widest_option(px(400.))
        });
        let mut select = |name: &'static str, selected: usize, fit: Option<f32>| {
            let select = cx.new(|cx| {
                let select = Select::new(name, entries(), cx).selected(Some(selected));
                match fit {
                    Some(max) => select.fit_widest_option(px(max)),
                    None => select,
                }
            });
            (name, select)
        };
        FitSelects {
            selects: vec![
                select("short", 0, None),
                select("long", 1, None),
                select("fit", 0, Some(400.)),
                select("capped", 0, Some(60.)),
                ("icon", with_icon),
            ],
        }
    });
    cx.run_until_parked();

    let (short, long) = (width("short", cx), width("long", cx));
    assert!(long > short + 50., "long {long}, short {short}");
    let fit = width("fit", cx);
    assert!((fit - long).abs() < 1., "fit {fit}, long {long}");
    let icon = width("icon", cx);
    assert!(icon > fit + 18., "icon {icon}, fit {fit}");
    let capped = width("capped", cx);
    assert!((capped - 60.).abs() < 1., "capped {capped}");
}
