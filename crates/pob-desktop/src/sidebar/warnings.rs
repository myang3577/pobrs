//! Build warnings line under the sidebar stat list (`SidebarWarnings`).

use gpui::{App, FocusHandle, IntoElement, deferred, div, prelude::*, px};
use rubigo::{Theme, focus_ring, layers};

use crate::widgets::colors;

/// Renders `"N warnings"` when `warnings` is non-empty, with a popup listing all warnings while
/// the pointer is on the line or the line has the keyboard focus (`focus`).
pub(super) fn render_warnings(
    warnings: &[String],
    open: bool,
    focus: &FocusHandle,
    on_hover: impl Fn(&bool, &mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> Option<impl IntoElement> {
    if warnings.is_empty() {
        return None;
    }
    let theme = Theme::get(cx);
    let label = match warnings.len() {
        1 => "1 warning".to_owned(),
        count => format!("{count} warnings"),
    };
    let items: Vec<String> = warnings.to_vec();

    Some(
        div()
            .id("sidebar-warnings")
            .debug_selector(|| "sidebar-warnings".to_owned())
            .track_focus(focus)
            .focus_visible(|style| focus_ring(style, theme))
            .relative()
            .flex_none()
            .px(px(14.))
            .py(px(5.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .on_hover(on_hover)
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(colors::stat_negative())
                    .cursor_pointer()
                    .child(label),
            )
            .when(open, |container| {
                container.child(
                    deferred(
                        div()
                            .id("sidebar-warnings-list")
                            .debug_selector(|| "sidebar-warnings-list".to_owned())
                            .absolute()
                            .bottom(px(26.))
                            .left(px(8.))
                            .max_w(px(560.))
                            .px(px(10.))
                            .py(px(6.))
                            .bg(theme.colors.surface)
                            .border_1()
                            .border_color(theme.colors.border_strong)
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .text_size(px(13.))
                            .text_color(theme.colors.text)
                            .children(items.into_iter().map(|warning| div().child(warning))),
                    )
                    .with_priority(layers::TOOLTIP),
                )
            }),
    )
}
