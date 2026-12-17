//! The 3 fixed columns of upstream `ItemsTab`: the slots, the 360 pixel item lists, and at least
//! 462 pixels for the display item, 20 pixels apart. A window too narrow for them scrolls the tab
//! horizontally. Each time an item opens as the display item, the tab scrolls to its right end,
//! where the display item is, and back to the left end when it closes (upstream `snapHScroll`).

use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, point, prelude::*, px,
};
use pob_workbench::settings::view_state::ViewStateChange;
use rubigo::{Scrollbar, Theme};

use super::ItemsTab;
use crate::tabs::tree::toolbar::render_diffs_hidden_chip;

/// Width of the item list column.
const INVENTORY_WIDTH: f32 = 360.;
/// Gap between the columns.
const COLUMN_GAP: f32 = 20.;
/// Padding of the tab.
const PADDING: f32 = 16.;

impl ItemsTab {
    /// Scrolls to the display item when one opens, and back when it closes.
    fn snap_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .build(cx)
            .is_some_and(|build| build.display_item.is_some());
        let state = (self.open_count, open);
        if state == self.snapped {
            return;
        }
        let changed_open = state.1 != self.snapped.1 || (open && state.0 != self.snapped.0);
        self.snapped = state;
        if !changed_open {
            return;
        }
        let scroll = self.scroll.clone();
        // The new layout knows the scroll width.
        window.on_next_frame(move |window, _| {
            let offset = scroll.offset();
            let x = if open { -scroll.max_offset().x } else { px(0.) };
            if x != offset.x {
                scroll.set_offset(point(x, offset.y));
                window.refresh();
            }
        });
    }

    pub(super) fn render_layout(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.snap_scroll(window, cx);
        let inventory = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(INVENTORY_WIDTH))
            .flex_none()
            .child(self.render_pool(window, cx))
            .child(self.database.clone());
        let chip = render_diffs_hidden_chip(
            self.show_diffs(cx),
            self.store.clone(),
            |tab: &mut Self, store, cx| {
                store.update(cx, |store, cx| {
                    store.set_view_state(ViewStateChange::ItemStatDifferences { show: true }, cx);
                });
                tab.refresh_previews(cx);
            },
            cx,
        );
        div()
            .id("items-tab")
            .key_context("ItemsPanel")
            .track_focus(&self.focus_handle)
            .relative()
            .flex()
            .flex_1()
            .size_full()
            .text_size(Theme::get(cx).text.size)
            .line_height(gpui::relative(Theme::get(cx).text.line_height))
            .min_h_0()
            .child(
                div()
                    .id("items-scroll")
                    .debug_selector(|| "items-scroll".to_owned())
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(PADDING))
                    .flex()
                    .items_start()
                    .gap(px(COLUMN_GAP))
                    .child(self.render_slots(window, cx))
                    .child(inventory)
                    .child(self.render_details(window, cx)),
            )
            .child(
                Scrollbar::vertical("items-scroll-y", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .child(
                Scrollbar::horizontal("items-scroll-x", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .children(chip)
            .into_any_element()
    }
}
