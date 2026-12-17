use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, Render, Window, div, prelude::*, px,
};
use rubigo::{
    Button, Checkbox, FocusNext, FocusPrevious, Label, SectionHeader, Tab, Tabs, Theme, Tooltip,
    scroll_x, scroll_y,
};

use super::inputs::Inputs;

pub(super) struct Gallery {
    checked: bool,
    selected: usize,
    actions: u32,
    inputs: Entity<Inputs>,
}

impl Gallery {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            checked: false,
            selected: 0,
            actions: 0,
            inputs: cx.new(|cx| Inputs::new(window, cx)),
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let padding = theme.space.xl;
        let background = theme.colors.background;

        scroll_y("gallery", cx)
            .size_full()
            .border_0()
            .bg(background)
            .p(padding)
            .gap(padding)
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(
                Label::new(
                    "Hover or press a control. Tab moves focus, and Enter or Space activates it.",
                )
                .muted(),
            )
            .child(self.buttons(cx))
            .child(self.checkboxes(cx))
            .child(self.tabs(cx))
            .child(self.inputs.clone())
            .child(Self::text_and_tooltip(cx))
            .child(Self::scroll_examples(cx))
    }
}

impl Gallery {
    fn buttons(&self, cx: &Context<Self>) -> Div {
        section("Buttons", cx).child(
            row(cx)
                .child(Button::new("run", "Run").on_click(cx.listener(Self::count_action)))
                .child(
                    Button::new("compact", "Compact")
                        .compact()
                        .on_click(cx.listener(Self::count_action)),
                )
                .child(
                    Button::new("delete", "Delete")
                        .danger()
                        .on_click(cx.listener(Self::count_action)),
                )
                .child(Button::new("disabled", "Disabled").disabled(true))
                .child(Label::new(format!("Actions: {}", self.actions)).muted()),
        )
    }

    fn count_action(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.actions += 1;
        cx.notify();
    }

    fn checkboxes(&self, cx: &Context<Self>) -> Div {
        section("Check boxes", cx).child(
            row(cx)
                .child(
                    Checkbox::new("details", "Show details", self.checked).on_change(cx.listener(
                        |this, checked, _, cx| {
                            this.checked = *checked;
                            cx.notify();
                        },
                    )),
                )
                .child(
                    Checkbox::new("alerts", "Show alerts", !self.checked).on_change(cx.listener(
                        |this, checked, _, cx| {
                            this.checked = !checked;
                            cx.notify();
                        },
                    )),
                )
                .child(Checkbox::new("off", "Disabled", false).disabled(true))
                .child(Checkbox::new("on", "Disabled checked", true).disabled(true)),
        )
    }

    fn tabs(&self, cx: &Context<Self>) -> Div {
        section("Tabs", cx)
            .child(
                Tabs::new("views")
                    .children(["Overview", "Activity"].into_iter().enumerate().map(
                        |(index, name)| {
                            Tab::new(("view", index), name)
                                .px(Theme::get(cx).space.xl)
                                .selected(self.selected == index)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected = index;
                                    cx.notify();
                                }))
                        },
                    ))
                    .child(
                        Tab::new("history", "History")
                            .px(Theme::get(cx).space.xl)
                            .disabled(true),
                    ),
            )
            .child(Label::new(["Overview selected", "Activity selected"][self.selected]).muted())
    }

    fn text_and_tooltip(cx: &App) -> Div {
        section("Text and tooltip", cx)
            .child(
                row(cx)
                    .child(Label::new("Body text"))
                    .child(Label::new("Secondary text").muted())
                    .child(Label::new("42.75 ms").mono()),
            )
            .child(
                div()
                    .id("shortcut")
                    .self_start()
                    .tooltip(|_, cx| cx.new(|_| ShortcutTooltip).into())
                    .child(Label::new("Hover for a keyboard shortcut").muted()),
            )
    }

    fn scroll_examples(cx: &App) -> Div {
        let space = Theme::get(cx).space;
        section("Scrolling", cx).child(
            row(cx)
                .child(
                    scroll_y("rows", cx)
                        .w(px(160.))
                        .h(px(66.))
                        .p(space.md)
                        .gap(space.xs)
                        .children(
                            ["Alpha", "Bravo", "Charlie", "Delta", "Echo"]
                                .map(|name| Label::new(name).flex_none()),
                        ),
                )
                .child(
                    scroll_x("columns", cx)
                        .w(px(275.))
                        .h(px(66.))
                        .p(space.md)
                        .gap(space.xl)
                        .items_center()
                        .children(
                            ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"]
                                .map(|name| Label::new(name).flex_none()),
                        ),
                ),
        )
    }
}

struct ShortcutTooltip;

impl Render for ShortcutTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tooltip::new().child("Press Space to activate a focused control.")
    }
}

pub(super) fn section(title: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(Theme::get(cx).space.xs)
        .child(SectionHeader::new(title.to_owned()))
}

pub(super) fn row(cx: &App) -> Div {
    div().flex().items_center().gap(Theme::get(cx).space.xl)
}
