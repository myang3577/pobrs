//! Body sections of the passive node tooltip: socket thresholds, stats, masteries, diffs, path,
//! gold refund cost, `PoE` 2 global node warnings, tips, and notes.

use gpui::{
    AnyElement, Div, Hsla, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px, rgb,
};
use pob_core::tree_annotations::{ThresholdAttribute, TimelessNodeAnnotation};
use pob_session::views::tree::nodes::{MasteryEffectView, NodeChoice, TreeNodeKind, TreeNodeView};
use pob_tree_model::path::GlobalNodeBlock;
use rubigo::Theme;

use super::columns::estimate_block_height;
use super::diffs::{render_diff_blocks, render_gold_section};
use super::{NodeNoteState, PassiveTooltip};
use crate::widgets::colors;

const TRACE_TIP: &str = "Tip: To reach this node by a different path, hold Shift, then trace the path and click this node";
pub(super) const COMPARE_ONLY_NOTICE: &str = "This node is only in the compared build";

/// Applies a timeless jewel annotation to a node view before rendering its header and body.
#[must_use]
pub fn timeless_node(
    node: &TreeNodeView,
    timeless: Option<&TimelessNodeAnnotation>,
) -> TreeNodeView {
    let Some(timeless) = timeless else {
        return node.clone();
    };
    let mut out = node.clone();
    out.name.clone_from(&timeless.display_name);
    if timeless.replaced {
        out.stats.clone_from(&timeless.stats);
        out.unsupported_lines.clear();
    } else {
        out.stats.extend(timeless.stats.iter().cloned());
    }
    out
}

pub(super) fn section(theme: &Theme) -> Div {
    div()
        .mt(px(3.5))
        .pt(px(3.5))
        .border_t_1()
        .border_color(colors::border())
        .line_height(gpui::relative(1.25))
        .text_size(theme.text.small)
}

fn stat_lines(lines: &[String], unsupported: &[usize], prefix: &str) -> Vec<AnyElement> {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            div()
                .when(unsupported.contains(&index), |el| {
                    el.text_color(colors::danger())
                })
                .child(format!("{prefix}{line}"))
                .into_any_element()
        })
        .collect()
}

pub(super) fn render_threshold_lines(
    attributes: &[ThresholdAttribute],
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    if attributes.is_empty() {
        return None;
    }
    let rows = attributes.iter().map(|attr| {
        let (name, tone) = match attr {
            ThresholdAttribute::Strength => ("Strength", "strength"),
            ThresholdAttribute::Dexterity => ("Dexterity", "dexterity"),
            ThresholdAttribute::Intelligence => ("Intelligence", "intelligence"),
        };
        div()
            .flex()
            .gap(px(3.))
            .text_size(theme.text.small)
            .child("Can support")
            .child(
                div()
                    .text_color(colors::tone_color(Some(tone), theme.colors.text))
                    .child(name),
            )
            .child("threshold jewels")
    });
    let height = estimate_block_height(attributes.len());
    Some((height, div().children(rows).into_any_element()))
}

pub(super) fn render_start_distance(distance: u32) -> Option<(f32, AnyElement)> {
    (distance > 0).then(|| {
        (
            estimate_block_height(1),
            div()
                .mt(px(3.5))
                .text_color(rgb(0x4f_d8_eb))
                .text_size(px(11.9))
                .child(format!("Distance to start: {distance}"))
                .into_any_element(),
        )
    })
}

pub(super) fn render_warnings(
    block: Option<&GlobalNodeBlock>,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    let block = block?;
    Some((
        estimate_block_height(3),
        section(theme)
            .child(
                div()
                    .text_color(theme.colors.text)
                    .child(block.warning.clone()),
            )
            .child(
                div()
                    .mt(px(2.))
                    .text_color(theme.colors.text_muted)
                    .text_size(px(10.9))
                    .child(block.tip.clone()),
            )
            .into_any_element(),
    ))
}

