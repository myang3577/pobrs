//! The sidebar of the atlas tree window. Its Totals show the summed stats (flat for `PoE` 1,
//! grouped by tree for `PoE` 2), with their numbers in the value color, and the allocated
//! keystones of the active loadout. A tree with Atlas Masters (`PoE` 2) adds the `Masters` tab.

use gpui::{
    AnyElement, Context, Div, FontWeight, HighlightStyle, Hsla, IntoElement, ParentElement, Styled,
    StyledText, div, prelude::*, px,
};
use pob_build::atlas::planner::{AtlasPoints, AtlasStatLine, AtlasStatTotals};
use rubigo::{Tab, Tabs, Theme};

use super::labels::{
    atlas_tree_color, atlas_tree_name, atlas_tree_slug, number_ranges, points_label,
};
use super::workspace::AtlasWorkspace;
use crate::widgets::colors;

/// The width of the sidebar.
const SIDEBAR_WIDTH_PX: f32 = 300.;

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
        let theme = Theme::get(cx);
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
        div()
            .id("atlas-sidebar")
            .debug_selector(|| "atlas-sidebar".to_owned())
            .flex()
            .flex_none()
            .flex_col()
            .w(px(SIDEBAR_WIDTH_PX))
            .min_h_0()
            .bg(theme.colors.surface)
            .border_r_1()
            .border_color(theme.colors.hairline)
            .when_some(master_points, |el, points| {
                el.child(render_tabs(tab, points, cx))
            })
            .child(body)
            .child(self.render_links_footer(cx))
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
        .mx(px(10.))
        .mt(px(8.))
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
        .p(px(10.))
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
        let label = atlas_tree_name(group.name.as_deref()).to_ascii_uppercase();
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
                master.master_name.to_ascii_uppercase(),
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
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.text_muted)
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
