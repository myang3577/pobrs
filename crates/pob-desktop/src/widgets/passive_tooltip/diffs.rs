//! Stat-difference preview blocks and gold refund cost formatting for [`PassiveTooltip`].

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};
use pob_build::NodeDiffPreview;
use rubigo::Theme;

use super::PassiveTooltip;
use super::body::section;
use super::columns::estimate_block_height;
use crate::widgets::stat_deltas::{format_thousands, gold, render_stat_diff_section};

const ASCENDANCY_GOLD_FACTOR: u64 = 5;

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
        let text = if preview.allocated {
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
    if tooltip.show_diffs && !sections.is_empty() {
        push_diff_sections(&sections, tooltip.preview.as_ref(), theme, &mut blocks);
    }
    let ctrl_d_tip = if tooltip.show_diffs {
        "Tip: Press Ctrl+D to disable the display of stat differences."
    } else {
        "Tip: Press Ctrl+D to enable the display of stat differences."
    };
    blocks.push((
        estimate_block_height(1),
        section(theme)
            .text_color(theme.colors.text_muted)
            .text_size(px(10.9))
            .child(ctrl_d_tip)
            .into_any_element(),
    ));
    blocks
}

/// Computes the gold cost and refunded node count for an unallocation preview.
#[must_use]
pub fn gold_refund(
    preview: Option<&NodeDiffPreview>,
    gold_per_point: u32,
    ascendancy: bool,
) -> Option<(usize, u64)> {
    let preview = preview?;
    if preview.allocated || gold_per_point == 0 {
        return None;
    }
    let count = preview.removed_nodes.len().max(1);
    let factor = if ascendancy {
        ASCENDANCY_GOLD_FACTOR
    } else {
        1
    };
    let price = count as u64 * u64::from(gold_per_point) * factor;
    Some((count, price))
}

pub(super) fn render_gold_section(
    preview: Option<&NodeDiffPreview>,
    gold_per_point: u32,
    ascendancy: bool,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    let (count, price) = gold_refund(preview, gold_per_point, ascendancy)?;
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
