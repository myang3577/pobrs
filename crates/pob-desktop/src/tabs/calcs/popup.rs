//! The breakdown of a Calcs cell beside the cell (`CalcBreakdownControl.lua:700-799`): as wide as
//! its content, 5 px right of the cell or flipped to its left, with its own scrollbar. A pinned
//! breakdown takes the keys: Escape closes it, and the arrow and page keys scroll it.

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyBinding, MouseButton, Pixels, Render, ScrollHandle, Stateful, Subscription,
    Task, Window, actions, anchored, deferred, div, point, prelude::*, px, rgb,
};
use pob_build::{BreakdownCellTooltip, CellBreakdownView};
use pob_core::Game;
use pob_session::views::calcs_tab::NodePreview;
use rubigo::{ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme, layers};

use crate::assets::item_art::card_manifests;
use crate::session::SessionController;
use crate::widgets::breakdown::art::{BreakdownArt, render_cell_tooltip};
use crate::widgets::breakdown::{BreakdownOptions, CellTooltipHover, render_breakdown_parts};
use crate::widgets::item_card::ItemCardView;
use crate::widgets::keywords::{LockStep, LockSync, TooltipCard, TooltipLock};

actions!(
    calcs_breakdown,
    [
        /// Close the pinned breakdown.
        CloseBreakdown,
        /// Scroll the pinned breakdown up by a line.
        ScrollBreakdownUp,
        /// Scroll the pinned breakdown down by a line.
        ScrollBreakdownDown,
        /// Scroll the pinned breakdown up by a page.
        PageBreakdownUp,
        /// Scroll the pinned breakdown down by a page.
        PageBreakdownDown,
    ]
);

const CONTEXT: &str = "CalcsBreakdown";
const ANCHOR_GAP: f32 = 5.0;
const SCROLL_STEP: f32 = 80.0;
const WINDOW_MARGIN: f32 = 16.0;

/// Binds the keys of a pinned breakdown.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseBreakdown, Some(CONTEXT)),
        KeyBinding::new("up", ScrollBreakdownUp, Some(CONTEXT)),
        KeyBinding::new("down", ScrollBreakdownDown, Some(CONTEXT)),
        KeyBinding::new("pageup", PageBreakdownUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", PageBreakdownDown, Some(CONTEXT)),
    ]);
}

/// A pinned breakdown asks its owner to close it: a click outside it and its cell, or Escape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DismissBreakdown;

/// An Alt-locked unpinned breakdown just unlocked, so its owner should reload live hover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UnpinnedLockReleased;

/// User clicked a passive node source cell in the breakdown: switch to the Tree tab and focus it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct JumpToPassiveNode(pub(super) u32);

/// The build state that a passive node preview shows. The allocation can change on any build
/// revision, and a game switch can reuse a node id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PreviewKey {
    game: Game,
    node_id: u32,
    revision: u64,
}

/// The unpinned breakdown while Alt locks it in place.
#[derive(Clone)]
struct LockedBreakdown {
    breakdown: CellBreakdownView,
    anchor: Bounds<Pixels>,
    art: BreakdownArt,
    /// The scroll position of the pinned copy.
    scroll: ScrollHandle,
}

impl TooltipCard for LockedBreakdown {
    fn id(&self) -> String {
        format!("breakdown-{:?}", self.breakdown)
    }

    /// The breakdown without the tooltips and the clicks of its cells.
    fn card(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let options = BreakdownOptions {
            art: self.art.clone(),
            ..BreakdownOptions::default()
        };
        let content = render_breakdown_parts(&self.breakdown, &options, cx);
        Some(breakdown_frame(content, &self.scroll, window, cx).into_any_element())
    }
}