const ONLY_WEAPON_SET_WARNING: &str = "This node can only be allocated to a weapon set, but you are not in weapon set allocation mode.";

/// Whether the tooltip warns that a weapon-set-only node cannot be allocated in base mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeaponSetWarning {
    None,
    OutsideWeaponSet,
}

pub(super) fn render_only_weapon_set_warning(
    warning: WeaponSetWarning,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    (warning == WeaponSetWarning::OutsideWeaponSet).then(|| {
        (
            estimate_block_height(2),
            section(theme)
                .text_color(colors::danger())
                .child(ONLY_WEAPON_SET_WARNING)
                .into_any_element(),
        )
    })
}

pub(super) fn render_unlock_warnings(
    missing: &[String],
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    if missing.is_empty() {
        return None;
    }
    let block = section(theme).text_color(colors::warn()).children(
        missing
            .iter()
            .map(|name| div().child(format!("Requires allocation of node: {name}"))),
    );
    Some((
        estimate_block_height(missing.len()),
        block.into_any_element(),
    ))
}

pub(super) fn render_hide_tips(is_socket: bool, theme: &Theme) -> (f32, AnyElement) {
    let tip = section(theme)
        .text_color(theme.colors.text_muted)
        .text_size(px(10.9));
    if is_socket {
        (
            estimate_block_height(1),
            tip.child("Tip: Hold Shift or Ctrl to hide this tooltip.")
                .into_any_element(),
        )
    } else {
        (
            estimate_block_height(2),
            tip.child(div().child("Tip: Hold Ctrl to hide this tooltip."))
                .child(div().child("Tip: Press Ctrl+C to copy this node's text."))
                .into_any_element(),
        )
    }
}

fn render_mastery_options(
    effects: &[MasteryEffectView],
    taken: &[u32],
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    let available: Vec<&MasteryEffectView> = effects
        .iter()
        .filter(|effect| !taken.contains(&effect.id))
        .collect();
    if available.is_empty() {
        return None;
    }
    let line_count: usize = 1 + available
        .iter()
        .map(|e| e.stats.len().max(1))
        .sum::<usize>();
    let mut block = section(theme).child(
        div()
            .text_color(theme.colors.text_muted)
            .child("Available Mastery node options are:"),
    );
    for (idx, effect) in available.iter().enumerate() {
        block = block.child(
            div()
                .when(idx > 0, |el| {
                    el.mt(px(4.))
                        .pt(px(4.))
                        .border_t_1()
                        .border_color(colors::border())
                })
                .children(stat_lines(&effect.stats, &effect.unsupported_lines, "")),
        );
    }
    Some((estimate_block_height(line_count), block.into_any_element()))
}

/// The options of a multiple-choice variant node that has no chosen variant, each with its name
/// and the stats that the node does not show already (`PassiveTreeView:AddNodeTooltip`).
fn render_variant_options(
    tooltip: &PassiveTooltip,
    node: &TreeNodeView,
    theme: &Theme,
) -> Vec<(f32, AnyElement)> {
    let Some(NodeChoice::Variant { variants }) = &node.choice else {
        return Vec::new();
    };
    if tooltip.replaced {
        return Vec::new();
    }
    variants
        .iter()
        .enumerate()
        .map(|(idx, variant)| {
            let stats: Vec<(usize, &String)> = variant.extra_stats(&node.stats).collect();
            let shows_name = variant.name != node.name;
            let mut block = section(theme);
            if idx == 0 {
                block = block.child(
                    div()
                        .mb(px(4.))
                        .text_color(theme.colors.text_muted)
                        .child("Available node options are:"),
                );
            }
            if shows_name {
                block = block.child(
                    div()
                        .text_size(theme.text.size)
                        .text_color(rgb(0xf8_e6_ca))
                        .child(variant.name.clone()),
                );
            }
            let lines = stats.into_iter().map(|(index, line)| {
                div()
                    .when(variant.unsupported_lines.contains(&index), |el| {
                        el.text_color(colors::danger())
                    })
                    .child(line.clone())
            });
            let block = block.children(lines);
            let count = usize::from(idx == 0) + usize::from(shows_name) + variant.stats.len();
            (
                estimate_block_height(count.max(1)),
                block.into_any_element(),
            )
        })
        .collect()
}

