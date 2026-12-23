//! Stat-difference preview blocks and gold refund cost formatting for [`PassiveTooltip`].

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};
use pob_build::NodeDiffPreview;
use rubigo::Theme;

use super::PassiveTooltip;
use super::body::section;
use super::columns::estimate_block_height;
use crate::widgets::stat_deltas::{format_thousands, gold, render_stat_diff_section};

/// Computes the `(heading, preview)` sections to display for a node diff preview.
#[must_use]
pub fn diff_sections<'a>(
    preview: Option<&'a NodeDiffPreview>,
    alone: Option<&'a NodeDiffPreview>,
    path_length: usize,
) -> Vec<(&'static str, &'a NodeDiffPreview)> {
    let Some(preview) = preview else {
        return Vec::new();
    };
    if preview.granted {
        return vec![(
            "This node is granted by an item. Removing it will give you",
            preview,
        )];
    }
    if preview.allocated {
        if path_length > 1 {
            let mut out = Vec::new();
            if let Some(alone) = alone {
                out.push(("Allocating this node will give you", alone));
            }
            out.push((
                "Allocating this node and all nodes leading to it will give you",
                preview,
            ));
            out
        } else {
            vec![("Allocating this node will give you", preview)]
        }
    } else {
        let mut out = vec![(
            "Unallocating this node will give you",
            alone.unwrap_or(preview),
        )];
        if preview.removed_nodes.len() > 1 {
            out.push((
                "Unallocating this node and all nodes depending on it will give you",
                preview,
            ));
        }
        out
    }
}

fn push_diff_sections(
    sections: &[(&'static str, &NodeDiffPreview)],
    preview: Option<&NodeDiffPreview>,
    theme: &Theme,
    blocks: &mut Vec<(f32, AnyElement)>,
) {
    let any_delta = sections.iter().any(|(_, diff)| !diff.deltas.is_empty());
    if any_delta {
        for (heading, diff) in sections {
            if let Some(el) = render_stat_diff_section(heading, &diff.deltas, theme) {
                blocks.push((
                    estimate_block_height(1 + diff.deltas.len()),
                    el.into_any_element(),
                ));
            }
        }
        return;
    }
    if let Some(preview) = preview {
        let text = if preview.granted {
            "This node is granted by an item. Removing it will cause no changes"
        } else if preview.allocated {
            "No changes from allocating this node."
        } else {
            "No changes from unallocating this node."
        };
        blocks.push((
            estimate_block_height(1),
            section(theme)
                .text_color(theme.colors.text_muted)
                .child(text)
                .into_any_element(),
        ));
    }
}

pub(super) fn render_diff_blocks(
    tooltip: &PassiveTooltip,
    theme: &Theme,
) -> Vec<(f32, AnyElement)> {
    let mut blocks = Vec::new();
    let sections = diff_sections(
        tooltip.preview.as_ref(),
        tooltip.alone.as_ref(),
        tooltip.path_length,
    );
    if !sections.is_empty() {
        push_diff_sections(&sections, tooltip.preview.as_ref(), theme, &mut blocks);
    }
    blocks
}

/// Computes the refunded node count and the gold cost for an unallocation preview, at the price
/// `gold_per_node` of one node.
#[must_use]
pub fn gold_refund(preview: Option<&NodeDiffPreview>, gold_per_node: u32) -> Option<(usize, u64)> {
    let preview = preview?;
    if preview.allocated || preview.granted || gold_per_node == 0 {
        return None;
    }
    let count = preview.removed_nodes.len().max(1);
    let price = count as u64 * u64::from(gold_per_node);
    Some((count, price))
}

pub(super) fn render_gold_section(
    preview: Option<&NodeDiffPreview>,
    gold_per_node: u32,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    let (count, price) = gold_refund(preview, gold_per_node)?;
    let formatted = format!("{} Gold", format_thousands(price));
    let mut block = section(theme);
    if count > 1 {
        block = block
            .child(div().text_color(theme.colors.text).child(format!(
                "{count} points gained from unallocating these nodes"
            )))
            .child(
                div()
                    .flex()
                    .gap(px(3.))
                    .child(div().text_color(gold()).child(formatted))
                    .child("required to unallocate these nodes"),
            );
        Some((estimate_block_height(2), block.into_any_element()))
    } else {
        block = block.child(
            div()
                .flex()
                .gap(px(3.))
                .child(div().text_color(gold()).child(formatted))
                .child("required to unallocate this node"),
        );
        Some((estimate_block_height(1), block.into_any_element()))
    }
}

#[cfg(test)]
mod tests {
    use pob_build::{AllocationCounts, NodeDiffPreview, PreviewStatDelta};

    use super::{diff_sections, gold_refund};

    fn preview(allocated: bool, granted: bool) -> NodeDiffPreview {
        NodeDiffPreview {
            node_id: 2,
            allocated,
            granted,
            deltas: vec![PreviewStatDelta {
                stat: "Life".to_owned(),
                before: 100.0,
                after: 80.0,
                delta: -20.0,
                line: "-20 Total Life".to_owned(),
                improved: false,
            }],
            removed_nodes: Vec::new(),
        }
    }

    #[test]
    fn granted_node_uses_item_granted_heading_and_has_no_gold_refund() {
        let granted = preview(false, true);
        let sections = diff_sections(Some(&granted), None, 5);
        assert_eq!(sections.len(), 1);
        assert_eq!(
            sections[0].0,
            "This node is granted by an item. Removing it will give you"
        );
        assert_eq!(gold_refund(Some(&granted), 100), None);

        let unalloc = preview(false, false);
        assert_eq!(gold_refund(Some(&unalloc), 100), Some((1, 100)));
    }

    #[test]
    fn ascendancy_refund_uses_the_ascendancy_price() {
        let counts = AllocationCounts {
            gold_per_point: 100,
            gold_per_ascendancy_point: 300,
            ..AllocationCounts::default()
        };
        let mut unalloc = preview(false, false);
        unalloc.removed_nodes = vec![2, 3];
        let refund = |ascendancy| gold_refund(Some(&unalloc), counts.gold_per_node(ascendancy));
        assert_eq!(refund(false), Some((2, 200)));
        assert_eq!(refund(true), Some((2, 600)));
    }
}
