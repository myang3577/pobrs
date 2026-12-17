//! Tree tab bottom toolbar: spec selector, spec compare, reset tree, version selector, search,
//! Timeless Jewel finder trigger, and node power controls.

pub(crate) mod power;
pub(crate) mod power_stats;
pub(crate) mod reset;
pub(crate) mod spec_compare;
pub(crate) mod spec_select;
pub(crate) mod version;

use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, ParentElement, SharedString, Stateful,
    Styled, Window, div, prelude::*, px,
};
use pob_core::Game;
use rubigo::{Button, Select, SelectEntry, SelectPlacement, TextInput, Theme};

/// Builds a compact [`Select`] that opens above the bottom toolbar.
pub(super) fn compact_above_select<V: 'static>(
    id: &'static str,
    aria_label: &'static str,
    cx: &mut Context<V>,
) -> Entity<Select> {
    cx.new(|cx| {
        Select::new(id, Vec::new(), cx)
            .aria_label(aria_label)
            .placement(SelectPlacement::Above)
            .compact()
    })
}

/// Clears `select` entries when `last_labels` is non-empty.
pub(super) fn clear_select_labels(
    select: &Entity<Select>,
    last_labels: &mut Vec<String>,
    cx: &mut App,
) {
    if !last_labels.is_empty() {
        last_labels.clear();
        select.update(cx, |s, cx| s.set_entries(Vec::new(), cx));
    }
}

/// Updates `select` entries only when `labels` changed, and synchronizes `selected`.
pub(super) fn sync_select_labels(
    select: &Entity<Select>,
    last_labels: &mut Vec<String>,
    labels: Vec<String>,
    selected: Option<usize>,
    cx: &mut App,
) {
    if *last_labels != labels {
        let entries = labels.iter().cloned().map(SelectEntry::option).collect();
        select.update(cx, |s, cx| s.set_entries(entries, cx));
        *last_labels = labels;
    }
    select.update(cx, |s, cx| s.set_selected(selected, cx));
}

use self::power::NodePowerState;
use self::reset::ResetTreeState;
use self::spec_compare::SpecCompareState;
use self::spec_select::SpecSelectState;
use self::version::TreeVersionState;
use super::interaction::keys::{SEARCH_CONTEXT, SearchPrev};
use super::interaction::search::SEARCH_HELP;
use crate::header::point_summary::TextTooltip;
use crate::workbench::WorkbenchStore;

/// All toolbar controls owned by [`super::TreeTab`].
pub(crate) struct ToolbarControls<'a> {
    pub(crate) game: Game,
    pub(crate) has_build: bool,
    pub(crate) has_tree: bool,
    pub(crate) specs: &'a SpecSelectState,
    pub(crate) compare: &'a SpecCompareState,
    pub(crate) version: &'a TreeVersionState,
    pub(crate) search_input: &'a Entity<TextInput>,
    pub(crate) power: &'a NodePowerState,
}

/// Renders the bottom `.tree-toolbar` in exact left-to-right order.
#[expect(
    clippy::too_many_arguments,
    reason = "Toolbar connects spec, compare, reset, search, finder, and power callbacks."
)]
pub(crate) fn render_toolbar<V: 'static>(
    controls: &ToolbarControls<'_>,
    reset_access: fn(&mut V) -> &mut ResetTreeState,
    on_toggle_compare: impl Fn(&mut V, bool, &mut Context<V>) + 'static,
    on_search_prev: impl Fn(&mut V, &mut Context<V>) + 'static,
    on_open_timeless: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    on_toggle_power: impl Fn(&mut V, bool, &mut Context<V>) + 'static,
    on_toggle_report: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let timeless_entity = cx.entity().downgrade();

    toolbar_bar("tree-toolbar", theme)
        .when(controls.has_build, |bar| {
            bar.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(4.))
                    .child(div().min_w(px(140.)).child(controls.specs.select()))
                    .child(controls.compare.render(on_toggle_compare, cx)),
            )
            .when(controls.has_tree, |bar| {
                bar.child(ResetTreeState::render_button(
                    controls.game,
                    reset_access,
                    cx,
                ))
            })
            .children(controls.version.render_select(cx))
        })
        .when(controls.has_tree, |bar| {
            bar.child(search_field(controls.search_input, on_search_prev, cx).w(px(170.)))
        })
        .when(
            controls.has_build && controls.has_tree && controls.game == Game::Poe1,
            |bar| {
                bar.child(
                    div()
                        .debug_selector(|| "tree-timeless-finder-btn".to_owned())
                        .child(
                            Button::new("tree-timeless-finder-btn", "Find Timeless Jewel")
                                .compact()
                                .text_size(theme.text.compact)
                                .on_click(move |_, window, cx| {
                                    let _ = timeless_entity.update(cx, |view, cx| {
                                        on_open_timeless(view, window, cx);
                                    });
                                }),
                        ),
                )
            },
        )
        .when(controls.has_build && controls.has_tree, |bar| {
            bar.child(controls.power.render(on_toggle_power, on_toggle_report, cx))
        })
        .into_any_element()
}

/// The bar under the tree: one row of controls that wraps.
fn toolbar_bar(id: &'static str, theme: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(8.))
        .gap_y(px(5.))
        .px(px(8.))
        .py(px(5.))
        .bg(theme.colors.surface)
        .border_t_1()
        .border_color(theme.colors.hairline)
        .text_size(theme.text.compact)
        .text_color(theme.colors.text)
}

/// The node search of the bar, with its help and `Shift+Enter` for the previous match.
fn search_field<V: 'static>(
    input: &Entity<TextInput>,
    on_search_prev: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> Stateful<Div> {
    let entity = cx.entity().downgrade();
    div()
        .id("tree-search-wrap")
        .key_context(SEARCH_CONTEXT)
        .tooltip(|_, cx| {
            cx.new(|_| TextTooltip(SharedString::from(SEARCH_HELP)))
                .into()
        })
        .on_action(move |_: &SearchPrev, _, cx| {
            let _ = entity.update(cx, |view, cx| on_search_prev(view, cx));
        })
        .child(input.clone())
}

/// The bar under a tree of the Compare tab, which has the node search only.
pub(crate) fn render_search_footer<V: 'static>(
    input: &Entity<TextInput>,
    on_search_prev: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> AnyElement {
    toolbar_bar("compare-tree-footer", Theme::get(cx))
        .child(search_field(input, on_search_prev, cx).flex_1())
        .into_any_element()
}

/// Renders the `Diffs hidden (Ctrl+D)` floating chip in the bottom-right when stat diffs are off.
pub(crate) fn render_diffs_hidden_chip<V: 'static>(
    show_diffs: bool,
    store: Entity<WorkbenchStore>,
    on_restore: impl Fn(&mut V, &Entity<WorkbenchStore>, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> Option<AnyElement> {
    if show_diffs {
        return None;
    }
    let theme = Theme::get(cx);
    let entity = cx.entity().downgrade();
    Some(
        div()
            .id("diffs-hidden-chip")
            .debug_selector(|| "diffs-hidden-chip".to_owned())
            .absolute()
            .right(px(12.))
            .bottom(px(12.))
            .px(px(8.))
            .py(px(3.))
            .bg(theme.colors.surface)
            .border_1()
            .border_color(crate::widgets::colors::warn())
            .text_color(crate::widgets::colors::warn())
            .text_size(px(11.))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                let _ = entity.update(cx, |view, cx| on_restore(view, &store, cx));
            })
            .child("Diffs hidden (Ctrl+D)")
            .into_any_element(),
    )
}
