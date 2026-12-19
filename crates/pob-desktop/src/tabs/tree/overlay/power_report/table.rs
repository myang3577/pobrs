//! The table of the Power Report drawer: the sort header and the rows, which scroll on both axes.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};
use rubigo::{ScrollArea, ScrollAxes, ScrollKeys, Scrollbar};

use super::PowerReportState;
use crate::widgets::colors;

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
}
