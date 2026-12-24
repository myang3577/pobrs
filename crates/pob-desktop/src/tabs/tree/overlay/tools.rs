//! The groups that float over the tree: the tools at the top left, and the zoom buttons with the
//! points at the bottom left.

use gpui::{
    AnyElement, Context, Div, Hsla, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use pob_build::AllocationCounts;
use pob_core::Game;
use rubigo::{IconName, Menu, TextTooltip, Theme};

use crate::header::point_summary::{is_over, progress_text};
use crate::tabs::tree::interaction::keys::{
    CompareTrees, FindBestPassives, FindTimelessJewel, ManageTrees, ResetTree, ResetView,
    ToggleNodePower, ZoomIn, ZoomOut,
};
use crate::tabs::tree::toolbar::float::{float_group, icon_tool, status_layer, tools_layer};
use crate::tabs::tree::toolbar::panel;
use crate::tabs::tree::toolbar::spec_select::MANAGE_TREES_LABEL;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::widgets::colors;
use crate::widgets::context_menu::{join_groups, view_action, view_entry};

impl TreeTab {
    /// Converts a copy of the active tree to the current tree version.
    pub(crate) fn convert_to_target(&mut self, cx: &mut Context<Self>) {
        self.version
            .convert_to_target(&self.session, |tab: &mut Self| &mut tab.version, cx);
    }

    /// The groups at the top of the tree: the tools, and the notice of an older tree version.
    pub(super) fn render_tools(&self, cx: &Context<Self>) -> Div {
        let has_build = self.session.read(cx).build().is_some();
        let has_tree = self.tree.is_some();
        let tools = has_build.then(|| self.render_tool_group(has_tree, cx).into_any_element());
        let notice = has_tree
            .then(|| {
                self.version.render_convert_notice(
                    self.session.clone(),
                    |tab: &mut Self| &mut tab.version,
                    cx,
                )
            })
            .flatten()
            .map(IntoElement::into_any_element);
        tools_layer(tools.into_iter().chain(notice), cx)
    }

    fn render_tool_group(&self, has_tree: bool, cx: &Context<Self>) -> impl IntoElement {
        let game = self.session.read(cx).active_game();
        float_group("tree-tools", cx)
            .child(div().flex_none().child(self.specs.select()))
            .child(self.compare.render(Self::toggle_compare, cx))
            .children(
                self.version
                    .select()
                    .map(|select| div().flex_none().w(px(82.)).child(select.clone())),
            )
            .when(has_tree && game == Game::Poe2, |group| {
                group.child(self.render_alloc_mode(cx))
            })
            .when(has_tree && game == Game::Poe1, |group| {
                group.child(
                    icon_tool(
                        "tree-timeless-finder-btn",
                        "Find a timeless jewel",
                        IconName::Gem,
                    )
                    .on_click(cx.listener(|tab, _, window, cx| {
                        tab.find_timeless_jewel(&FindTimelessJewel, window, cx);
                    })),
                )
            })
            .when(has_tree, |group| {
                let label = match game {
                    Game::Poe1 => "Reset the tree or the tattoos",
                    Game::Poe2 => "Reset the tree",
                };
                group
                    .child(
                        icon_tool("tree-reset-button", label, IconName::RotateCcw).on_click(
                            cx.listener(|tab, _, window, cx| {
                                tab.reset_tree(&ResetTree, window, cx);
                            }),
                        ),
                    )
                    .child(self.render_more_menu(cx))
            })
    }

    /// The menu of the tools that have no button.
    fn render_more_menu(&self, cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.entity().downgrade();
        let heatmap_shown = self.power.heatmap_shown();
        Menu::new("tree-more", "More", move |_, _| {
            let find = view_entry(
                "Find the best passives",
                IconName::Sparkles,
                &tab,
                |tab: &mut Self, window, cx| {
                    tab.find_best_passives(&FindBestPassives, window, cx);
                },
            );
            let heatmap = view_action(
                "Show the gains on the tree",
                &tab,
                |tab: &mut Self, window, cx| {
                    tab.toggle_node_power(&ToggleNodePower, window, cx);
                },
            )
            .checked(heatmap_shown);
            let manage = view_entry(
                MANAGE_TREES_LABEL,
                IconName::ListTree,
                &tab,
                |tab: &mut Self, _, cx| tab.open_spec_manager(cx),
            );
            join_groups([vec![find, heatmap], vec![manage]])
        })
    }

    /// The groups at the bottom of the tree: the weapon set that gets the points, and the zoom
    /// buttons with the points.
    pub(super) fn render_status(&self, cx: &Context<Self>) -> Div {
        let counts = self
            .session
            .read(cx)
            .build()
            .and_then(|build| build.allocation_counts.as_ref());
        let game = self.session.read(cx).active_game();
        let status = float_group("tree-status", cx)
            .child(
                icon_tool("tree-zoom-in", "Zoom in (+)", IconName::Plus)
                    .on_click(cx.listener(|tab, _, window, cx| tab.zoom_in(&ZoomIn, window, cx))),
            )
            .child(
                icon_tool("tree-zoom-out", "Zoom out (-)", IconName::Minus)
                    .on_click(cx.listener(|tab, _, window, cx| tab.zoom_out(&ZoomOut, window, cx))),
            )
            .child(
                icon_tool(
                    "tree-zoom-all",
                    "Show the whole tree (0)",
                    IconName::Maximize2,
                )
                .on_click(cx.listener(|tab, _, window, cx| tab.reset_view(&ResetView, window, cx))),
            )
            .children(counts.map(|counts| render_points(counts, game, cx)));
        status_layer(
            self.render_alloc_notice(cx)
                .into_iter()
                .chain([status.into_any_element()]),
        )
    }

    /// The weapon set that gets the points of the clicks, in its color.
    fn render_alloc_notice(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let set = u8::try_from(self.alloc_mode).ok().filter(|set| *set > 0)?;
        let theme = Theme::get(cx);
        Some(
            float_group("tree-alloc-mode-band", cx)
                .px(px(12.))
                .border_color(colors::weapon_set_color(set))
                .text_color(theme.colors.text)
                .child(
                    div()
                        .size(px(9.))
                        .rounded_full()
                        .bg(colors::weapon_set_color(set)),
                )
                .child(format!("New points go to weapon set {set}"))
                .into_any_element(),
        )
    }

    /// Shows or hides the differences from the compared tree set.
    fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        self.compare.set_comparing(!self.compare.is_comparing());
        self.on_compare_changed(cx);
    }

    pub(crate) fn compare_trees(
        &mut self,
        _: &CompareTrees,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_compare(cx);
    }

    pub(crate) fn manage_trees(&mut self, _: &ManageTrees, _: &mut Window, cx: &mut Context<Self>) {
        self.open_spec_manager(cx);
    }

    pub(crate) fn reset_tree(&mut self, _: &ResetTree, _: &mut Window, cx: &mut Context<Self>) {
        self.reset.open();
        cx.notify();
    }

    pub(crate) fn find_timeless_jewel(
        &mut self,
        _: &FindTimelessJewel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree = cx.entity();
        self.timeless.open(self.session.clone(), tree, window, cx);
        cx.notify();
    }

    pub(crate) fn toggle_node_power(
        &mut self,
        _: &ToggleNodePower,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_power_shown(!self.power.heatmap_shown(), cx);
    }

    /// Opens the list of the best passives, and the panel that shows it.
    pub(crate) fn find_best_passives(
        &mut self,
        _: &FindBestPassives,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !panel::is_open(cx) {
            cx.emit(TreeTabEvent::OpenPanel);
        }
        self.set_power_list(true, cx);
    }
}