/// The tooltip of a cell of the breakdown, which Alt can lock in place.
#[derive(Clone)]
struct CellTooltip {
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

/// The frame of a breakdown around its `content`, which scrolls when it is higher than the window.
fn breakdown_frame(
    content: impl IntoElement,
    scroll: &ScrollHandle,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let viewport = window.viewport_size();
    div()
        .id("calcs-cell-breakdown")
        .flex()
        .max_w(viewport.width - px(WINDOW_MARGIN))
        .max_h(viewport.height)
        .bg(theme.colors.surface)
        .border_2()
        .border_color(rgb(0x55_aa_55))
        .child(
            div()
                .scroll_area("calcs-cell-breakdown-scroll", ScrollAxes::Vertical, scroll)
                .flex_1()
                .min_w_0()
                .max_h(viewport.height - px(4.))
                .px(px(6.))
                .py(px(4.))
                .child(content),
        )
        .child(Scrollbar::vertical("calcs-cell-breakdown-scrollbar", scroll).overlay())
}

/// The popup of the breakdown of one cell.
pub(crate) struct BreakdownPopup {
    session: Entity<SessionController>,
    breakdown: Option<CellBreakdownView>,
    anchor: Bounds<Pixels>,
    pinned: bool,
    unpinned_lock: TooltipLock<LockedBreakdown>,
    art: BreakdownArt,
    hover: Option<CellTooltipHover>,
    hover_lock: TooltipLock<CellTooltip>,
    content_version: usize,
    preview: Option<(PreviewKey, Option<NodePreview>)>,
    preview_task: Option<Task<()>>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    /// The focus before the popup took it, which Escape gives back.
    return_focus: Option<FocusHandle>,
    _session_subscription: Subscription,
}

impl EventEmitter<DismissBreakdown> for BreakdownPopup {}
impl EventEmitter<UnpinnedLockReleased> for BreakdownPopup {}
impl EventEmitter<JumpToPassiveNode> for BreakdownPopup {}

impl Focusable for BreakdownPopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BreakdownPopup {
    pub(super) fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let session_subscription = cx.observe(&session, |this, _, cx| {
            this.refresh_preview(cx);
        });
        Self {
            session,
            breakdown: None,
            anchor: Bounds::default(),
            pinned: false,
            unpinned_lock: TooltipLock::default(),
            art: BreakdownArt::default(),
            hover: None,
            hover_lock: TooltipLock::default(),
            content_version: 0,
            preview: None,
            preview_task: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            return_focus: None,
            _session_subscription: session_subscription,
        }
    }

    /// The breakdown that the popup shows, if any.
    pub(crate) const fn breakdown(&self) -> Option<&CellBreakdownView> {
        self.breakdown.as_ref()
    }

    pub(super) fn set_art(&mut self, art: BreakdownArt, cx: &mut Context<Self>) {
        if self.art != art {
            self.art = art;
            cx.notify();
        }
    }

    /// Whether the unpinned breakdown is currently Alt-locked.
    pub(super) const fn is_unpinned_locked(&self) -> bool {
        self.unpinned_lock.is_locked()
    }

    /// Captures the unpinned breakdown into the Alt-lock if a new Alt hold started.
    pub(super) fn sync_unpinned_lock(&mut self, window: &Window, cx: &App) -> LockSync {
        if self.pinned {
            self.unpinned_lock.clear();
            return LockSync {
                locked: false,
                unlocked: false,
            };
        }
        let breakdown = &self.breakdown;
        let (anchor, art) = (self.anchor, &self.art);
        self.unpinned_lock.sync(window, cx, || {
            Some(LockedBreakdown {
                breakdown: breakdown.clone()?,
                anchor,
                art: art.clone(),
                scroll: ScrollHandle::new(),
            })
        })
    }