fn render_node_stats(
    tooltip: &PassiveTooltip,
    node: &TreeNodeView,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    if node.kind == TreeNodeKind::Mastery && !tooltip.replaced {
        if let (Some(own), Some(compared)) = (
            tooltip.mastery_effect.as_ref(),
            tooltip.compared_mastery_effect.as_ref(),
        ) {
            let mut out = stat_lines(&own.stats, &own.unsupported_lines, "<- ");
            out.extend(stat_lines(
                &compared.stats,
                &compared.unsupported_lines,
                "-> ",
            ));
            let count = own.stats.len() + compared.stats.len();
            return Some((
                estimate_block_height(count),
                div().children(out).into_any_element(),
            ));
        }
        if let Some(effect) = tooltip
            .compared_mastery_effect
            .as_ref()
            .or(tooltip.mastery_effect.as_ref())
        {
            return Some((
                estimate_block_height(effect.stats.len()),
                div()
                    .children(stat_lines(&effect.stats, &effect.unsupported_lines, ""))
                    .into_any_element(),
            ));
        }
        return render_mastery_options(
            &node.mastery_effects,
            &tooltip.taken_mastery_effect_ids,
            theme,
        );
    }
    if node.stats.is_empty() {
        return None;
    }
    Some((
        estimate_block_height(node.stats.len()),
        div()
            .children(stat_lines(&node.stats, &node.unsupported_lines, ""))
            .into_any_element(),
    ))
}

fn render_text_section(text: &[String], color: Hsla, theme: &Theme) -> Option<(f32, AnyElement)> {
    (!text.is_empty()).then(|| {
        (
            estimate_block_height(text.len()),
            section(theme)
                .text_color(color)
                .italic()
                .children(text.iter().map(|line| div().child(line.clone())))
                .into_any_element(),
        )
    })
}

fn render_tattoo_tip(node: &TreeNodeView, theme: &Theme) -> Option<(f32, AnyElement)> {
    if !matches!(node.choice, Some(NodeChoice::Tattoo { .. })) {
        return None;
    }
    let kind = if node.kind == TreeNodeKind::Mastery {
        "runegraft"
    } else {
        "tattoo"
    };
    Some((
        estimate_block_height(1),
        section(theme)
            .text_color(theme.colors.text_muted)
            .text_size(px(10.9))
            .child(format!("Tip: Right click to edit the {kind} for this node"))
            .into_any_element(),
    ))
}

fn render_path_section(
    path_length: usize,
    without_path: bool,
    traced_nodes: Option<usize>,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    if let Some(traced) = traced_nodes {
        return Some((
            estimate_block_height(1),
            div()
                .mt(px(3.5))
                .text_color(rgb(0x4f_d8_eb))
                .text_size(px(11.9))
                .child(format!("{traced} nodes in trace path"))
                .into_any_element(),
        ));
    }
    (path_length > 0).then(|| {
        let lines = if path_length > 1 { 3 } else { 1 };
        (
            estimate_block_height(lines),
            div()
                .mt(px(3.5))
                .text_color(rgb(0x4f_d8_eb))
                .text_size(px(11.9))
                .child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(format!("{path_length} points to node"))
                        .when(without_path, |el| {
                            el.child(
                                div()
                                    .text_color(theme.colors.text_muted)
                                    .child("(Can be allocated without pathing to it)"),
                            )
                        }),
                )
                .when(path_length > 1, |el| {
                    el.child(
                        section(theme)
                            .text_color(theme.colors.text_muted)
                            .text_size(px(10.9))
                            .child(TRACE_TIP),
                    )
                })
                .into_any_element(),
        )
    })
}

