//! The layout of the page: the builds beside the view, or above it where the page is narrow, and
//! the control that chooses the view.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, Pixels, Render, SharedString,
    Window, canvas, div, prelude::*, px, relative,
};
use rubigo::{Button, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::{CompareSubView, CompareTab, ComparedBuilds};
use crate::widgets::form::view_switch::view_switch;
use crate::widgets::{colors, form};

/// Page width from which the builds stand beside the view: a section of the Config view fits.
const SIDE_BY_SIDE_WIDTH: f32 = 850.;
/// Part of the page width of the builds beside the view, with its lowest and greatest width.
const BUILDS_PART: f32 = 0.28;
const BUILDS_MIN_WIDTH: f32 = 230.;
const BUILDS_MAX_WIDTH: f32 = 290.;
/// Greatest part of the page height that the builds above the view use.
const BUILDS_MAX_PART: f32 = 0.42;
const PAGE_PADDING: f32 = 16.;
const GAP: f32 = 14.;

/// The name of a build above its part of a view.
pub(super) fn build_name(name: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(name.into())
}

/// The names of the active build and of the shown build above two columns.
pub(super) fn build_names(model: &ComparedBuilds, cx: &App) -> [Div; 2] {
    [
        build_name(model.primary_label(cx), colors::compare_added()),
        build_name(
            model.active_label().unwrap_or_default().to_owned(),
            Theme::get(cx).colors.accent,
        ),
    ]
}

impl CompareTab {
    fn is_side_by_side(&self) -> bool {
        self.page_width >= px(SIDE_BY_SIDE_WIDTH)
    }

    /// An empty element that measures the width of the page.
    fn measure(&self, cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.weak_entity();
        let previous = self.page_width;
        canvas(
            move |bounds, window, cx| {
                let width: Pixels = bounds.size.width;
                if width != previous {
                    window.defer(cx, move |_, cx| {
                        let _ = tab.update(cx, |tab, cx| {
                            tab.page_width = width;
                            cx.notify();
                        });
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn render_view_switch(&self, cx: &Context<Self>) -> Div {
        let buttons = CompareSubView::ALL.into_iter().map(|view| {
            let button = Button::new(view.id(), view.label())
                .icon(view.icon())
                .on_click(cx.listener(move |tab, _, _, cx| tab.show(view, cx)));
            (button, self.shown == view)
        });
        view_switch(buttons, cx)
    }

    /// The builds and the setup of the shown build, which scroll where they are too high.
    fn render_side(&self, shows: bool, cx: &Context<Self>) -> Div {
        let side_by_side = self.is_side_by_side();
        let content = div()
            .scroll_area("compare-side", ScrollAxes::Vertical, &self.side_scroll)
            .flex()
            .flex_col()
            .gap(px(GAP))
            .w_full()
            .max_h_full()
            .child(self.render_builds(cx))
            .when(shows, |side| side.child(self.bars.render(cx)));
        div()
            .debug_selector(|| "compare-side".to_owned())
            .relative()
            .flex()
            .flex_none()
            .map(|side| {
                if side_by_side {
                    let width = self.page_width * BUILDS_PART;
                    side.w(width.clamp(px(BUILDS_MIN_WIDTH), px(BUILDS_MAX_WIDTH)))
                        .h_full()
                } else {
                    side.w_full().max_h(relative(BUILDS_MAX_PART))
                }
            })
            .child(content)
            .child(
                Scrollbar::vertical("compare-side-scrollbar", &self.side_scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    /// The text in place of a view while no compared build shows.
    fn empty_text(&self, has_build: bool, cx: &App) -> &'static str {
        let model = self.model.read(cx);
        if !has_build {
            "Open a build to compare it with another build."
        } else if model.is_busy() || model.pin(cx).is_some() {
            "Calculating the build to compare with…"
        } else {
            "Add a build to compare your build with it."
        }
    }

    fn render_main(&self, shows: bool, has_build: bool, cx: &Context<Self>) -> Div {
        let error = self.model.read(cx).error().map(str::to_owned);
        let has_error = error.is_some();
        div()
            .debug_selector(|| "compare-main".to_owned())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(px(12.))
            .when_some(error, |main, error| main.child(form::error_banner(error)))
            .when(shows, |main| {
                main.child(div().flex().flex_none().child(self.render_view_switch(cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .child(self.render_view()),
                    )
            })
            .when(!shows && !has_error, |main| {
                main.child(form::muted(self.empty_text(has_build, cx), cx))
            })
    }

    fn render_view(&self) -> AnyElement {
        match self.shown {
            CompareSubView::Summary => self.summary.clone().into_any_element(),
            CompareSubView::Tree => self.tree.clone().into_any_element(),
            CompareSubView::Skills => self.skills.clone().into_any_element(),
            CompareSubView::Items => self.items.clone().into_any_element(),
            CompareSubView::Calcs => self.calcs.clone().into_any_element(),
            CompareSubView::Config => self.config.clone().into_any_element(),
            CompareSubView::Power => self.power.clone().into_any_element(),
        }
    }
}

impl Render for CompareTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let has_build = self.session.read(cx).build().is_some();
        let shows = has_build && self.model.read(cx).compared().is_some();
        div()
            .id("compare-tab")
            .relative()
            .flex()
            .when(!self.is_side_by_side(), Styled::flex_col)
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .p(px(PAGE_PADDING))
            .gap(px(GAP))
            .text_color(theme.colors.text)
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .child(self.measure(cx))
            .child(self.render_side(shows, cx))
            .child(self.render_main(shows, has_build, cx))
    }
}