    /// Shows `breakdown` beside the cell at `anchor`. `None` hides the popup.
    pub(super) fn show(
        &mut self,
        breakdown: Option<CellBreakdownView>,
        anchor: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.breakdown != breakdown {
            self.hover = None;
            // Give replacement cells fresh hover state so GPUI checks the stationary pointer.
            self.content_version = self.content_version.wrapping_add(1);
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.breakdown = breakdown;
        self.anchor = anchor;
        cx.notify();
    }

    /// Pins the popup. A pinned popup takes the focus for its keys.
    pub(super) fn pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pinned = true;
        self.unpinned_lock.clear();
        if !self.focus.is_focused(window) {
            self.return_focus = window.focused(cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Unpins the popup.
    pub(super) fn pinned_off(&mut self, cx: &mut Context<Self>) {
        self.return_focus = None;
        if self.pinned {
            self.pinned = false;
            cx.notify();
        }
    }

    fn set_hover(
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

    fn refresh_preview(&mut self, cx: &mut Context<Self>) {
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
    fn current_preview(&self, cx: &App) -> Option<&NodePreview> {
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

    fn scroll_by(&self, delta: Pixels, cx: &mut Context<Self>) {
        let max = self.scroll.max_offset().y;
        let offset = self.scroll.offset();
        let y = (offset.y - delta).clamp(-max, px(0.));
        self.scroll.set_offset(point(offset.x, y));
        cx.notify();
    }

    fn page(&self) -> Pixels {
        let height = self.scroll.bounds().size.height;
        if height > px(0.) {
            height
        } else {
            px(SCROLL_STEP * 3.0)
        }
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

    fn render_tooltip(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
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

    /// The listeners of a pinned popup: a click outside it or Escape closes it, and the keys
    /// scroll it.
    fn listen_while_pinned(
        popup: Stateful<Div>,
        anchor: Bounds<Pixels>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        popup
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(move |_, event: &gpui::MouseDownEvent, _, cx| {
                if !anchor.contains(&event.position) {
                    cx.emit(DismissBreakdown);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseBreakdown, window, cx| {
                if let Some(focus) = this.return_focus.take() {
                    window.focus(&focus, cx);
                }
                cx.emit(DismissBreakdown);
            }))
            .on_action(cx.listener(|this, _: &ScrollBreakdownUp, _, cx| {
                this.scroll_by(px(-SCROLL_STEP), cx);
            }))
            .on_action(cx.listener(|this, _: &ScrollBreakdownDown, _, cx| {
                this.scroll_by(px(SCROLL_STEP), cx);
            }))
            .on_action(cx.listener(|this, _: &PageBreakdownUp, _, cx| {
                let page = this.page();
                this.scroll_by(-page, cx);
            }))
            .on_action(cx.listener(|this, _: &PageBreakdownDown, _, cx| {
                let page = this.page();
                this.scroll_by(page, cx);
            }))
    }
}

impl Render for BreakdownPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sync = self.sync_unpinned_lock(window, cx);
        if sync.unlocked {
            let popup = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = popup.update(cx, |_, cx| cx.emit(UnpinnedLockReleased));
            });
        }
        let locked_unpinned = sync.locked;
        let (breakdown, anchor) =
            if locked_unpinned && let Some(locked) = self.unpinned_lock.locked() {
                (locked.breakdown.clone(), locked.anchor)
            } else {
                if !self.pinned && self.unpinned_lock.blocked_by_other(window, cx) {
                    return div().into_any_element();
                }
                let Some(breakdown) = self.breakdown.clone() else {
                    return div().into_any_element();
                };
                (breakdown, self.anchor)
            };
        let weak = cx.entity().downgrade();
        let click_weak = weak.clone();
        let content_version = self.content_version;
        let options = BreakdownOptions {
            art: self.art.clone(),
            on_cell_tooltip: Some(Rc::new(move |hover, window, cx| {
                let _ = weak.update(cx, |popup, cx| {
                    if popup.content_version == content_version {
                        popup.set_hover(hover, window, cx);
                    }
                });
            })),
            on_passive_node_click: Some(Rc::new(move |node_id, _, cx| {
                let _ = click_weak.update(cx, |_, cx| {
                    cx.emit(JumpToPassiveNode(node_id));
                    cx.emit(DismissBreakdown);
                });
            })),
        };
        let content = div()
            .id(("calcs-breakdown-content", content_version))
            .child(render_breakdown_parts(&breakdown, &options, cx));
        let popup = breakdown_frame(content, &self.scroll, window, cx)
            .debug_selector(|| "calcs-cell-breakdown".to_owned())
            .key_context(CONTEXT)
            .scroll_keys(&self.focus, &self.scroll)
            .when(self.pinned, |popup| {
                Self::listen_while_pinned(popup.border_color(rgb(0x40_ff_40)), anchor, cx)
            });
        let popup = if locked_unpinned {
            self.unpinned_lock.frame(popup).into_any_element()
        } else {
            popup.into_any_element()
        };
        let tooltip = self.render_tooltip(window, cx);
        div()
            .child(
                deferred(
                    anchored()
                        .attach(anchor, Anchor::TopRight)
                        .anchor(Anchor::TopLeft)
                        .offset(point(px(ANCHOR_GAP), px(0.)))
                        .snap_to_window()
                        .child(popup),
                )
                .with_priority(layers::POPOVER),
            )
            .children(tooltip)
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "popup_tests.rs"]
mod tests;