fn render_note_lines(note: &NodeNoteState, theme: &Theme) -> Option<(f32, AnyElement)> {
    let NodeNoteState::Supported(note_text) = note else {
        return None;
    };
    let mut block = section(theme).child(
        div()
            .text_color(theme.colors.text_muted)
            .text_size(px(10.9))
            .child("Right-click to add a build note (PoE2 .build export)"),
    );
    let mut lines = 1;
    if let Some(text) = note_text {
        lines += 1 + text.lines().count().max(1);
        block = block.child(
            div()
                .mt(px(2.))
                .text_color(theme.colors.text)
                .child(format!("Note: {text}")),
        );
    }
    Some((estimate_block_height(lines), block.into_any_element()))
}

pub(super) fn render_compare_only_notice(theme: &Theme) -> (f32, AnyElement) {
    (
        estimate_block_height(1),
        section(theme)
            .text_color(colors::tone_color(Some("dexterity"), theme.colors.text))
            .child(COMPARE_ONLY_NOTICE)
            .into_any_element(),
    )
}

fn push_node_text_blocks(
    blocks: &mut Vec<(f32, AnyElement)>,
    tooltip: &PassiveTooltip,
    node: &TreeNodeView,
    theme: &Theme,
) {
    let flavor_color: Hsla = rgb(0xaf_60_25).into();
    let reminder_color: Hsla = rgb(0xa0_a0_80).into();
    if let Some(b) = render_node_stats(tooltip, node, theme) {
        blocks.push(b);
    }
    if !tooltip.compare_only {
        blocks.extend(render_variant_options(tooltip, node, theme));
    }
    if let Some(b) = render_text_section(&node.reminder_text, reminder_color, theme) {
        blocks.push(b);
    }
    if let Some(b) = render_text_section(&node.flavor_text, flavor_color, theme) {
        blocks.push(b);
    }
}

/// Builds the ordered body blocks `(estimated_height, element)` of a regular passive node tooltip.
pub(super) fn build_body_blocks(
    tooltip: &PassiveTooltip,
    node: &TreeNodeView,
    theme: &Theme,
) -> Vec<(f32, AnyElement)> {
    let mut blocks = Vec::new();
    if tooltip.compare_only {
        push_node_text_blocks(&mut blocks, tooltip, node, theme);
        blocks.push(render_compare_only_notice(theme));
        return blocks;
    }
    if let Some(b) = render_threshold_lines(&tooltip.threshold_attributes, theme) {
        blocks.push(b);
    }
    if let Some(b) = render_start_distance(tooltip.start_distance) {
        blocks.push(b);
    }
    push_node_text_blocks(&mut blocks, tooltip, node, theme);
    if let Some(b) = render_tattoo_tip(node, theme) {
        blocks.push(b);
    }
    blocks.extend(render_diff_blocks(tooltip, theme));
    if let Some(b) = render_path_section(
        tooltip.path_length,
        tooltip.without_path,
        tooltip.traced_nodes,
        theme,
    ) {
        blocks.push(b);
    }
    if let Some(b) = render_gold_section(
        tooltip.preview.as_ref(),
        tooltip.gold_per_point,
        node.ascendancy,
        theme,
    ) {
        blocks.push(b);
    }
    if let Some(b) = render_warnings(tooltip.global_block.as_ref(), theme) {
        blocks.push(b);
    }
    if let Some(b) = render_only_weapon_set_warning(tooltip.only_weapon_set_warning, theme) {
        blocks.push(b);
    }
    if let Some(b) = render_unlock_warnings(&tooltip.missing_unlock_nodes, theme) {
        blocks.push(b);
    }
    blocks.push(render_hide_tips(node.kind == TreeNodeKind::Socket, theme));
    if let Some(b) = render_note_lines(&tooltip.note, theme) {
        blocks.push(b);
    }
    blocks
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
