//! The hovered item of the Items tab: its floating card with the stat changes, the `E` key, and
//! the copy target.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, InteractiveElement, IntoElement, ParentElement,
    Pixels, Styled, Window, anchored, canvas, deferred, div, point, px,
};

use super::ItemsTab;
use crate::widgets::item_card::{ItemCardView, ItemPreview, PreviewTarget};

/// Gap between an anchor and the card beside it, as upstream tooltips.
const BESIDE_GAP: f32 = 5.;
/// Margin between the card and the window edges.
const WINDOW_MARGIN: f32 = 4.;
/// Widest card, to decide on which side of its anchor it fits.
const CARD_WIDTH: f32 = 362.;
/// Overlay priority of item cards: above drop-downs.
const CARD_PRIORITY: usize = 30;

/// Where the hovered item is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HoverPlace {
    /// An equipment slot.
    Slot(String),
    /// A jewel socket of the passive tree, by node ID.
    Socket(u32),
    /// A row of the item pool, by item ID.
    Pool(u32),
    /// A row of the shared items, by shared item ID.
    Shared(u32),
}

/// `el` in a box that tests find by `selector`.
pub(super) fn tagged(selector: String, el: impl IntoElement) -> gpui::Div {
    div().debug_selector(move || selector.clone()).child(el)
}

/// The bounds of an element in window coordinates, measured when it paints.
pub(super) type BoundsCell = Rc<Cell<Bounds<Pixels>>>;

/// An element that measures the bounds of its parent.
pub(super) fn probe(cell: &BoundsCell) -> AnyElement {
    let cell = Rc::clone(cell);
    canvas(move |bounds, _, _| cell.set(bounds), |_, (), _, _| {})
        .absolute()
        .inset_0()
        .into_any_element()
}

/// The hovered item and its preview.
#[derive(Default)]
pub(super) struct HoverState {
    /// The hovered place, its item text, and the anchor of its card.
    pub(super) place: Option<(HoverPlace, Option<String>, BoundsCell)>,
    /// The item text of the hovered database row, from the database browser.
    pub(super) database_raw: Option<String>,
    pub(super) preview: ItemPreview,
}

impl HoverState {
    /// The text that the copy key copies: the hovered item.
    pub(super) fn copy_target(&self) -> Option<String> {
        self.place
            .as_ref()
            .and_then(|(_, raw, _)| raw.clone())
            .or_else(|| self.database_raw.clone())
    }
}

/// The card `card`, floating beside `anchor` and kept inside the window: right of the anchor when
/// it fits, else left of it.
pub(super) fn floating_card(
    anchor: Bounds<Pixels>,
    card: impl IntoElement,
    window: &Window,
) -> AnyElement {
    let viewport = window.viewport_size();
    let right = anchor.right() + px(BESIDE_GAP);
    let fits_right = right + px(CARD_WIDTH) <= viewport.width - px(WINDOW_MARGIN);
    let (position, corner) = if fits_right {
        (point(right, anchor.top()), Anchor::TopLeft)
    } else {
        (
            point(anchor.left() - px(BESIDE_GAP), anchor.top()),
            Anchor::TopRight,
        )
    };
    deferred(
        anchored()
            .position(position)
            .anchor(corner)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(div().occlude().child(card)),
    )
    .with_priority(CARD_PRIORITY)
    .into_any_element()
}

impl ItemsTab {
    /// Sets the hovered place, or clears it when `place` leaves.
    pub(super) fn set_hover(
        &mut self,
        place: HoverPlace,
        hovered: bool,
        bounds: BoundsCell,
        cx: &mut Context<Self>,
    ) {
        if hovered {
            self.hover.place = Some((place, None, bounds));
            self.refresh_hover(cx);
        } else if self
            .hover
            .place
            .as_ref()
            .is_some_and(|(current, ..)| *current == place)
        {
            self.hover.place = None;
            self.set_hover_preview(None, cx);
        }
        cx.notify();
    }

    /// Reads the item of the hovered place again from the current views. A row hover event comes
    /// only when the pointer enters or leaves, so an edit or a removed row does not send one.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        let Some((place, _, bounds)) = self.hover.place.take() else {
            return;
        };
        let item = self.hovered_item(&place, cx);
        let (raw, target) = item.unzip();
        if raw.is_some() || matches!(place, HoverPlace::Slot(_) | HoverPlace::Socket(_)) {
            self.hover.place = Some((place, raw, bounds));
        }
        self.set_hover_preview(target.as_ref(), cx);
        cx.notify();
    }

    /// The text and preview target of the item at `place`, when it has one.
    fn hovered_item(&self, place: &HoverPlace, cx: &App) -> Option<(String, PreviewTarget)> {
        let build = self.build(cx);
        // Jewel cards show no base lines.
        let build_item = |id: u32, compare: bool, base: bool| {
            let build = build?;
            let item = build.all_items.iter().find(|item| item.id == id)?;
            let card = build.item_cards.get(&id).cloned();
            let mut target = PreviewTarget::build_item(id, &item.raw, card, compare);
            if base {
                target =
                    target.with_base(&item.craft_state.base_name, &item.craft_state.base_lines);
            }
            Some((item.raw.clone(), target))
        };
        match place {
            HoverPlace::Slot(slot) => {
                let id = build?.items.iter().find(|item| item.slot == *slot)?.id;
                build_item(id, true, true)
            }
            HoverPlace::Socket(node) => {
                let socket = build?.jewel_sockets.iter().find(|s| s.node_id == *node)?;
                build_item(socket.item_id?, true, false)
            }
            HoverPlace::Pool(id) => build_item(*id, self.pool_can_edit(cx), true),
            HoverPlace::Shared(id) => self
                .shared_raw(*id)
                .map(|raw| (raw.to_owned(), PreviewTarget::text(raw))),
        }
    }

    fn set_hover_preview(&mut self, target: Option<&PreviewTarget>, cx: &mut Context<Self>) {
        let show = self.show_diffs(cx);
        let store = self.store.clone();
        self.hover.preview.set(
            target,
            show,
            &store,
            |tab: &mut Self| &mut tab.hover.preview,
            cx,
        );
    }

    /// Calculates the previews again for the current build.
    pub(super) fn refresh_previews(&mut self, cx: &mut Context<Self>) {
        self.refresh_hover(cx);
        self.sync_display_preview(cx);
    }

    /// The floating card of the hovered place, when it has an item.
    pub(super) fn render_hover_card(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let (place, _, bounds) = self.hover.place.as_ref()?;
        if matches!(place, HoverPlace::Socket(_)) {
            return None;
        }
        let card = self.preview_card(&self.hover.preview, cx)?;
        Some(floating_card(bounds.get(), card, window))
    }

    /// The card of the target of `preview`, with its stat changes.
    pub(super) fn preview_card(&self, preview: &ItemPreview, cx: &App) -> Option<ItemCardView> {
        let target = preview.target()?;
        let mut card = ItemCardView::new(target.raw.clone(), preview.card().cloned())
            .id("items-hover-card")
            .manifest(self.manifest(cx))
            .diffs(preview.diffs());
        if let Some((base_name, base_lines)) = &target.base {
            card = card.base(base_name.clone(), base_lines.clone());
        }
        Some(card)
    }
}