/// The used points and the budgets: the passive tree, each weapon set (`PoE` 2), and the
/// ascendancy. The tooltip shows the progress that the points need.
fn render_points(counts: &AllocationCounts, game: Game, cx: &Context<TreeTab>) -> impl IntoElement {
    let theme = Theme::get(cx);
    let progress: SharedString = progress_text(&counts.progress, game).into();
    let entry = |used: usize, max: u32, label: String, color: Hsla| {
        let max = max as usize;
        let color = if is_over(used, max) {
            colors::stat_negative()
        } else {
            color
        };
        div()
            .flex()
            .gap(px(4.))
            .child(
                div()
                    .font_weight(theme.text.section_weight)
                    .text_color(color)
                    .child(used.to_string()),
            )
            .child(format!("of {max} {label}"))
    };
    let sets = counts.weapon_sets.iter().flat_map(|sets| {
        let count = sets.count.min(sets.used.len());
        (1_u8..).zip(&sets.used[..count]).map(|(set, &used)| {
            let color = colors::weapon_set_color(set);
            entry(used, sets.max, format!("in set {set}"), color)
        })
    });
    div()
        .id("tree-points")
        .debug_selector(|| "tree-points".to_owned())
        .flex()
        .flex_wrap()
        .gap_x(px(14.))
        .px(px(6.))
        .text_color(theme.colors.text_muted)
        .tooltip(move |_, cx| {
            let text = progress.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .child(entry(
            counts.budget_points,
            counts.max_points,
            "points".to_owned(),
            theme.colors.text,
        ))
        .children(sets)
        .child(entry(
            counts.ascendancy,
            counts.max_ascendancy,
            "ascendancy".to_owned(),
            theme.colors.text,
        ))
}
