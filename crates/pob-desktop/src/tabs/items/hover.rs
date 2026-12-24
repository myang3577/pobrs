//! The hovered or focused item of the Gear page: its floating card with the stat changes, the `E`
//! key, and the copy target.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderImage, Styled, Window, div, img,
};

use super::ItemsTab;
use crate::widgets::input::focus_within::{BoundsCell, FocusTargets};
use crate::widgets::item_card::{
    ItemCardView, ItemPreview, PreviewTarget, floating_card, socket_radius_attributes,
};
use crate::widgets::keywords::{LockStep, TooltipCard, TooltipLock};

/// Where an item of the Gear page is: the hovered item, the selected item, or the item of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HoverPlace {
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
pub(super) fn tagged(selector: String, el: impl IntoElement) -> Div {
    div().debug_selector(move || selector.clone()).child(el)
}

/// Frozen floating item card and its anchor bounds while Alt locks it in place.
#[derive(Clone)]
pub(super) struct LockedHoverCard {
    anchor: Bounds<Pixels>,
    card: ItemCardView,
    /// The jewel socket of the item.
    socket_node: Option<u32>,
    /// The drawn tree around the socket, with its side.
    picture: Option<(Arc<RenderImage>, Pixels)>,
}

impl TooltipCard for LockedHoverCard {
    fn id(&self) -> String {
        self.card.tooltip_id()
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        let picture = self
            .picture
            .clone()
            .map(|(image, side)| img(image).size(side).flex_none().into_any_element());
        Some(under_picture(picture, self.card.clone()).into_any_element())
    }
}

/// `card`, below the `picture` of the tree around its socket.
fn under_picture(picture: Option<AnyElement>, card: ItemCardView) -> Div {
    div().flex().flex_col().children(picture).child(card)
}

/// The hovered item and its preview.
#[derive(Default)]
pub(super) struct HoverState {
    /// The hovered place, its item text, and the anchor of its card.
    pub(super) place: Option<(HoverPlace, Option<String>, BoundsCell)>,
    /// The item text of the hovered database row, from the database browser.
    pub(super) database_raw: Option<String>,
    pub(super) preview: ItemPreview,
    /// Frozen hover card while Alt locks it in place.
    pub(super) lock: TooltipLock<LockedHoverCard>,
    /// The tiles of the slots and the rows of the item lists: a focused one shows its item like
    /// a hovered one.
    pub(super) targets: FocusTargets<HoverPlace>,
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

impl ItemsTab {
    /// Synchronizes the floating item card's Alt-lock with `window` and reconciles live hover
    /// once the lock releases. Returns whether the card is locked.
    pub(super) fn sync_hover_lock(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.has_open_modal(cx) {
            self.hover.lock.clear();
            return false;
        }
        match self.hover.lock.step(window, cx) {
            LockStep::Capture => {
                let captured = self.capture_hover_card(cx);
                self.hover.lock.capture(captured, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked => {
                if self.hover.place.is_some() {
                    self.refresh_hover(cx);
                } else {
                    self.set_hover_preview(None, cx);
                }
                false
            }
            LockStep::Idle => false,
        }
    }

    fn capture_hover_card(&self, cx: &App) -> Option<LockedHoverCard> {
        let (place, _, bounds) = self.hover.place.as_ref()?;
        let anchor = bounds.get();
        match place {
            HoverPlace::Socket(node_id) => {
                let radius = self
                    .build(cx)
                    .and_then(|build| socket_radius_attributes(build, *node_id));
                let card = self
                    .preview_card(&self.hover.preview, cx)?
                    .radius_attributes(radius);
                Some(LockedHoverCard {
                    anchor,
                    card,
                    socket_node: Some(*node_id),
                    picture: self.equipment.preview.drawn(*node_id, self.revision),
                })
            }
            HoverPlace::Slot(_) | HoverPlace::Pool(_) | HoverPlace::Shared(_) => {
                let card = self.preview_card(&self.hover.preview, cx)?;
                Some(LockedHoverCard {
                    anchor,
                    card,
                    socket_node: None,
                    picture: None,
                })
            }
        }
    }

    /// Builds an `on_hover` listener that updates `place` anchored at `bounds`.
    pub(super) fn hover_listener(
        place: HoverPlace,
        bounds: BoundsCell,
        cx: &Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        cx.listener(move |tab, hovered: &bool, window, cx| {
            tab.set_hover(
                place.clone(),
                *hovered,
                Rc::clone(&bounds),
                Some(window),
                cx,
            );
        })
    }

    /// Sets the hovered place, or clears it when `place` leaves.
    pub(super) fn set_hover(
        &mut self,
        place: HoverPlace,
        hovered: bool,
        bounds: BoundsCell,
        window: Option<&Window>,
        cx: &mut Context<Self>,
    ) {
        let locked = match window {
            Some(window) => self.sync_hover_lock(window, cx),
            None => self.hover.lock.is_locked(),
        };
        if hovered {
            self.hover.place = Some((place, None, bounds));
            if !locked {
                self.refresh_hover(cx);
            }
        } else if self
            .hover
            .place
            .as_ref()
            .is_some_and(|(current, ..)| *current == place)
        {
            self.hover.place = None;
            if !locked {
                self.set_hover_preview(None, cx);
            }
        }
        cx.notify();
    }

    /// Forgets the hovered place, unless a card is locked.
    pub(super) fn clear_hover(&mut self, cx: &mut Context<Self>) {
        if !self.hover.lock.is_locked() && self.hover.place.take().is_some() {
            self.set_hover_preview(None, cx);
        }
    }

    /// Keeps a focus target for each slot, socket, and row of the item lists.
    pub(super) fn sync_place_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut places: Vec<HoverPlace> = self.equipment.places().collect();
        places.extend(
            self.visible_pool_items(cx)
                .into_iter()
                .map(|item| HoverPlace::Pool(item.id)),
        );
        places.extend(self.shared_ids().map(HoverPlace::Shared));
        self.hover
            .targets
            .sync(places, window, cx, |tab, place, focused, bounds, cx| {
                tab.set_hover(place.clone(), focused, Rc::clone(bounds), None, cx);
            });
    }

    /// Reads the item of the hovered place again from the current views. A row hover event comes
    /// only when the pointer enters or leaves, so an edit or a removed row does not send one.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        let Some((place, _, bounds)) = self.hover.place.take() else {
            return;
        };
        let item = self.item_target(&place, cx);
        let (raw, target) = item.unzip();
        if raw.is_some() || matches!(place, HoverPlace::Slot(_) | HoverPlace::Socket(_)) {
            self.hover.place = Some((place, raw, bounds));
        }
        self.set_hover_preview(target.as_ref(), cx);
        cx.notify();
    }

