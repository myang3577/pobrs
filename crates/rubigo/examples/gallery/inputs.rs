use gpui::{
    AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use rubigo::{Label, NumberField, NumberFieldEvent, Slider, SliderEvent, TextInput, Theme};

use super::view::{row, section};

/// Text inputs, number fields, and sliders in every state, with the last event of each kind.
pub(super) struct Inputs {
    texts: Vec<(&'static str, Entity<TextInput>)>,
    numbers: Vec<(&'static str, Entity<NumberField>)>,
    sliders: Vec<(&'static str, Entity<Slider>)>,
    last_text_event: SharedString,
    last_commit: SharedString,
    last_slide: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl Inputs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let texts = vec![
            (
                "Empty",
                cx.new(|cx| TextInput::new(window, cx).placeholder("Search")),
            ),
            ("Text", text_input("Selected text", window, cx, |_, _| {})),
            (
                "Long text",
                text_input(
                    "A long line scrolls when the caret moves past the edge",
                    window,
                    cx,
                    |_, _| {},
                ),
            ),
            (
                "Invalid",
                text_input("12x", window, cx, |input, cx| input.set_invalid(true, cx)),
            ),
            (
                "Read-only",
                cx.new(|cx| {
                    let mut input = TextInput::new(window, cx).read_only();
                    input.set_text("Copy only", cx);
                    input
                }),
            ),
            (
                "Disabled",
                text_input("Disabled", window, cx, |input, cx| {
                    input.set_disabled(true, cx);
                }),
            ),
        ];
        let numbers = vec![
            (
                "Integer 0 to 99",
                cx.new(|cx| {
                    NumberField::new(Some(20.), window, cx)
                        .integer()
                        .range(0., 99.)
                        .step_buttons()
                }),
            ),
            (
                "Decimal, step 0.5",
                cx.new(|cx| NumberField::new(Some(1.5), window, cx).step(0.5)),
            ),
            (
                "Clearable",
                cx.new(|cx| NumberField::new(None, window, cx).clearable()),
            ),
            (
                "Disabled",
                cx.new(|cx| {
                    let mut field = NumberField::new(Some(3.), window, cx).step_buttons();
                    field.set_disabled(true, cx);
                    field
                }),
            ),
        ];
        let sliders = sliders(cx);

        let subscriptions = subscribe(&texts, &numbers, &sliders, cx);

        Self {
            texts,
            numbers,
            sliders,
            last_text_event: "Type, then press Enter or Escape.".into(),
            last_commit: "Type a number and press Enter, or press Up or Down.".into(),
            last_slide: "Drag a slider, or focus it and press an arrow key.".into(),
            _subscriptions: subscriptions,
        }
    }
}

/// Shows the last event of each control.
fn subscribe(
    texts: &[(&'static str, Entity<TextInput>)],
    numbers: &[(&'static str, Entity<NumberField>)],
    sliders: &[(&'static str, Entity<Slider>)],
    cx: &mut Context<Inputs>,
) -> Vec<Subscription> {
    let mut subscriptions = Vec::new();
    for (name, input) in texts {
        let name = *name;
        subscriptions.push(cx.subscribe(input, move |this, input, event, cx| {
            let text = input.read(cx).text();
            this.last_text_event = format!("{name}: {event:?} \"{text}\"").into();
            cx.notify();
        }));
    }
    for (name, field) in numbers {
        let name = *name;
        subscriptions.push(cx.subscribe(field, move |this, _, event, cx| {
            let NumberFieldEvent::Commit(value) = event;
            this.last_commit = format!("{name}: {value:?}").into();
            cx.notify();
        }));
    }
    for (name, slider) in sliders {
        let name = *name;
        subscriptions.push(cx.subscribe(slider, move |this, _, event, cx| {
            this.last_slide = match event {
                SliderEvent::Change(value) => format!("{name}: change {value}"),
                SliderEvent::Release(value) => format!("{name}: release {value}"),
            }
            .into();
            cx.notify();
        }));
    }
    subscriptions
}

/// Sliders of an integer and a fraction range, and a disabled slider.
fn sliders(cx: &mut Context<Inputs>) -> Vec<(&'static str, Entity<Slider>)> {
    vec![
        (
            "Integer 0 to 10",
            cx.new(|cx| Slider::new("slider-integer", 0., 10., 1., 4., cx)),
        ),
        (
            "Fraction, step 0.001",
            cx.new(|cx| Slider::new("slider-fraction", 0., 1., 0.001, 0.25, cx)),
        ),
        (
            "Disabled",
            cx.new(|cx| {
                let mut slider = Slider::new("slider-disabled", 0., 100., 1., 60., cx);
                slider.set_disabled(true, cx);
                slider
            }),
        ),
    ]
}

/// Create an input with `text` and apply `state` to it.
fn text_input(
    text: &'static str,
    window: &mut Window,
    cx: &mut Context<Inputs>,
    state: impl FnOnce(&mut TextInput, &mut Context<TextInput>) + 'static,
) -> Entity<TextInput> {
    cx.new(|cx| {
        let mut input = TextInput::new(window, cx);
        input.set_text(text, cx);
        state(&mut input, cx);
        input
    })
}

impl Render for Inputs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(Theme::get(cx).space.xl)
            .child(
                section("Text inputs", cx)
                    .child(grid(&self.texts, cx))
                    .child(Label::new(self.last_text_event.clone()).muted()),
            )
            .child(
                section("Number fields", cx)
                    .child(grid(&self.numbers, cx))
                    .child(Label::new(self.last_commit.clone()).muted()),
            )
            .child(
                section("Sliders", cx)
                    .child(grid(&self.sliders, cx))
                    .child(Label::new(self.last_slide.clone()).muted()),
            )
    }
}

/// Labeled fields of 200 px, three in a row.
fn grid<V: 'static>(fields: &[(&'static str, Entity<V>)], cx: &Context<Inputs>) -> Div
where
    Entity<V>: IntoElement,
{
    row(cx)
        .flex_wrap()
        .children(fields.iter().map(|(name, field)| {
            div()
                .flex()
                .flex_col()
                .w(px(200.))
                .gap(Theme::get(cx).space.xs)
                .child(Label::new(*name).muted())
                .child(field.clone())
        }))
}
