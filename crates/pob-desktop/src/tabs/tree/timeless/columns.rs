//! Three-column upper settings layout of the Timeless Jewel Finder modal.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use pob_app::TimelessModOption;
use rubigo::{Button, Checkbox, Theme};

use super::saved::{MILITANT_FAITH, RECLAIMED_MALEVOLENCE};
use super::search_list::REQUIRED_SLIDER;
use super::state::TimelessFinderEntity;
use crate::header::point_summary::TextTooltip;
use crate::widgets::colors;

const FILTER_NODES_TIP: &str = "Enable this option to exclude nodes that you do not have allocated on your active passive skill tree.\n\
This can be useful if you're never going to path towards those excluded nodes and don't care what happens to them.";
const NODE_DISTANCE_TIP: &str = "This controls the maximum amount of points that need to be spent to grab a node before its filtered out";
const SOCKET_JEWEL_TIP: &str = "Double clicking a result also equips the jewel in its jewel socket.\n\
The socket must be allocated on your current tree; if it isn't, the jewel is only added to your item list.\n\
A jewel already in that socket is replaced.";
const MIN_WEIGHT_TIP: &str = "Seeds that do not meet the minimum weight threshold for a desired node are excluded from the search results.";
const TOTAL_MIN_TIP: &str =
    "Optional: Only show results where total weight meets or exceeds this value.";
const GENERATE_TIP: &str =
    "Click this button to generate new fallback node weights, replacing your old ones.";

fn slider_tooltip(mod_opt: Option<&TimelessModOption>, stat_index: usize) -> String {
    if let Some(m) = mod_opt
        && !m.id.starts_with("total_")
        && let Some(stat) = m.stat_lines.get(stat_index)
    {
        return format!("This slider controls the weight of the following stat:\n        {stat}");
    }
    if stat_index == 0 {
        "For nodes with multiple stats this slider controls the weight of the first stat listed."
            .to_owned()
    } else {
        "For nodes with multiple stats this slider controls the weight of the second stat listed."
            .to_owned()
    }
}

fn setting_row(
    id: &'static str,
    label: &str,
    tooltip: Option<String>,
    controls: impl IntoElement,
    theme: &Theme,
) -> Div {
    let mut lbl = div()
        .id(id)
        .w(px(165.))
        .flex()
        .justify_end()
        .text_size(theme.text.compact)
        .text_color(theme.colors.text);
    if let Some(tip) = tooltip {
        let tip: SharedString = tip.into();
        lbl = lbl.tooltip(move |_, cx| {
            let text = tip.clone();
            cx.new(|_| TextTooltip(text)).into()
        });
    }
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(lbl.child(label.to_owned()))
        .child(div().flex().items_center().gap(px(6.)).child(controls))
}

/// Renders the 3-column layout: Left (`AscendancyOutcome` / `ProtectedNodes`), Center (11 setting
/// rows), Right (`DevotionModifiers`).
pub(super) fn render_columns(
    state: &TimelessFinderEntity,
    disabled: bool,
    cx: &Context<TimelessFinderEntity>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let left = render_left_column(state, disabled, theme, cx);
    let center = render_center_column(state, disabled, theme, cx);
    let right = render_right_column(state, theme);

    div()
        .flex()
        .items_start()
        .gap(px(14.))
        .w_full()
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_none().child(center))
        .child(div().flex_1().min_w_0().child(right))
        .into_any_element()
}

fn render_left_column(
    state: &TimelessFinderEntity,
    disabled: bool,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> Div {
    let mut col = div().flex().flex_col().gap(px(6.)).min_w_0();
    if state.jewel_type == RECLAIMED_MALEVOLENCE {
        col = col
            .child(
                div()
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text)
                    .child("Required ascendancy outcome:"),
            )
            .child(state.outcome_select.clone());
    }
    if state.allocated_only
        && matches!(state.jewel_type, MILITANT_FAITH | RECLAIMED_MALEVOLENCE)
        && state.current_socket().is_some()
    {
        let nodes = state.protectable_nodes();
        let mut group = div().flex().flex_col().gap(px(4.)).child(
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child("Protect allocated nodes from changing:"),
        );
        for node in nodes {
            let checked = state.protected_nodes.contains(&node.node_id);
            let node_id = node.node_id;
            let entity = cx.entity().downgrade();
            group = group.child(
                Checkbox::new(
                    SharedString::from(format!("tf-protect-{node_id}")),
                    node.name,
                    checked,
                )
                .disabled(disabled)
                .text_size(theme.text.compact)
                .on_change(move |val, _, cx| {
                    let val = *val;
                    let _ = entity.update(cx, |s, cx| s.toggle_protected_node(node_id, val, cx));
                }),
            );
        }
        col = col.child(group);
    }
    col
}

