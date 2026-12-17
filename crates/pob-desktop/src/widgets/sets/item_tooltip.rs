//! Item set hover tooltip showing equipped items in upstream slot order.

use gpui::{AnyElement, App, IntoElement, ParentElement, div};
use pob_core::Game;
use pob_workbench::BuildView;
use pob_workbench::views::items::slots::{compare_slots, slot_label};

use crate::widgets::tooltip_box;

/// Formats the equipped item lines (`"<slot>: <title>"`) for `set_id` in upstream order.
#[must_use]
pub fn item_set_tooltip_lines(build: &BuildView, set_id: u32) -> Vec<String> {
    let Some(slots) = build.sets.item_set_slots.get(&set_id) else {
        return Vec::new();
    };
    let mut entries: Vec<(&str, u32)> = slots
        .iter()
        .map(|(slot, &item_id)| (slot.as_str(), item_id))
        .collect();
    entries.sort_by(|(left, _), (right, _)| compare_slots(build.game, left, right));

    entries
        .into_iter()
        .filter_map(|(slot, item_id)| {
            let item = build.all_items.iter().find(|item| item.id == item_id)?;
            let label = match build.game {
                Game::Poe1 => slot_label(slot),
                Game::Poe2 => slot.to_owned(),
            };
            Some(format!("{label}: {}", item.title))
        })
        .collect()
}

/// Renders the hover tooltip element for item set `set_id`, or `None` when the set has no items.
#[must_use]
pub fn render_item_set_tooltip(build: &BuildView, set_id: u32, cx: &App) -> Option<AnyElement> {
    let lines = item_set_tooltip_lines(build, set_id);
    if lines.is_empty() {
        return None;
    }
    Some(
        tooltip_box(cx)
            .children(lines.into_iter().map(|line| div().child(line)))
            .into_any_element(),
    )
}
