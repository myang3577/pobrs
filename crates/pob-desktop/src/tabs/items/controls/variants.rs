//! The variant drop-downs of the display item, without labels: version, `PoE` 2 base, variant,
//! and alternate or grouped variants.

use gpui::{Context, Div, ParentElement, Subscription};
use pob_build::VariantSlot;
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::controls::variant_selectors;

use super::ItemControls;
use super::layout::{section, select};
use crate::tabs::items::select::choice::Choice;

/// A variant drop-down.
struct VariantRow {
    slot: VariantSlot,
    choice: Choice<u32>,
    _subscription: Subscription,
}

/// The variant drop-downs of the item.
#[derive(Default)]
pub(super) struct VariantControls {
    rows: Vec<VariantRow>,
}

impl VariantRow {
    fn new(index: usize, slot: VariantSlot, label: &str, cx: &mut Context<ItemControls>) -> Self {
        let (choice, subscription) = Choice::new(
            select(format!("item-variant-{index}"), label.to_owned(), "—", cx),
            move |c: &ItemControls| c.variants.rows.get(index).map(|row| &row.choice),
            move |c: &mut ItemControls, variant, cx| {
                let item_id = c.item_id;
                c.edit(
                    move |session| match slot {
                        VariantSlot::Primary => session.set_item_variant(item_id, variant),
                        _ => session.set_item_variant_slot(item_id, slot, variant),
                    },
                    cx,
                );
            },
            cx,
        );
        Self {
            slot,
            choice,
            _subscription: subscription,
        }
    }
}

impl VariantControls {
    /// Shows the variants of `item`.
    pub(super) fn sync(
        controls: &mut ItemControls,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        let selectors = variant_selectors(&item.controls);
        let same = controls
            .variants
            .rows
            .iter()
            .map(|row| row.slot)
            .eq(selectors.iter().map(|selector| selector.slot));
        if !same {
            controls.variants.rows = selectors
                .iter()
                .enumerate()
                .map(|(index, selector)| VariantRow::new(index, selector.slot, &selector.label, cx))
                .collect();
        }
        for (row, selector) in controls.variants.rows.iter_mut().zip(selectors) {
            let options = selector
                .options
                .into_iter()
                .map(|option| (option.label, option.id))
                .collect();
            row.choice
                .set(options, selector.selected.as_ref(), busy, cx);
        }
    }

    /// The drop-downs, one per row, or nothing for an item without variants.
    pub(super) fn render(&self, cx: &gpui::App) -> Option<Div> {
        if self.rows.is_empty() {
            return None;
        }
        Some(section().children(self.rows.iter().map(|row| row.choice.tagged(cx))))
    }
}
