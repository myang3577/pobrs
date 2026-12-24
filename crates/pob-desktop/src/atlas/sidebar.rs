//! The summary panel at the right of the atlas tree: the points of each tree (`PoE` 2), and the
//! totals. The totals show the summed stats (flat for `PoE` 1, grouped by tree for `PoE` 2), with
//! their numbers in the value color, and the allocated keystones of the active loadout. A tree
//! with Atlas Masters (`PoE` 2) adds the `Masters` tab. The links are at the end.

use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, HighlightStyle, Hsla, IntoElement,
    ParentElement, Styled, StyledText, div, prelude::*, px,
};
use pob_build::atlas::planner::{AtlasPoints, AtlasStatLine, AtlasStatTotals, AtlasTreePoints};
use rubigo::{Tab, Tabs, Theme};

use super::ToggleAtlasPanel;
use super::labels::{
    atlas_tree_color, atlas_tree_name, atlas_tree_slug, number_ranges, points_label,
};
use super::workspace::AtlasWorkspace;
use crate::rail::{Page, ToolId};
use crate::tabs::tree::interaction::keys::{ClearPointer, PANEL_CONTEXT};
use crate::tabs::tree::toolbar::panel::{PANEL_PADDING, panel_frame, panel_heading};
use crate::widgets::colors;

/// A tab of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SidebarTab {
    /// The summed stats and the keystones.
    Totals,
    /// The Atlas Masters and their keystones (`PoE` 2).
    Masters,
}

impl AtlasWorkspace {
    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let snapshot = self.controller.read(cx).snapshot();
        let totals = snapshot.map_or_default(|snap| snap.totals.clone());
        // A tree without Atlas Masters has a Master budget of 0.
        let master_points = snapshot
            .map(|snap| snap.master_points)
            .filter(|points| points.budget > 0);
        let tab = if master_points.is_some() {
            self.sidebar_tab
        } else {
            SidebarTab::Totals
        };
        let body = match tab {
            SidebarTab::Totals => {
                render_totals_body(&totals, master_points.is_none(), cx).into_any_element()
            }
            SidebarTab::Masters => self.render_masters_body(cx).into_any_element(),
        };
        let heading = panel_heading(
            ToolId::Atlas.icon(),
            Page::Atlas.hue(),
            "Summary",
            "atlas-panel-close",
            "Close summary",
            |_, window, cx| window.dispatch_action(Box::new(ToggleAtlasPanel), cx),
            cx,
        );
        panel_frame("atlas-sidebar", cx)
            .key_context(PANEL_CONTEXT)
            .on_action(cx.listener(|this, _: &ClearPointer, _, cx| {
                this.clear_search_and_pointer(cx);
            }))
            .pt(PANEL_PADDING)
            .child(heading.flex_none().px(PANEL_PADDING))
            .children(self.render_tree_pills(cx))
            .when_some(master_points, |el, points| {
                el.child(render_tabs(tab, points, cx))
            })
            .child(body)
            .child(self.render_links_footer(cx))
    }

    /// The points of each tree when the atlas has sub-trees (`PoE` 2). A click on a tree shows it
    /// on the canvas.
    fn render_tree_pills(&self, cx: &Context<Self>) -> Option<Div> {
        let snapshot = self.controller.read(cx).snapshot()?;
        if snapshot.tree_points.len() <= 1 {
            return None;
        }
        let focused = self.focused_tree;
        let pills = snapshot
            .tree_points
            .iter()
            .map(|entry| Self::render_tree_pill(entry, focused == Some(entry.root), cx));
        Some(
            div()
                .debug_selector(|| "atlas-tree-pills".to_owned())
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .px(PANEL_PADDING)
                .children(pills),
        )
    }

    fn render_tree_pill(
        entry: &AtlasTreePoints,
        is_focused: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let root = entry.root;
        let name = atlas_tree_name(entry.name.as_deref()).to_owned();
        let slug = atlas_tree_slug(entry.subtree_id.as_deref());
        let dot_color = atlas_tree_color(entry.subtree_id.as_deref());
        let count_color = if entry.points.is_over_budget() {
            theme.colors.danger
        } else if entry.points.used > 0 {
            theme.colors.text
        } else {
            theme.colors.text_muted
        };
        let selector = format!("atlas-pill-{slug}");
        div()
            .id(ElementId::Name(selector.clone().into()))
            .debug_selector(move || selector.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(3.))
            .rounded(theme.border.radius)
            .bg(theme.controls.button.bg.normal)
            .border_1()
            .border_color(if is_focused {
                theme.colors.text
            } else {
                theme.colors.hairline
            })
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.button.bg.hover))
            .text_size(theme.text.compact)
            .text_color(theme.colors.text)
            .on_click(cx.listener(move |this, _, _, cx| this.fit_tree(root, cx)))
            .child(div().size(px(8.)).rounded_full().bg(dot_color))
            .child(name)
            .child(
                div()
                    .text_color(count_color)
                    .child(points_label(entry.points)),
            )
    }
}

