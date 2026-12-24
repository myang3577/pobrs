//! The rows of the list of the best passives. The selected row shows the stats of its passive and
//! the button that adds or removes it.

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Div, Hsla, IntoElement, ObjectFit, ParentElement, RenderImage,
    SharedString, Styled, StyledImage, div, img, prelude::*, px,
};
use rubigo::{
    Button, Icon, IconName, ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, TextTooltip, Theme,
};

use super::rows::{PowerReportRow, PowerTone, RowId};
use super::{PowerReportState, ROW_STEP};
use crate::widgets::colors;

/// The size of the art of a passive.
const ICON_SIZE: gpui::Pixels = px(30.);

/// What the rows do in their view.
pub(crate) struct PowerListActions<V: 'static> {
    pub(crate) access: fn(&mut V) -> &mut PowerReportState,
    /// Shows the passive of a row on the tree.
    pub(crate) on_select: fn(&mut V, RowId, &mut Context<V>),
    /// Previews the path to the passive of the row under the pointer.
    pub(crate) on_hover: fn(&mut V, Option<u32>, &mut Context<V>),
    /// Adds the passive of a row, or removes it.
    pub(crate) on_toggle: fn(&mut V, RowId, &mut Context<V>),
}

impl PowerReportState {
    /// The rows with the art of their passives, `icons`. Old rows are faded while the next
    /// result calculates.
    pub(crate) fn render_list<V: 'static>(
        &self,
        icons: Vec<Option<Arc<RenderImage>>>,
        is_loading: bool,
        actions: &PowerListActions<V>,
        cx: &Context<V>,
    ) -> impl IntoElement + use<V> {
        let rows: Vec<AnyElement> = self
            .shown_rows()
            .iter()
            .zip(icons)
            .enumerate()
            .map(|(index, (row, icon))| self.render_row(index, row, icon, actions, cx))
            .collect();
        let hidden = self.rows.len().saturating_sub(self.row_limit);
        let access = actions.access;
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .scroll_area("power-list", ScrollAxes::Vertical, &self.scroll_handle)
                    .scroll_keys(&self.rows_focus, &self.scroll_handle)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .px(px(6.))
                    .when(is_loading, |list| list.opacity(0.5))
                    .children(rows)
                    .when(hidden > 0, |list| {
                        list.child(
                            Button::new(
                                "power-list-more",
                                format!("Show {} more", hidden.min(ROW_STEP)),
                            )
                            .flex_none()
                            .my(px(8.))
                            .mx(px(8.))
                            .justify_center()
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    access(view).row_limit += ROW_STEP;
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
            .child(
                Scrollbar::vertical("power-list-scroll", &self.scroll_handle)
                    .overlay()
                    .auto_hide(),
            )
    }

    fn render_row<V: 'static>(
        &self,
        index: usize,
        row: &PowerReportRow,
        icon: Option<Arc<RenderImage>>,
        actions: &PowerListActions<V>,
        cx: &Context<V>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let id = row.id();
        let is_selected = !row.cluster && self.focused.is_some_and(|focused| focused.row == id);
        let mut head = div()
            .id(("power-list-row", index))
            .debug_selector(move || format!("power-list-row-{index}"))
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(7.))
            .rounded(theme.border.radius)
            .child(render_icon(icon, theme))
            .child(render_name(row, theme))
            .child(render_gain(row, theme));
        if !row.cluster {
            let (on_select, on_hover) = (actions.on_select, actions.on_hover);
            let view = cx.entity().downgrade();
            head = self
                .row_focus
                .track(&id, head, cx)
                .0
                .cursor_pointer()
                .hover(|style| style.bg(theme.controls.list_row.bg.hover))
                .on_hover(move |hovered, _, cx| {
                    let target = (*hovered).then_some(id.node_id);
                    let _ = view.update(cx, |view, cx| on_hover(view, target, cx));
                })
                .on_click(cx.listener(move |view, _, _, cx| on_select(view, id, cx)));
        }
        if !is_selected && !row.stats.is_empty() {
            let stats: SharedString = row.stats.join("\n").into();
            head = head.tooltip(move |_, cx| {
                let stats = stats.clone();
                cx.new(|_| TextTooltip(stats)).into()
            });
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .border_b_1()
            .border_color(theme.colors.hairline)
            .when(is_selected, |el| el.bg(theme.colors.selection_fill))
            .child(head)
            .when(is_selected, |el| {
                el.child(render_details(row, actions.on_toggle, cx))
            })
            .into_any_element()
    }
}

/// The art of the passive, or a plain icon when the tree has no art of it.
fn render_icon(icon: Option<Arc<RenderImage>>, theme: &Theme) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(ICON_SIZE);
    match icon {
        Some(icon) => frame.child(
            img(icon)
                .size(ICON_SIZE)
                .rounded_full()
                .object_fit(ObjectFit::Contain),
        ),
        None => frame.child(
            Icon::new(IconName::Waypoints)
                .size(theme.text.title)
                .color(theme.colors.text_muted),
        ),
    }
}

/// The name of the passive over its type and its points.
fn render_name(row: &PowerReportRow, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .child(
            div()
                .line_clamp(2)
                .text_ellipsis()
                .font_weight(theme.text.section_weight)
                .child(row.name.clone()),
        )
        .child(
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(format!("{}, {}", row.node_type, row.points_text)),
        )
}

/// The gain of the passive, over the gain for each point of its path. In percent of the stat when
/// there is a useful percentage.
fn render_gain(row: &PowerReportRow, theme: &Theme) -> Div {
    let color = |tone: PowerTone| -> Hsla {
        match tone {
            PowerTone::Positive => colors::ok(),
            PowerTone::Negative => colors::danger(),
            PowerTone::Neutral => theme.colors.text_muted,
        }
    };
    let has_path = row.points.is_some_and(|points| points > 1);
    let (gain, per_point) = match (&row.percent_text, &row.per_point_percent_text) {
        (Some(gain), Some(per_point)) => (gain, per_point),
        _ => (&row.power_text, &row.per_point_text),
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_end()
        .child(div().text_color(color(row.power_tone)).child(gain.clone()))
        .when(has_path, |column| {
            column.child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(format!("{per_point} each")),
            )
        })
}

/// The stats of the selected passive and the button that adds or removes it.
fn render_details<V: 'static>(
    row: &PowerReportRow,
    on_toggle: fn(&mut V, RowId, &mut Context<V>),
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    let id = row.id();
    let (label, icon) = if row.allocated {
        ("Remove".to_owned(), IconName::CircleMinus)
    } else {
        (format!("Add {}", row.points_text), IconName::CirclePlus)
    };
    let can_toggle = row.allocated || row.points.is_some();
    let button = Button::new("power-list-toggle", label).icon(icon);
    let button = if row.allocated {
        button
    } else {
        button.primary()
    };
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(8.))
        .pb(px(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .children(row.stats.iter().map(|line| div().child(line.clone())))
                .text_color(theme.colors.text),
        )
        .when(row.percent_text.is_some(), |details| {
            details.child(
                div()
                    .text_color(theme.colors.text_muted)
                    .child(format!("The gain is {}.", row.power_text)),
            )
        })
        .when(can_toggle, |details| {
            details.child(
                button
                    .justify_center()
                    .on_click(cx.listener(move |view, _, _, cx| on_toggle(view, id, cx))),
            )
        })
}
