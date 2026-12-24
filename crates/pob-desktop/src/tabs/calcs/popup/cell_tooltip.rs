//! The tooltip of a pointed table cell of the breakdown: its lines, a preview of its passive node,
//! or the card of its item.

use gpui::{
    Anchor, AnyElement, App, Context, IntoElement, Window, anchored, deferred, div, point,
    prelude::*, px,
};
use pob_build::BreakdownCellTooltip;
use pob_core::Game;
use pob_session::views::calcs_tab::NodePreview;
use rubigo::layers;

use super::{ANCHOR_GAP, BreakdownPopup};
use crate::assets::item_art::card_manifests;
use crate::widgets::breakdown::CellTooltipHover;
use crate::widgets::breakdown::art::render_cell_tooltip;
use crate::widgets::item_card::ItemCardView;
use crate::widgets::keywords::{LockStep, TooltipCard};

/// The build state that a passive node preview shows. The allocation can change on any build
/// revision, and a game switch can reuse a node id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PreviewKey {
    game: Game,
    node_id: u32,
    revision: u64,
}

/// The tooltip of a cell of the breakdown, which Alt can lock in place.
#[derive(Clone)]
pub(super) struct CellTooltip {
    hover: CellTooltipHover,
    preview: Option<NodePreview>,
    item: Option<ItemCardView>,
}

impl TooltipCard for CellTooltip {
    fn id(&self) -> String {
        format!("breakdown-cell-{:?}", self.hover.tooltip)
    }

    fn card(&self, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        self.render(cx)
    }
}

impl CellTooltip {
    fn render(&self, cx: &App) -> Option<AnyElement> {
        if let Some(item) = &self.item {
            let card = div()
                .debug_selector(|| "calcs-breakdown-item-card".to_owned())
                .child(item.clone());
            return Some(card.into_any_element());
        }
        render_cell_tooltip(&self.hover.tooltip, self.preview.as_ref(), cx)
            .map(IntoElement::into_any_element)
    }
}

impl BreakdownPopup {
    pub(super) fn set_hover(
        &mut self,
        hover: Option<CellTooltipHover>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let locked = self.sync_hover_lock(window, cx);
        self.hover = hover;
        if !locked {
            self.refresh_preview(cx);
        }
        cx.notify();
    }

    fn sync_hover_lock(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        match self.hover_lock.step(window, cx) {
            LockStep::Capture => {
                let captured = self.cell_tooltip(cx);
                self.hover_lock.capture(captured, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked => {
                self.refresh_preview(cx);
                false
            }
            LockStep::Idle => false,
        }
    }

    pub(super) fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(CellTooltipHover {
            tooltip: BreakdownCellTooltip::PassiveNode { node_id },
            ..
        }) = &self.hover
        {
            self.load_preview(*node_id, cx);
        }
    }

    /// The key of the preview of `node_id` in the current build.
    fn preview_key(&self, node_id: u32, cx: &App) -> Option<PreviewKey> {
        let session = self.session.read(cx);
        session.build().map(|build| PreviewKey {
            game: build.game,
            node_id,
            revision: session.build_revision(),
        })
    }

    fn load_preview(&mut self, node_id: u32, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let (Some(key), Some(build)) = (self.preview_key(node_id, cx), session.build()) else {
            self.preview = None;
            self.preview_task = None;
            return;
        };
        if self.preview.as_ref().is_some_and(|(at, _)| *at == key) {
            return;
        }
        let allocated = build.allocated_nodes.clone();
        let fetch = session.query(
            move |session| session.passive_node_preview(key.game, node_id, &allocated),
            cx,
        );
        self.preview = Some((key, None));
        cx.notify();
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            let preview = fetch.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                if this.preview.as_ref().is_some_and(|(at, _)| *at == key) {
                    this.preview = Some((key, preview));
                    cx.notify();
                }
            });
        }));
    }

    /// The preview of the hovered passive node, if it was made for the current build.
    pub(super) fn current_preview(&self, cx: &App) -> Option<&NodePreview> {
        let Some(CellTooltipHover {
            tooltip: BreakdownCellTooltip::PassiveNode { node_id },
            ..
        }) = &self.hover
        else {
            return None;
        };
        let key = self.preview_key(*node_id, cx)?;
        self.preview
            .as_ref()
            .filter(|(at, _)| *at == key)
            .and_then(|(_, preview)| preview.as_ref())
    }

    /// The tooltip of the hovered cell.
    fn cell_tooltip(&self, cx: &App) -> Option<CellTooltip> {
        let hover = self.hover.clone()?;
        let item = match hover.tooltip {
            BreakdownCellTooltip::Item { item_id } => Some(self.item_card(item_id, cx)?),
            _ => None,
        };
        Some(CellTooltip {
            preview: self.current_preview(cx).cloned(),
            hover,
            item,
        })
    }

    fn item_card(&self, item_id: u32, cx: &App) -> Option<ItemCardView> {
        let session = self.session.read(cx);
        let build = session.build()?;
        let item = build.all_items.iter().find(|item| item.id == item_id)?;
        let computed = build.item_cards.get(&item_id).cloned();
        let (manifest, art) = card_manifests(session.build_session(), build.game, item.into());
        let card = ItemCardView::new(item.raw.clone(), computed)
            .base(
                item.craft_state.base_name.clone(),
                item.craft_state.base_lines.clone(),
            )
            .manifest(manifest)
            .item_art(art);
        Some(card)
    }

    pub(super) fn render_tooltip(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let locked = self.sync_hover_lock(window, cx);
        let (bounds, card) = if locked && let Some(frozen) = self.hover_lock.locked() {
            let card = self.hover_lock.frame(frozen.render(cx)?);
            (frozen.hover.bounds, card.into_any_element())
        } else {
            if self.hover_lock.blocked_by_other(window, cx) {
                return None;
            }
            let live = self.cell_tooltip(cx)?;
            (live.hover.bounds, live.render(cx)?)
        };
        Some(
            deferred(
                anchored()
                    .attach(bounds, Anchor::TopRight)
                    .anchor(Anchor::TopLeft)
                    .offset(point(px(ANCHOR_GAP), px(0.)))
                    .snap_to_window_with_margin(px(4.))
                    .child(card),
            )
            .with_priority(layers::TOOLTIP)
            .into_any_element(),
        )
    }
}