fn render_center_column(
    state: &TimelessFinderEntity,
    disabled: bool,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> Div {
    let filter_controls = render_filter_controls(state, disabled, theme, cx);
    let fallback_controls = render_fallback_controls(state, disabled, theme, cx);
    let socket_entity = cx.entity().downgrade();

    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(setting_row(
            "tf-lbl-jewel",
            "Jewel Type:",
            None,
            div().w(px(260.)).child(state.jewel_select.clone()),
            theme,
        ))
        .child(setting_row(
            "tf-lbl-conqueror",
            "Conqueror:",
            None,
            div().w(px(260.)).child(state.conqueror_select.clone()),
            theme,
        ))
        .child(setting_row(
            "tf-lbl-socket",
            "Jewel Socket:",
            None,
            div().w(px(300.)).child(state.socket_select.clone()),
            theme,
        ))
        .child(setting_row(
            "tf-lbl-filter",
            "Filter Nodes:",
            Some(FILTER_NODES_TIP.to_owned()),
            filter_controls,
            theme,
        ))
        .child(setting_row(
            "tf-lbl-socket-jewel",
            "Socket Jewel:",
            Some(SOCKET_JEWEL_TIP.to_owned()),
            Checkbox::new("tf-socket-jewel", "", state.saved.socket_allocate)
                .disabled(disabled)
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    let _ = socket_entity.update(cx, |s, cx| s.toggle_socket_jewel(checked, cx));
                }),
            theme,
        ))
        .children(render_weight_rows(state, theme))
        .child(setting_row(
            "tf-lbl-node",
            "Search for Node:",
            None,
            div().w(px(260.)).child(state.node_select.clone()),
            theme,
        ))
        .child(setting_row(
            "tf-lbl-fallback",
            "Fallback Weight Mode:",
            None,
            fallback_controls,
            theme,
        ))
        .child(setting_row(
            "tf-lbl-total-min",
            "Total Minimum Weight:",
            Some(TOTAL_MIN_TIP.to_owned()),
            div().w(px(90.)).child(state.total_min_input.clone()),
            theme,
        ))
}

fn render_filter_controls(
    state: &TimelessFinderEntity,
    disabled: bool,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> impl IntoElement {
    let filter_entity = cx.entity().downgrade();
    let dist_text = state.node_distance.to_string();
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            Checkbox::new("tf-filter-nodes", "", state.allocated_only)
                .disabled(disabled)
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    let _ = filter_entity.update(cx, |s, cx| s.toggle_allocated_only(checked, cx));
                }),
        )
        .when(state.allocated_only, |el| {
            el.child(
                div()
                    .id("tf-distance-lbl")
                    .text_size(theme.text.compact)
                    .tooltip(|_, cx| {
                        cx.new(|_| TextTooltip(SharedString::from(NODE_DISTANCE_TIP)))
                            .into()
                    })
                    .child("Node Distance:"),
            )
            .child(state.distance_slider.clone())
            .child(div().text_size(theme.text.compact).child(dist_text))
        })
}

fn render_fallback_controls(
    state: &TimelessFinderEntity,
    disabled: bool,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> impl IntoElement {
    let gen_entity = cx.entity().downgrade();
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(div().w(px(210.)).child(state.fallback_select.clone()))
        .child(
            div()
                .id("tf-generate-wrap")
                .tooltip(|_, cx| {
                    cx.new(|_| TextTooltip(SharedString::from(GENERATE_TIP)))
                        .into()
                })
                .child(
                    Button::new("tf-generate", "Generate")
                        .compact()
                        .disabled(disabled || state.fallback_pending)
                        .text_size(theme.text.compact)
                        .on_click(move |_, _, cx| {
                            let _ = gen_entity.update(cx, TimelessFinderEntity::generate_fallback);
                        }),
                ),
        )
        .when_some(state.fallback_error.as_ref(), |el, err| {
            el.child(
                div()
                    .text_size(theme.text.compact)
                    .text_color(colors::danger())
                    .child(err.clone()),
            )
        })
}

fn render_weight_rows(state: &TimelessFinderEntity, theme: &Theme) -> [Div; 3] {
    let selected_mod = state.selected_mod();
    let primary_tip = slider_tooltip(selected_mod, 0);
    let secondary_tip = slider_tooltip(selected_mod, 1);
    let min_text = if state.weights.minimum >= REQUIRED_SLIDER {
        "Required".to_owned()
    } else {
        format!("{}", state.weights.minimum.round())
    };
    [
        setting_row(
            "tf-lbl-primary",
            "Primary Node Weight:",
            Some(primary_tip),
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(state.primary_slider.clone())
                .child(
                    div()
                        .w(px(52.))
                        .text_size(theme.text.compact)
                        .child(format!("{:.3}", state.weights.primary)),
                ),
            theme,
        ),
        setting_row(
            "tf-lbl-secondary",
            "Secondary Node Weight:",
            Some(secondary_tip),
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(state.secondary_slider.clone())
                .child(
                    div()
                        .w(px(52.))
                        .text_size(theme.text.compact)
                        .child(format!("{:.3}", state.weights.secondary)),
                ),
            theme,
        ),
        setting_row(
            "tf-lbl-minimum",
            "Minimum Node Weight:",
            Some(MIN_WEIGHT_TIP.to_owned()),
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(state.minimum_slider.clone())
                .child(
                    div()
                        .w(px(64.))
                        .text_size(theme.text.compact)
                        .child(min_text),
                ),
            theme,
        ),
    ]
}

fn render_right_column(state: &TimelessFinderEntity, theme: &Theme) -> Div {
    let mut col = div().flex().flex_col().gap(px(6.)).min_w_0();
    if state.jewel_type == MILITANT_FAITH {
        col = col
            .child(
                div()
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text)
                    .child("Devotion modifiers:"),
            )
            .child(state.devotion1_select.clone())
            .child(state.devotion2_select.clone());
    }
    col
}
