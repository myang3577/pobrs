//! Hover tooltips for the `PoE` 1 `Socketed in:` dropdown and its options
//! (`PathOfBuilding/src/Classes/SkillsTab.lua:189-203`).

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Styled, div,
    prelude::*,
};
use pob_session::views::skill_views::display::POE1_GROUP_SLOTS;
use rubigo::{Select, SelectEntry};

use crate::assets::item_art::card_manifests;
use crate::session::SessionController;
use crate::widgets::item_card::ItemCardView;
use crate::widgets::tooltip_box;

/// Lines of the help tooltip shown on the closed `Socketed in:` dropdown and its `None` option.
const SOCKETED_IN_HELP_LINES: [&str; 2] = [
    "Select the item in which this skill is socketed.",
    "This will allow the skill to benefit from modifiers on the item that affect socketed gems.",
];

/// Combined help text for `TextTooltip` on the closed `Socketed in:` dropdown.
pub(super) const SOCKETED_IN_HELP: &str = "Select the item in which this skill is socketed.\n\
    This will allow the skill to benefit from modifiers on the item that affect socketed gems.";

/// Creates the `PoE` 1 `Socketed in:` dropdown with option hover item tooltips.
pub(super) fn create_slot_select<V: 'static>(
    session: &Entity<SessionController>,
    cx: &mut Context<V>,
) -> (Entity<Select>, Rc<RefCell<Vec<String>>>) {
    let slot_values = Rc::new(RefCell::new(
        POE1_GROUP_SLOTS
            .iter()
            .map(|&(val, _)| val.to_owned())
            .collect::<Vec<_>>(),
    ));
    let slot_entries: Vec<SelectEntry> = POE1_GROUP_SLOTS
        .iter()
        .map(|&(_, label)| SelectEntry::option(label))
        .collect();
    let tooltip_slots = Rc::clone(&slot_values);
    let tooltip_session = session.clone();
    let select = cx.new(|cx| {
        Select::new("skill-group-slot", slot_entries, cx)
            .aria_label("Socketed in:")
            .compact()
            .option_tooltip(move |index, _, cx| {
                render_slot_option_tooltip(index, &tooltip_slots, &tooltip_session, cx)
            })
    });
    (select, slot_values)
}

/// Tooltip shown beside the open `Socketed in:` dropdown when an option is highlighted.
fn render_slot_option_tooltip(
    index: usize,
    slot_values: &Rc<RefCell<Vec<String>>>,
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<AnyElement> {
    let slot_name = slot_values.borrow().get(index)?.clone();
    if slot_name.is_empty() {
        return Some(
            tooltip_box(cx)
                .debug_selector(|| "socketed-in-help-tooltip".to_owned())
                .flex()
                .flex_col()
                .children(SOCKETED_IN_HELP_LINES.map(|line| div().child(line)))
                .into_any_element(),
        );
    }
    let session = session.read(cx);
    let build = session.build()?;
    let Some(item) = build.items.iter().find(|item| item.slot == slot_name) else {
        return Some(
            tooltip_box(cx)
                .debug_selector(|| "socketed-in-empty-tooltip".to_owned())
                .child("No item is equipped in this slot.")
                .into_any_element(),
        );
    };
    let item = build.all_items.iter().find(|entry| entry.id == item.id)?;
    let card = build.item_cards.get(&item.id).cloned();
    let (manifest, art) = card_manifests(session.build_session(), build.game, item.into());
    Some(
        ItemCardView::new(item.raw.clone(), card)
            .id("socketed-in-item-card")
            .base(
                item.craft_state.base_name.clone(),
                item.craft_state.base_lines.clone(),
            )
            .manifest(manifest)
            .item_art(art)
            .into_any_element(),
    )
}
