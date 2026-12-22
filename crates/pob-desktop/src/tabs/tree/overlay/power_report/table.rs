//! The table of the Power Report drawer: the sort header and the rows, which scroll on both axes.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};
use rubigo::{FocusableRow, ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme};

use super::rows::PowerSortColumn;
use super::{
    COL_NAME, COL_PER_POINT, COL_POINTS, COL_POWER, COL_TYPE, PowerReportState, TABLE_WIDTH,
};
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;

impl PowerReportState {
    pub(super) fn render_table_shell(
        &self,
        table_header: impl IntoElement,
        row_elements: Vec<AnyElement>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(colors::border())
            .child(
                // The header follows the horizontal scroll of the rows.
                div().flex().flex_col().overflow_hidden().child(
                    div()
                        .flex_none()
                        .ml(self.scroll_handle.offset().x)
                        .child(table_header),
                ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .scroll_area("power-report-rows", ScrollAxes::Both, &self.scroll_handle)
                            .scroll_keys(&self.rows_focus, &self.scroll_handle)
                            .flex()
                            .flex_col()
                            .flex_1()
                            .w_full()
                            .min_w_0()
                            .min_h_0()
                            .children(row_elements),
                    )
                    .child(
                        Scrollbar::vertical("power-report-scroll", &self.scroll_handle).auto_hide(),
                    )
                    .child(
                        Scrollbar::horizontal("power-report-scroll-x", &self.scroll_handle)
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }

    pub(super) fn render_sort_header<V: 'static>(
        &self,
        stat_label: &str,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let active = self.sort;
        let sort_col =
            |id: &'static str, text: String, col: PowerSortColumn, w: f32, right: bool| {
                let entity = cx.entity().downgrade();
                let is_active = active == Some(col);
                div()
                    .id(id)
                    .toggle_button(is_active)
                    .aria_label(text.clone())
                    .w(px(w))
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .flex()
                    .when(right, Styled::justify_end)
                    .font_weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .text_color(if is_active {
                        theme.colors.accent
                    } else {
                        theme.colors.text_muted
                    })
                    .focusable_row(theme)
                    .cursor_pointer()
                    .hover(|style| style.text_color(theme.colors.text))
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |view, cx| {
                            access(view).sort = Some(col);
                            cx.notify();
                        });
                    })
                    .child(text)
            };

        div()
            .flex()
            .items_center()
            .w_full()
            .min_w(px(TABLE_WIDTH))
            .border_b_1()
            .border_color(colors::border())
            .bg(theme.colors.background)
            .child(sort_col(
                "power-sort-type",
                "Type".to_owned(),
                PowerSortColumn::Type,
                COL_TYPE,
                false,
            ))
            .child(
                div()
                    .w(px(COL_NAME))
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_muted)
                    .child("Node Name"),
            )
            .child(sort_col(
                "power-sort-power",
                stat_label.to_owned(),
                PowerSortColumn::Power,
                COL_POWER,
                true,
            ))
            .child(sort_col(
                "power-sort-points",
                "Points".to_owned(),
                PowerSortColumn::Points,
                COL_POINTS,
                true,
            ))
            .child(sort_col(
                "power-sort-per-point",
                "Per Point".to_owned(),
                PowerSortColumn::PerPoint,
                COL_PER_POINT,
                true,
            ))
    }
}
