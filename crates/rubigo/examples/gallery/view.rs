use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, Render, ScrollHandle, Subscription, Window,
    div, prelude::*, px,
};
use rubigo::{
    Button, Checkbox, Chip, FocusNext, FocusPrevious, Icon, IconName, Label, Panel, Scrollbar,
    SectionHeader, Tab, Tabs, Theme, ToastStack, Toasts, Tooltip, scroll_x, scroll_y,
};

use super::inputs::Inputs;
use super::overlays::Overlays;
use super::text_areas::TextAreas;

pub(super) struct Gallery {
    checked: bool,
    selected: usize,
    actions: u32,
    inputs: Entity<Inputs>,
    text_areas: Entity<TextAreas>,
    overlays: Entity<Overlays>,
    page_scroll: ScrollHandle,
    rows_scroll: ScrollHandle,
    cols_scroll: ScrollHandle,
    _toasts: Subscription,
}

impl Gallery {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            checked: false,
            selected: 0,
            actions: 0,
            inputs: cx.new(|cx| Inputs::new(window, cx)),
            text_areas: cx.new(|cx| TextAreas::new(window, cx)),
            overlays: cx.new(|cx| Overlays::new(window, cx)),
            page_scroll: ScrollHandle::new(),
            rows_scroll: ScrollHandle::new(),
            cols_scroll: ScrollHandle::new(),
            _toasts: cx.observe_global::<Toasts>(|_, cx| cx.notify()),
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let padding = theme.space.xl;
        let background = theme.colors.background;

        div()
            .relative()
            .flex()
            .size_full()
            .bg(background)
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(
                scroll_y("gallery", &self.page_scroll, cx)
                    .flex_1()
                    .h_full()
                    .border_0()
                    .bg(background)
                    .p(padding)
                    .gap(padding)
                    .child(
                        Label::new(
                            "Hover or press a control. Tab moves focus, and Enter or Space activates it.",
                        )
                        .muted(),
                    )
                    .child(self.buttons(cx))
                    .child(Self::panel(cx))
                    .child(self.checkboxes(cx))
                    .child(self.tabs(cx))
                    .child(self.inputs.clone())
                    .child(self.text_areas.clone())
                    .child(self.overlays.clone())
                    .child(Self::text_and_tooltip(cx))
                    .child(Self::icons(cx))
                    .child(self.scroll_examples(cx)),
            )
            .child(Scrollbar::vertical("gallery-scrollbar", &self.page_scroll))
            .child(ToastStack::new("gallery-toasts").w(px(312.)))
    }
}

impl Gallery {
    fn buttons(&self, cx: &Context<Self>) -> Div {
        section("Buttons", cx).child(
            row(cx)
                .child(
                    Button::new("run", "Run")
                        .tooltip("Count one action")
                        .on_click(cx.listener(Self::count_action)),
                )
                .child(
                    Button::new("primary", "Primary")
                        .primary()
                        .on_click(cx.listener(Self::count_action)),
                )
                .child(
                    Button::new("icon", "Copy")
                        .icon(IconName::Copy)
                        .on_click(cx.listener(Self::count_action)),
                )
                .child(
                    Button::new("icon-only", "Undo")
                        .icon_only(IconName::Undo2)
                        .on_click(cx.listener(Self::count_action)),
                )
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

    fn panel(cx: &App) -> Div {
        let accent = Theme::get(cx).colors.accent;
        section("Panel", cx).child(
            Panel::new("Main skill")
                .icon(IconName::Gem, accent)
                .action(Button::new("edit", "Edit").icon(IconName::Pencil))
                .child(
                    row(cx)
                        .child(Chip::new("Mirage Archer").icon(IconName::Gem))
                        .child(Chip::new("Inspiration")),
                ),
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
                .child(Checkbox::new("label-first", "Label first", self.checked).label_before())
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

    fn icons(cx: &App) -> Div {
        let theme = Theme::get(cx);
        section("Icons", cx).child(row(cx).flex_wrap().gap(theme.space.lg).children(
            IconName::ALL.iter().map(|&name| {
                div()
                    .flex()
                    .items_center()
                    .gap(theme.space.sm)
                    .child(Icon::new(name).size(px(16.)))
                    .child(Label::new(name.lucide_name()).muted())
            }),
        ))
    }

    fn scroll_examples(&self, cx: &App) -> Div {
        let theme = Theme::get(cx);
        let space = theme.space;
        section("Scrolling", cx).child(
            row(cx)
                .child(
                    div()
                        .flex()
                        .w(px(180.))
                        .h(px(76.))
                        .border(theme.border.width)
                        .border_color(theme.colors.hairline)
                        .child(
                            scroll_y("rows", &self.rows_scroll, cx)
                                .flex_1()
                                .h_full()
                                .border_0()
                                .p(space.md)
                                .gap(space.xs)
                                .children(
                                    ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]
                                        .map(|name| Label::new(name).flex_none()),
                                ),
                        )
                        .child(Scrollbar::vertical("rows-scrollbar", &self.rows_scroll)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(280.))
                        .h(px(76.))
                        .border(theme.border.width)
                        .border_color(theme.colors.hairline)
                        .child(
                            scroll_x("columns", &self.cols_scroll, cx)
                                .flex_1()
                                .w_full()
                                .border_0()
                                .p(space.md)
                                .gap(space.xl)
                                .items_center()
                                .children(
                                    [
                                        "Monday",
                                        "Tuesday",
                                        "Wednesday",
                                        "Thursday",
                                        "Friday",
                                        "Saturday",
                                    ]
                                    .map(|name| Label::new(name).flex_none()),
                                ),
                        )
                        .child(Scrollbar::horizontal("cols-scrollbar", &self.cols_scroll)),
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
