//! The node power panel at the right of the tree: what each passive adds to the build.

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, RenderImage, Styled, Window, div,
    prelude::*, px,
};
use pob_build::PowerMetric;
use rubigo::{Button, Icon, IconName, Theme};

use super::power_report::PowerListActions;
use super::power_report::rows::{PowerReportFilter, PowerReportRow, RowId, power_report_rows};
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::interaction::keys::{PANEL_CONTEXT, ToggleNodePower};
use crate::tabs::tree::toolbar::panel::{hint, panel_frame};
use crate::tabs::tree::toolbar::power_stats::metric_label;
use crate::widgets::colors;

/// The padding of the panel.
const PADDING: gpui::Pixels = px(14.);

impl TreeTab {
    /// The node power panel, while the node power is on.
    pub(super) fn render_side_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.power.shown() {
            return None;
        }
        self.sync_power_list(window, cx);
        let icons = self.power_row_icons();
        Some(
            panel_frame("tree-panel", cx)
                .key_context(PANEL_CONTEXT)
                .on_action(cx.listener(Self::clear_pointer))
                .pt(PADDING)
                .child(self.render_power_head(cx))
                .child(self.render_power_list(icons, cx))
                .into_any_element(),
        )
    }

    /// The heading of the panel and the controls of the list.
    fn render_power_head(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let heading = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                Icon::new(IconName::Zap)
                    .size(theme.text.title)
                    .color(colors::warn()),
            )
            .child(
                div()
                    .flex_1()
                    .font_weight(theme.text.section_weight)
                    .text_size(theme.text.size)
                    .child("Node power"),
            )
            .child(
                Button::new("node-power-close", "Close node power")
                    .icon_only(IconName::X)
                    .compact()
                    .on_click(cx.listener(|tab, _, window, cx| {
                        tab.toggle_node_power(&ToggleNodePower, window, cx);
                    })),
            );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(10.))
            .px(PADDING)
            .child(heading)
            .child(hint(
                "What each passive that you do not have adds to your build. Brighter passives \
                 on the tree add more.",
                cx,
            ))
            .child(
                self.power.render_controls(
                    Self::select_power_metric,
                    self.power_report
                        .render_options(|tab: &mut Self| &mut tab.power_report, cx),
                    cx,
                ),
            )
            .when_some(self.power.error(), |head, error| {
                head.child(
                    div()
                        .text_color(theme.colors.danger)
                        .child(format!("The calculation failed: {error}")),
                )
            })
    }

    /// The rows, or why there are none, and the help under them.
    fn render_power_list(&self, icons: Vec<Option<Arc<RenderImage>>>, cx: &Context<Self>) -> Div {
        let list = div().flex().flex_col().flex_1().min_h_0().gap(px(8.));
        if self.power_report.shown_rows().is_empty() {
            return list.children(
                self.empty_list_text(cx)
                    .map(|text| div().px(PADDING).child(hint(text, cx))),
            );
        }
        let actions = PowerListActions {
            access: |tab: &mut Self| &mut tab.power_report,
            on_select: Self::select_power_row,
            on_hover: Self::hover_power_row,
            on_toggle: Self::toggle_power_row,
        };
        list.child(
            self.power_report
                .render_list(icons, self.power.loading(), &actions, cx),
        )
        .child(
            div()
                .flex_none()
                .px(PADDING)
                .pb(PADDING)
                .text_size(Theme::get(cx).text.small)
                .child(hint(
                    "The gain is for the passive alone. The gain for each point includes the \
                     path to it.",
                    cx,
                )),
        )
    }

    /// Why the list has no rows.
    fn empty_list_text(&self, cx: &Context<Self>) -> Option<String> {
        if self.power.loading() {
            return Some("Calculating the gains…".to_owned());
        }
        if self.power.error().is_some() {
            return None;
        }
        let metric = self.power.metric();
        if *metric == PowerMetric::OffenseDefense {
            return Some("Choose one stat to see its best passives.".to_owned());
        }
        self.power.result()?;
        let label = metric_label(self.session.read(cx).active_game(), metric);
        Some(match self.power_report.options().filter {
            PowerReportFilter::Allocated => "Your tree has no allocated passives.".to_owned(),
            PowerReportFilter::Unallocated | PowerReportFilter::UnallocatedClusters => {
                format!("No passive in this depth adds to {label}.")
            }
        })
    }

    /// Builds the rows of the last result and their focus targets.
    fn sync_power_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree.as_ref();
        let result = self
            .power
            .result()
            .filter(|result| result.request.metric != PowerMetric::OffenseDefense);
        self.power_report.sync_rows(
            (self.power.result_count(), self.build_revision),
            tree.is_some() && result.is_some(),
            |options| {
                let (Some(tree), Some(result)) = (tree, result) else {
                    return Vec::new();
                };
                let allocated = &tree.build.marks.allocated;
                let mut rows =
                    power_report_rows(result, &tree.data.nodes, &tree.build.cluster_nodes, options);
                // An edit changes the tree before the next result is ready.
                rows.retain(|row| row.cluster || allocated.contains(&row.node_id) == row.allocated);
                rows
            },
        );
        self.power_report.sync_row_focus(
            |tab: &mut Self| &mut tab.power_report,
            Self::hover_power_row,
            window,
            cx,
        );
    }

    /// The art of the passives of the shown rows.
    fn power_row_icons(&mut self) -> Vec<Option<Arc<RenderImage>>> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let art = tree
            .data
            .art
            .as_deref()
            .map(|art| (art, &*tree.data.pixmaps));
        let sprite_icons = &mut self.sprite_icons;
        let node_of = |row: &PowerReportRow| {
            tree.data
                .nodes
                .get(&row.node_id)
                .or_else(|| tree.build.cluster_nodes.get(&row.node_id))
        };
        self.power_report
            .shown_rows()
            .iter()
            .map(|row| sprite_icons.node(art?, node_of(row)?))
            .collect()
    }

    /// Selects `row`: the tree shows the path to its passive and centers it.
    fn select_power_row(&mut self, row: RowId, cx: &mut Context<Self>) {
        let allocated = self.is_allocated(row.node_id);
        self.power_report.set_focused(row, allocated);
        self.center_on_node(row.node_id, cx);
        self.refresh_hover(cx);
    }

    pub(super) fn hover_power_row(&mut self, hovered: Option<u32>, cx: &mut Context<Self>) {
        if self.power_report.hovered_node() != hovered {
            self.power_report.set_hovered(hovered);
            self.refresh_hover(cx);
        }
    }

    /// Adds the passive of `row` with the path to it, or removes it. A mastery gets the effect of
    /// the row.
    fn toggle_power_row(&mut self, row: RowId, cx: &mut Context<Self>) {
        match row.mastery_effect {
            Some(effect) if !self.is_allocated(row.node_id) => {
                self.allocate_mastery(row.node_id, effect, cx);
            }
            _ => self.handle_node_click(row.node_id, self.alloc_mode, cx),
        }
    }

    fn is_allocated(&self, node_id: u32) -> bool {
        self.tree
            .as_ref()
            .is_some_and(|tree| tree.build.marks.allocated.contains(&node_id))
    }
}
