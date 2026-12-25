//! Warning, tip, note, and compare-only notice blocks of [`super::PassiveTooltip`].

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};
use pob_session::views::tree::nodes::{NodeChoice, TreeNodeKind, TreeNodeView};
use pob_tree_model::path::GlobalNodeBlock;
use rubigo::Theme;

use super::NodeNoteState;
use super::body::section;
use super::columns::estimate_block_height;
use crate::widgets::colors;
use crate::widgets::context_menu::platform_keys;

pub(super) const COMPARE_ONLY_NOTICE: &str = "Only in the other build";
const ONLY_WEAPON_SET_WARNING: &str = "This node can only be allocated to a weapon set, but you are not in weapon set allocation mode.";
const QUEST_FLAG_WARNING: &str =
    "This node depends on a quest and may have special requirements in the game.";

/// Whether the tooltip warns that a weapon-set-only node cannot be allocated in base mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeaponSetWarning {
    None,
    OutsideWeaponSet,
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
                    .text_size(px(12.5))
                    .child(block.tip.clone()),
            )
            .into_any_element(),
    ))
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

pub(super) fn render_quest_flag_warning(
    node: &TreeNodeView,
    theme: &Theme,
) -> Option<(f32, AnyElement)> {
    node.quest_flag.then(|| {
        (
            estimate_block_height(2),
            section(theme)
                .text_color(colors::warn())
                .child(QUEST_FLAG_WARNING)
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
        .text_size(px(12.5));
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
                .child(div().child(platform_keys("Tip: Press Mod+C to copy this node's text.")))
                .into_any_element(),
        )
    }
}

pub(super) fn render_tattoo_tip(node: &TreeNodeView, theme: &Theme) -> Option<(f32, AnyElement)> {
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
            .text_size(px(12.5))
            .child(format!("Tip: Right click to edit the {kind} for this node"))
            .into_any_element(),
    ))
}

pub(super) fn render_note_lines(note: &NodeNoteState, theme: &Theme) -> Option<(f32, AnyElement)> {
    let NodeNoteState::Supported(note_text) = note else {
        return None;
    };
    let mut block = section(theme).child(
        div()
            .text_color(theme.colors.text_muted)
            .text_size(px(12.5))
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

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
