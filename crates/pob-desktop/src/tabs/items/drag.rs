//! Items dragged across the Gear page: from the slots, the shared items, and the upgrades onto
//! slots and the shared items.

use std::sync::Arc;

use gpui::{App, AppContext, Context, Entity, Pixels, Point, SharedString, Window};
use pob_session::views::items::BuildItemView;
use pob_session::views::items::database::{CatalogItem, SlotRules, catalog_item_matches_slot};

use crate::widgets::sets::DragGhost;

/// A dragged item.
#[derive(Debug, Clone)]
pub(crate) enum DraggedItem {
    /// An item of the build. It moves.
    Pool {
        /// Item ID.
        id: u32,
        /// Name in the list.
        name: String,
        /// Slots that accept it.
        slots: Vec<String>,
    },
    /// An item of a database. It copies.
    Catalog {
        /// What decides the slots that accept it.
        rules: SlotRules,
        /// The item.
        item: Arc<CatalogItem>,
    },
    /// A shared item. It copies.
    Shared {
        /// Name in the list.
        name: String,
        /// Item text.
        raw: String,
        /// Slots of the build that accept it.
        slots: Vec<String>,
    },
    /// A result of the trade search. It copies.
    Trade {
        /// Name in the list.
        name: String,
        /// Item text.
        raw: String,
        /// Slots of the build that accept it.
        slots: Vec<String>,
    },
}

impl DraggedItem {
    /// The drag of build item `item`.
    pub(crate) fn of_build(item: &BuildItemView) -> Self {
        Self::Pool {
            id: item.id,
            name: item.name.clone(),
            slots: item.compatible_slots.clone(),
        }
    }

    /// The name that the drag shows under the pointer.
    fn label(&self) -> SharedString {
        match self {
            Self::Pool { name, .. } | Self::Shared { name, .. } | Self::Trade { name, .. } => {
                name.clone().into()
            }
            Self::Catalog { item, .. } => item.name.clone().into(),
        }
    }

    /// Whether equipment slot `slot` accepts the item. Items from outside the build need
    /// `can_add`.
    pub(crate) fn fits_slot(&self, slot: &str, can_add: bool) -> bool {
        match self {
            Self::Pool { slots, .. } => slots.iter().any(|entry| entry == slot),
            Self::Catalog { rules, item } => {
                can_add && catalog_item_matches_slot(*rules, slot, item)
            }
            Self::Shared { slots, .. } | Self::Trade { slots, .. } => {
                can_add && slots.iter().any(|entry| entry == slot)
            }
        }
    }
}

/// The label under the pointer while an item drags, for `on_drag`.
pub(crate) fn drag_ghost(
    item: &DraggedItem,
    _: Point<Pixels>,
    _: &mut Window,
    cx: &mut App,
) -> Entity<DragGhost> {
    let label = item.label();
    cx.new(|_: &mut Context<DragGhost>| DragGhost(label))
}
