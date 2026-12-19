//! Lower two-column panes of the Timeless Jewel Finder modal: `Desired Nodes` / `Fallback Nodes`
//! editor on the left and scrollable search results listbox on the right.

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    SharedString, Styled, div, prelude::*, px, white,
};
use rubigo::{ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::results::{result_label, result_tooltip, search_order};
use super::state::{SearchListTab, TimelessFinderEntity};
use crate::widgets::colors;
use rubigo::TextTooltip;

const DESIRED_TIP: &str = "This contains a list of your desired nodes along with their primary, secondary, and minimum weights.\n\
This list can be updated manually or by selecting the node you want to update via the search dropdown list and then moving the node weight sliders.";

const FALLBACK_TIP: &str = "This contains a list of your fallback nodes along with their primary, secondary, and minimum weights.\n\
This list can be updated manually or by selecting the node you want to update via the search dropdown list and then moving the node weight sliders.\n\
Fallback node weights are only used when no matching entry exists in the desired nodes list, allowing you to override or disable specific automatic weights.\n\
Fallback node weights typically contain automatically generated stat weights based on your current build.\n\
Any manual changes made to your fallback nodes are lost when you click the generate button, as it completely replaces them.";

/// Renders the two equal bottom panes: search lists (left) and search results (right).
pub(super) fn render_panes(
    state: &TimelessFinderEntity,
    disabled: bool,
    cx: &Context<TimelessFinderEntity>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let left = render_lists_pane(state, disabled, theme, cx);
    let right = render_results_pane(state, disabled, theme, cx);

    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .w_full()
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
        .into_any_element()
}

fn render_lists_pane(
    state: &TimelessFinderEntity,
    disabled: bool,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> impl IntoElement {
    let tab_btn = |id: &'static str, tip: &'static str, tab: SearchListTab| {
        let active = state.active_tab == tab;
        let entity = cx.entity().downgrade();
        div()
            .id(id)
            .px(px(8.))
            .py(px(4.))
            .text_size(theme.text.compact)
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active {
                white()
            } else {
                theme.colors.text_muted
            })
            .when(active, |el| {
                el.border_b_2().border_color(theme.colors.accent_line)
            })
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(SharedString::from(tip))).into())
            .when(!disabled, |el| {
                el.cursor_pointer()
                    .hover(|s| s.text_color(theme.colors.text))
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |s, cx| s.select_tab(tab, cx));
                    })
            })
            .child(tab.label())
    };

    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .flex()
                .gap(px(2.))
                .border_b_1()
                .border_color(theme.colors.hairline)
                .child(tab_btn(
                    "tf-tab-desired",
                    DESIRED_TIP,
                    SearchListTab::Desired,
                ))
                .child(tab_btn(
                    "tf-tab-fallback",
                    FALLBACK_TIP,
                    SearchListTab::Fallback,
                )),
        )
        .child(div().h(px(200.)).child(state.list_input.clone()))
}

fn render_results_pane(
    state: &TimelessFinderEntity,
    disabled: bool,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> impl IntoElement {
    let status = state.result.as_ref().map(|res| {
        format!(
            "Scanned {} seeds · {} matches (showing top {})",
            res.seeds_scanned,
            res.total_matches,
            res.results.len()
        )
    });
    let order = state.searched.as_ref().map_or_default(search_order);
    let jewel_name = state
        .current_jewel()
        .map_or("Timeless Jewel", |j| j.name.as_str());
    let socket = state.current_socket();
    let mods = state
        .catalog
        .as_ref()
        .map_or(&[][..], |c| c.searchable_mods.as_slice());

    let rows: Vec<AnyElement> = state.result.as_ref().map_or_default(|res| {
        res.results
            .iter()
            .enumerate()
            .map(|(ix, seed_match)| {
                render_result_row(
                    ix,
                    seed_match,
                    &ResultRowMeta {
                        jewel_name,
                        socket,
                        socket_allocate: state.saved.socket_allocate,
                        order: &order,
                        mods,
                        is_added: state.added_seeds.contains(&seed_match.seed),
                        disabled,
                    },
                    theme,
                    cx,
                )
            })
            .collect()
    });

    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .when_some(status, |el, text| {
            el.child(
                div()
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text_muted)
                    .child(text),
            )
        })
        .child(
            div()
                .flex()
                .w_full()
                .h(px(175.))
                .bg(theme.colors.surface)
                .border_1()
                .border_color(colors::border())
                .child(
                    div()
                        .scroll_area(
                            "tf-results-list",
                            ScrollAxes::Vertical,
                            &state.results_scroll,
                        )
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .children(rows),
                )
                .child(Scrollbar::vertical("tf-results-scroll", &state.results_scroll).auto_hide()),
        )
}

struct ResultRowMeta<'a> {
    jewel_name: &'a str,
    socket: Option<&'a pob_build::TimelessSocketOption>,
    socket_allocate: bool,
    order: &'a [String],
    mods: &'a [pob_build::TimelessModOption],
    is_added: bool,
    disabled: bool,
}

fn render_result_row(
    ix: usize,
    seed_match: &pob_build::TimelessSeedMatch,
    meta: &ResultRowMeta<'_>,
    theme: &Theme,
    cx: &Context<TimelessFinderEntity>,
) -> AnyElement {
    let seed = seed_match.seed;
    let label = result_label(seed_match, meta.order);
    let tip: SharedString = result_tooltip(
        meta.jewel_name,
        meta.socket,
        meta.socket_allocate,
        seed_match,
        meta.order,
        meta.mods,
        meta.is_added,
    )
    .into();
    let entity = cx.entity().downgrade();
    div()
        .id(("tf-result-row", ix))
        .w_full()
        .px(px(6.))
        .py(px(3.))
        .font_family(theme.text.mono_family.clone())
        .text_size(theme.text.compact)
        .text_color(if meta.is_added {
            theme.colors.text_muted
        } else {
            theme.colors.text
        })
        .whitespace_nowrap()
        .tooltip(move |_, cx| {
            let text = tip.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .when(!meta.disabled && !meta.is_added, |el| {
            el.cursor_pointer()
                .hover(|s| s.bg(theme.controls.button.bg.hover))
                .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                    if event.click_count >= 2 {
                        let _ = entity.update(cx, |s, cx| s.apply_seed(seed, cx));
                    }
                })
        })
        .child(label)
        .into_any_element()
}
