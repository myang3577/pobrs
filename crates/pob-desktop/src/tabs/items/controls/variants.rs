//! The variant drop-downs of an item: version, `PoE` 2 base, variant, and alternate or grouped
//! variants. The Gear page and the Database page show them.

use gpui::{App, Context, Div, Subscription, px};
use pob_build::VariantSlot;
use pob_session::views::items::crafting::controls::VariantSelector;

use super::layout::select_with;
use crate::tabs::items::select::choice::Choice;

/// A variant drop-down.
struct VariantRow {
    slot: VariantSlot,
    choice: Choice<u32>,
    _subscription: Subscription,
}

/// The variant drop-downs of the item.
#[derive(Default)]
pub(crate) struct VariantControls {
    rows: Vec<VariantRow>,
}

/// The view `V` that has the drop-downs.
pub(crate) struct VariantOwner<V: 'static> {
    pub(crate) controls: fn(&V) -> Option<&VariantControls>,
    /// What the view does with a chosen variant.
    pub(crate) choose: fn(&mut V, VariantSlot, u32, &mut Context<V>),
    /// The widest that the longest option makes a drop-down.
    pub(crate) max_width: f32,
}

impl VariantRow {
    fn new<V: 'static>(
        index: usize,
        (slot, label): (VariantSlot, &str),
        owner: &'static VariantOwner<V>,
        cx: &mut Context<V>,
    ) -> Self {
        let (choice, subscription) = Choice::new(
            select_with(
                format!("item-variant-{index}"),
                label.to_owned(),
                "—",
                |select, _| select.fit_widest_option(px(owner.max_width)),
                cx,
            ),
            move |view: &V| Some(&(owner.controls)(view)?.rows.get(index)?.choice),
            move |view: &mut V, variant, cx| (owner.choose)(view, slot, variant, cx),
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
    /// Shows `selectors` in the view `V` that owns the drop-downs.
    pub(crate) fn sync<V: 'static>(
        &mut self,
        selectors: Vec<VariantSelector>,
        disabled: bool,
        owner: &'static VariantOwner<V>,
        cx: &mut Context<V>,
    ) {
        let slots = self.rows.iter().map(|row| row.slot);
        if !slots.eq(selectors.iter().map(|selector| selector.slot)) {
            self.rows = selectors
                .iter()
                .enumerate()
                .map(|(index, selector)| {
                    VariantRow::new(index, (selector.slot, &selector.label), owner, cx)
                })
                .collect();
        }
        for (row, selector) in self.rows.iter_mut().zip(selectors) {
            let options = selector
                .options
                .into_iter()
                .map(|option| (option.label, option.id))
                .collect();
            row.choice
                .set(options, selector.selected.as_ref(), disabled, cx);
        }
    }

    /// The drop-downs, each with its slot. Empty for an item without variants.
    pub(crate) fn drop_downs(&self, cx: &App) -> Vec<(VariantSlot, Div)> {
        let rows = self.rows.iter();
        rows.map(|row| (row.slot, row.choice.tagged(cx))).collect()
    }
}
