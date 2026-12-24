//! The layout of the Gear page: the equipment and the item lists at the left, and the selected
//! item with its upgrades, or the open item, at the right. A narrow page is one column.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Hsla, IntoElement, ParentElement, ScrollHandle, SharedString,
    Styled, Window, div, prelude::*, px, rgb,
};
use rubigo::{ScrollArea, ScrollAxes, Scrollbar, Tab, Theme};

use super::ItemsTab;
use crate::widgets::breakdown::bounds_probe;

/// Padding of the page.
const PADDING: f32 = 16.;
/// Gap between the panels.
const GAP: f32 = 14.;
/// Page width from which the picture of the equipment has large cells.
const WIDE_FROM: f32 = 960.;
/// Page width below which the page is one column.
const STACKED_BELOW: f32 = 720.;
/// Width of the left column.
const LEFT_WIDTH: f32 = 400.;
/// Width of the left column of a compact page.
const COMPACT_LEFT_WIDTH: f32 = 322.;
/// Width of the rail and the stats list beside the page, for the first frame.
const SHELL_WIDTH: f32 = 420.;

/// The width class of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PageWidth {
    /// One column.
    Stacked,
    /// 2 columns with a small picture of the equipment.
    Compact,
    /// 2 columns.
    Wide,
}

impl PageWidth {
    fn of(width: f32) -> Self {
        if width < STACKED_BELOW {
            Self::Stacked
        } else if width < WIDE_FROM {
            Self::Compact
        } else {
            Self::Wide
        }
    }
}

/// The scroll positions and the measured width of the page.
#[derive(Default)]
pub(super) struct PageState {
    width: Rc<Cell<Option<f32>>>,
    scroll: ScrollHandle,
}

impl PageState {
    fn width_class(&self, window: &Window) -> PageWidth {
        let width = self
            .width
            .get()
            .unwrap_or_else(|| f32::from(window.viewport_size().width) - SHELL_WIDTH);
        PageWidth::of(width)
    }
}

/// The color of the Gear page.
pub(super) fn gear_hue() -> Hsla {
    rgb(0x00f0_a35e).into()
}

/// The frame of buttons of which one is selected.
pub(super) fn segments(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(2.))
        .rounded(theme.border.radius)
        .border_1()
        .border_color(theme.colors.hairline)
        .bg(theme.colors.background)
}

/// One button of [`segments`].
pub(super) fn segment(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool,
    cx: &App,
) -> Tab {
    let theme = Theme::get(cx);
    Tab::new(id.into(), label)
        .selected(selected)
        .px(px(9.))
        .py(px(3.))
        .rounded(theme.border.radius)
        .shadow(Vec::new())
        .when(selected, |tab| tab.bg(theme.colors.raised))
}

impl ItemsTab {
    /// The panels of the left column.
    fn render_left(
        &mut self,
        width: PageWidth,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> [AnyElement; 3] {
        [
            self.render_equipment(width, window, cx).into_any_element(),
            self.render_pool(window, cx),
            self.render_shared(window, cx),
        ]
    }

    /// The page as 2 columns. The left one scrolls, and the right one has the page height.
    fn render_columns(&mut self, width: PageWidth, window: &Window, cx: &mut Context<Self>) -> Div {
        let left_width = match width {
            PageWidth::Compact => COMPACT_LEFT_WIDTH,
            PageWidth::Stacked | PageWidth::Wide => LEFT_WIDTH,
        };
        let left = self.render_left(width, window, cx);
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .h_full()
                    .child(
                        div()
                            .scroll_area("items-scroll", ScrollAxes::Vertical, &self.page.scroll)
                            .debug_selector(|| "items-scroll".to_owned())
                            .h_full()
                            .w(px(PADDING + left_width + GAP))
                            .py(px(PADDING))
                            .pl(px(PADDING))
                            .pr(px(GAP))
                            .flex()
                            .flex_col()
                            .gap(px(GAP))
                            .children(left),
                    )
                    .child(
                        Scrollbar::vertical("items-scroll-y", &self.page.scroll)
                            .overlay()
                            .auto_hide(),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .py(px(PADDING))
                    .pr(px(PADDING))
                    .child(self.render_detail(width, cx)),
            )
    }

    /// The page as one column. An open item takes the whole page, so that its buttons stay in
    /// reach.
    fn render_stack(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let width = PageWidth::Stacked;
        let detail = self.render_detail(width, cx);
        if self.is_editing(cx) {
            // The lists are not drawn, so no event tells that the pointer left them.
            self.clear_hover(cx);
            return div().size_full().p(px(PADDING)).child(detail);
        }
        let left = self.render_left(width, window, cx);
        let page_height = f32::from(self.page.scroll.bounds().size.height);
        let detail_height = (page_height - 2. * PADDING).max(420.);
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .scroll_area("items-scroll", ScrollAxes::Vertical, &self.page.scroll)
                    .debug_selector(|| "items-scroll".to_owned())
                    .size_full()
                    .p(px(PADDING))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .children(left)
                    .child(div().flex_none().h(px(detail_height)).child(detail)),
            )
            .child(
                Scrollbar::vertical("items-scroll-y", &self.page.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    pub(super) fn render_layout(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.sync_hover_lock(window, cx);
        let width = self.page.width_class(window);
        let content = match width {
            PageWidth::Stacked => self.render_stack(window, cx),
            PageWidth::Compact | PageWidth::Wide => self.render_columns(width, window, cx),
        };
        let measured = Rc::clone(&self.page.width);
        let tab = cx.entity_id();
        let theme = Theme::get(cx);
        div()
            .id("items-tab")
            .debug_selector(|| "items-tab".to_owned())
            .key_context("ItemsPanel")
            .track_focus(&self.focus_handle)
            .relative()
            .flex_1()
            .size_full()
            .min_h_0()
            .bg(theme.colors.background)
            .text_size(theme.text.size)
            .line_height(gpui::relative(theme.text.line_height))
            .child(bounds_probe(move |bounds, cx| {
                let page = f32::from(bounds.size.width);
                measured.set(Some(page));
                if PageWidth::of(page) != width {
                    // The window ignores a redraw request while it draws.
                    cx.defer(move |cx| cx.notify(tab));
                }
            }))
            .child(content)
            .children(self.render_locked_hover_card(window, cx))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::PageWidth;

    #[test]
    fn the_page_width_picks_the_columns() {
        assert_eq!(PageWidth::of(600.), PageWidth::Stacked);
        assert_eq!(PageWidth::of(860.), PageWidth::Compact);
        assert_eq!(PageWidth::of(1020.), PageWidth::Wide);
    }
}