/// The `Totals` and `Masters <used> / <budget>` tabs.
fn render_tabs(
    selected: SidebarTab,
    master_points: AtlasPoints,
    cx: &Context<AtlasWorkspace>,
) -> impl IntoElement {
    let tab = |id: &'static str, label: String, tab: SidebarTab| {
        Tab::new(id, label)
            .selected(selected == tab)
            .on_click(cx.listener(move |this, _, _, cx| this.show_sidebar_tab(tab, cx)))
    };
    Tabs::new("atlas-sidebar-tabs")
        .flex_none()
        .mx(PANEL_PADDING)
        .child(tab(
            "atlas-tab-totals",
            "Totals".to_owned(),
            SidebarTab::Totals,
        ))
        .child(tab(
            "atlas-tab-masters",
            format!("Masters {}", points_label(master_points)),
            SidebarTab::Masters,
        ))
}

/// Scrollable Totals and Keystones body of the sidebar. The `Totals` heading shows when no tab
/// names the body.
fn render_totals_body(
    totals: &AtlasStatTotals,
    show_heading: bool,
    cx: &Context<AtlasWorkspace>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let heading = |text: &'static str| {
        div()
            .pt(px(4.))
            .text_size(theme.text.size)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text)
            .child(text)
    };
    let empty = |text: &'static str| div().text_color(theme.colors.text_muted).child(text);
    let stat_rows = if totals.by_tree.len() > 1 {
        render_grouped_stats(totals, cx)
    } else {
        render_flat_stats(&totals.stats)
    };
    let keystones = render_keystone_rows(totals);

    div()
        .id("atlas-sidebar-body")
        .flex()
        .flex_1()
        .flex_col()
        .min_h_0()
        .gap(px(4.))
        .px(PANEL_PADDING)
        .pb(PANEL_PADDING)
        .overflow_y_scroll()
        .text_size(theme.text.compact)
        .text_color(theme.colors.text_muted)
        .when(show_heading, |el| el.child(heading("Totals")))
        .when(stat_rows.is_empty(), |el| {
            el.child(empty("No allocated stats."))
        })
        .children(stat_rows)
        .child(heading("Keystones"))
        .when(keystones.is_empty(), |el| {
            el.child(empty("No allocated keystones."))
        })
        .children(keystones)
}

fn stat_line_row(index: usize, line: &AtlasStatLine) -> AnyElement {
    let value = HighlightStyle {
        color: Some(colors::stat_value()),
        ..HighlightStyle::default()
    };
    let numbers = number_ranges(&line.text)
        .into_iter()
        .map(|range| (range, value));
    div()
        .debug_selector(move || format!("atlas-total-{index}"))
        .child(StyledText::new(line.text.clone()).with_highlights(numbers))
        .into_any_element()
}

fn render_flat_stats(stats: &[AtlasStatLine]) -> Vec<AnyElement> {
    stats
        .iter()
        .enumerate()
        .map(|(index, line)| stat_line_row(index, line))
        .collect()
}

fn render_grouped_stats(totals: &AtlasStatTotals, cx: &Context<AtlasWorkspace>) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    let mut index = 0usize;
    for group in &totals.by_tree {
        if group.stats.is_empty() {
            continue;
        }
        let slug = atlas_tree_slug(group.subtree_id.as_deref());
        let label = atlas_tree_name(group.name.as_deref()).to_owned();
        let dot = atlas_tree_color(group.subtree_id.as_deref());
        rows.push(
            group_heading(format!("atlas-total-group-{slug}"), Some(dot), label, cx)
                .into_any_element(),
        );
        for line in &group.stats {
            rows.push(stat_line_row(index, line));
            index += 1;
        }
    }
    for master in totals
        .masters
        .iter()
        .filter(|master| !master.stats.is_empty())
    {
        rows.push(
            group_heading(
                format!("atlas-total-group-master-{}", master.master_id),
                None,
                master.master_name.clone(),
                cx,
            )
            .into_any_element(),
        );
        for line in &master.stats {
            rows.push(stat_line_row(index, line));
            index += 1;
        }
    }
    rows
}

fn group_heading(
    selector: String,
    dot: Option<Hsla>,
    label: String,
    cx: &Context<AtlasWorkspace>,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .items_center()
        .gap(px(6.))
        .pt(px(8.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.text)
        .when_some(dot, |el, color| {
            el.child(div().size(px(8.)).rounded_full().bg(color))
        })
        .child(label)
}

fn render_keystone_rows(totals: &AtlasStatTotals) -> Vec<AnyElement> {
    let mut rows: Vec<AnyElement> = totals
        .keystones
        .iter()
        .map(|keystone| {
            div()
                .text_color(colors::warn())
                .font_weight(FontWeight::SEMIBOLD)
                .child(keystone.name.clone())
                .into_any_element()
        })
        .collect();
    for master in &totals.masters {
        for keystone in &master.keystones {
            rows.push(
                div()
                    .debug_selector({
                        let id = keystone.id.clone();
                        move || format!("atlas-master-keystone-{id}")
                    })
                    .text_color(colors::warn())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{} ({})", keystone.name, master.master_name))
                    .into_any_element(),
            );
        }
    }
    rows
}
