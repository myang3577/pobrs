//! The layout of the Gear page: the slots and the shared items at the left, and the selected item
//! with the items that can replace it, or the open item, at the right. A narrow page is one
//! column.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Hsla, IntoElement, ParentElement, ScrollHandle, Styled, Window,
    div, prelude::*, px, rgb,
};
use rubigo::{ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::ItemsTab;
use super::equipment::grid_width;
use crate::rail;
use crate::sidebar::SIDEBAR_WIDTH_PX;
use crate::widgets::breakdown::bounds_probe;

/// Padding of the page.
const PADDING: f32 = 16.;
/// Gap between the panels.
const GAP: f32 = 14.;
/// The padding and the borders at the 2 sides of a panel.
const PANEL_INSET: f32 = 28.;
/// Page width below which the page is one column.
const STACKED_BELOW: f32 = 800.;
/// Page width from which the slots have large cells.
const LARGE_CELLS_FROM: f32 = 900.;
/// Side of a large cell.
const LARGE_CELL: f32 = 46.;
/// Side of a small cell.
const SMALL_CELL: f32 = 40.;
/// Width of the list of items below which its columns are narrow.
const COMPACT_LIST_BELOW: f32 = 560.;

/// The measures that the width of the page sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PageLayout {
    /// Whether the page is one column.
    stacked: bool,
    /// Side of a cell of the slots.
    pub(super) cell: f32,
    /// Whether the list of items has little width.
    pub(super) compact_list: bool,
}

impl PageLayout {
    fn of(width: f32) -> Self {
        let stacked = width < STACKED_BELOW;
        let cell = if stacked || width >= LARGE_CELLS_FROM {
            LARGE_CELL
        } else {
            SMALL_CELL
        };
        let left = if stacked { 0. } else { left_width(cell) + GAP };
        Self {
            stacked,
            cell,
            compact_list: width - 2. * PADDING - left - PANEL_INSET < COMPACT_LIST_BELOW,
        }
    }
}

/// Width of the left column with cells of `cell`.
fn left_width(cell: f32) -> f32 {
    grid_width(cell) + PANEL_INSET
}

/// The scroll positions and the measured width of the page.
#[derive(Default)]
pub(super) struct PageState {
    width: Rc<Cell<Option<f32>>>,
    scroll: ScrollHandle,
}

impl PageState {
    fn layout(&self, window: &Window, cx: &App) -> PageLayout {
        // The first frame has no measured width.
        let width = self.width.get().unwrap_or_else(|| {
            f32::from(window.viewport_size().width - rail::width(cx)) - SIDEBAR_WIDTH_PX
        });
        PageLayout::of(width)
    }

    /// Scrolls the one-column page to the selected item and the list, which are its last panel.
    pub(super) fn scroll_to_detail(&self, window: &Window, cx: &App) {
        if self.layout(window, cx).stacked {
            self.scroll.scroll_to_bottom();
        }
    }
}

/// The color of the Gear page.
pub(super) fn gear_hue() -> Hsla {
    rgb(0x00f0_a35e).into()
}

impl ItemsTab {
    /// The panels of the left column.
    fn render_left(
        &mut self,
        layout: PageLayout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let gear = self.render_equipment(layout.cell, window, cx);
        std::iter::once(gear.into_any_element())
            .chain(self.render_shared(window, cx))
            .collect()
    }

    /// The page as 2 columns. The left one scrolls, and the right one has the page height.
    fn render_columns(
        &mut self,
        layout: PageLayout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let left = self.render_left(layout, window, cx);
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
                            .w(px(PADDING + left_width(layout.cell) + GAP))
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
                    .child(self.render_detail(layout, cx)),
            )
    }

    /// The page as one column. An open item takes the whole page, so that its buttons stay in
    /// reach.
    fn render_stack(&mut self, layout: PageLayout, window: &Window, cx: &mut Context<Self>) -> Div {
        let detail = self.render_detail(layout, cx);
        if self.is_editing(cx) {
            // The lists are not drawn, so no event tells that the pointer left them.
            self.clear_hover(cx);
            return div().size_full().p(px(PADDING)).child(detail);
        }
        let left = self.render_left(layout, window, cx);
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
        let layout = self.page.layout(window, cx);
        let content = if layout.stacked {
            self.render_stack(layout, window, cx)
        } else {
            self.render_columns(layout, window, cx)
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
                if PageLayout::of(page) != layout {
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
    use super::PageLayout;

    #[test]
    fn the_page_width_picks_the_columns_and_the_cells() {
        let layout = |stacked, cell, compact_list| PageLayout {
            stacked,
            cell,
            compact_list,
        };
        assert_eq!(PageLayout::of(544.), layout(true, 46., true));
        assert_eq!(PageLayout::of(860.), layout(false, 40., true));
        assert_eq!(PageLayout::of(944.), layout(false, 46., true));
        assert_eq!(PageLayout::of(1200.), layout(false, 46., false));
    }
}
