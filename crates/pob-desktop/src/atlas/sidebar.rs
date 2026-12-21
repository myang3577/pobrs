//! The totals sidebar of the atlas tree window: the summed stats (flat for `PoE` 1, grouped by
//! tree for `PoE` 2), with their numbers in the value color, and the allocated keystones of the
//! active loadout.

use gpui::{
    AnyElement, Context, Div, FontWeight, HighlightStyle, Hsla, IntoElement, ParentElement, Styled,
    StyledText, div, prelude::*, px,
};
use pob_build::atlas::planner::{AtlasStatLine, AtlasStatTotals};
use rubigo::Theme;

use super::labels::{atlas_tree_color, atlas_tree_name, atlas_tree_slug, number_ranges};
use super::workspace::AtlasWorkspace;
use crate::widgets::colors;

/// The width of the sidebar.
const SIDEBAR_WIDTH_PX: f32 = 300.;

impl AtlasWorkspace {
    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let totals = self
            .controller
            .read(cx)
            .snapshot()
            .map_or_default(|snap| snap.totals.clone());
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
            .child(render_totals_body(&totals, cx))
            .child(self.render_links_footer(cx))
    }
}

/// Scrollable Totals and Keystones body of the sidebar.
fn render_totals_body(totals: &AtlasStatTotals, cx: &Context<AtlasWorkspace>) -> impl IntoElement {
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
        .child(heading("Totals"))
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
    if let Some(master) = &totals.master
        && !master.stats.is_empty()
    {
        rows.push(
            group_heading(
                "atlas-total-group-master".to_owned(),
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
        .text_size(px(11.))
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
    if let Some(master) = &totals.master {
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