    /// The text and preview target of the item at `place`, when it has one.
    pub(super) fn item_target(
        &self,
        place: &HoverPlace,
        cx: &App,
    ) -> Option<(String, PreviewTarget)> {
        let build = self.build(cx);
        // Jewel cards show no base lines.
        let build_item = |id: u32, compare: bool, base: bool| {
            let build = build?;
            let item = build.all_items.iter().find(|item| item.id == id)?;
            let card = build.item_cards.get(&id).cloned();
            let mut target = PreviewTarget::build_item(item, card, compare);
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
        let session = self.session.clone();
        self.hover.preview.set(
            target,
            &session,
            |tab: &mut Self| &mut tab.hover.preview,
            cx,
        );
    }

    /// Calculates the previews again for the current build.
    pub(super) fn refresh_previews(&mut self, cx: &mut Context<Self>) {
        self.refresh_hover(cx);
        self.sync_display_preview(cx);
        self.sync_selected_preview(cx);
    }

    /// The floating card of `place` while it is hovered and no card is Alt-locked. The card of a
    /// jewel socket has a picture of the tree around the socket.
    pub(super) fn render_place_card(
        &self,
        place: &HoverPlace,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (hovered, _, bounds) = self.hover.place.as_ref()?;
        if hovered != place
            || self.hover.lock.is_locked()
            || self.hover.lock.blocked_by_other(window, cx)
        {
            return None;
        }
        let card = self.preview_card(&self.hover.preview, cx);
        let HoverPlace::Socket(node_id) = place else {
            return Some(floating_card(bounds.get(), card?, window));
        };
        let picture = self.equipment.preview.image(
            &self.tree,
            *node_id,
            self.revision,
            cx,
            |tab: &mut Self| &mut tab.equipment.preview,
        );
        let radius = self
            .build(cx)
            .and_then(|build| socket_radius_attributes(build, *node_id));
        let card = card.map(|card| card.radius_attributes(radius));
        if picture.is_none() && card.is_none() {
            return None;
        }
        let content = div().flex().flex_col().children(picture).children(card);
        Some(floating_card(bounds.get(), content, window))
    }

    /// The frozen floating card while Alt locks it in place.
    pub(super) fn render_locked_hover_card(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let locked = self.hover.lock.locked()?;
        let anchor = locked.anchor;
        let card = locked.card.clone();
        let socket_node = locked.socket_node;
        let picture = socket_node.and_then(|node_id| {
            self.equipment.preview.image(
                &self.tree,
                node_id,
                self.revision,
                cx,
                |tab: &mut Self| &mut tab.equipment.preview,
            )
        });
        let content = self.hover.lock.frame(under_picture(picture, card));
        Some(floating_card(anchor, content, window))
    }

    /// The card of the target of `preview`, with its stat changes.
    pub(super) fn preview_card(&self, preview: &ItemPreview, cx: &App) -> Option<ItemCardView> {
        let target = preview.target()?;
        let computed = preview.card().cloned();
        let art =
            super::detail::active_item_art(&self.session, target.art_source(computed.as_ref()), cx);
        let mut card = ItemCardView::new(target.raw.clone(), computed)
            .id("items-hover-card")
            .manifest(self.manifest(cx))
            .item_art(art)
            .diffs(preview.diffs())
            .skills(preview.skills());
        if let Some((base_name, base_lines)) = &target.base {
            card = card.base(base_name.clone(), base_lines.clone());
        }
        Some(card)
    }
}
