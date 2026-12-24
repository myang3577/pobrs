//! The breakdown of a Calcs cell beside the cell (`CalcBreakdownControl.lua:700-799`): as wide as
//! its content, 5 px right of the cell or flipped to its left, with its own scrollbar. A pinned
//! breakdown takes the keys: Escape closes it, and the arrow and page keys scroll it.

mod cell_tooltip;

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement,
    KeyBinding, MouseButton, MouseDownEvent, Pixels, Render, ScrollHandle, Stateful, Subscription,
    Task, Window, actions, anchored, deferred, div, point, prelude::*, px, rgb,
};
use pob_build::CellBreakdownView;
use pob_session::views::calcs_tab::NodePreview;
use rubigo::{ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme, layers};

use self::cell_tooltip::{CellTooltip, PreviewKey};
use super::JumpToNode;
use super::inspection::InspectQuery;
use crate::session::SessionController;
use crate::widgets::breakdown::art::BreakdownArt;
use crate::widgets::breakdown::{BreakdownOptions, CellTooltipHover, render_breakdown_parts};
use crate::widgets::keywords::{LockSync, TooltipCard, TooltipLock};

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

/// The images of the area pictures for the game of `session`.
fn art(session: &SessionController) -> BreakdownArt {
    BreakdownArt::of_game(session.build_session(), session.active_game())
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

/// A cell with a breakdown, and its window bounds.
struct BreakdownCell {
    id: String,
    bounds: Bounds<Pixels>,
}

/// The popup of the breakdown of one cell of a view: hover previews it, and a click pins it. Only
/// the breakdown of this cell loads. A click on a passive node of it emits [`JumpToNode`].
pub(crate) struct BreakdownPopup {
    session: Entity<SessionController>,
    query: Option<InspectQuery>,
    hovered: Option<BreakdownCell>,
    pinned: Option<BreakdownCell>,
    /// The calculation and the cell that `breakdown` explains.
    loaded: Option<(InspectQuery, String)>,
    load_task: Option<Task<()>>,
    breakdown: Option<CellBreakdownView>,
    anchor: Bounds<Pixels>,
    unpinned_lock: TooltipLock<LockedBreakdown>,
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

impl EventEmitter<JumpToNode> for BreakdownPopup {}

impl BreakdownPopup {
    /// The popup of the cells of the build of `session`.
    pub(crate) fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let session_subscription = cx.observe(&session, |this, _, cx| {
            this.refresh_preview(cx);
        });
        Self {
            session,
            query: None,
            hovered: None,
            pinned: None,
            loaded: None,
            load_task: None,
            breakdown: None,
            anchor: Bounds::default(),
            unpinned_lock: TooltipLock::default(),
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

    /// The pinned cell, if any.
    pub(super) fn pinned(&self) -> Option<&str> {
        self.pinned.as_ref().map(|cell| cell.id.as_str())
    }

    fn active(&self) -> Option<&BreakdownCell> {
        self.pinned.as_ref().or(self.hovered.as_ref())
    }

    /// Whether the breakdown of `id` is open: pinned, or pointed while nothing is pinned.
    pub(super) fn is_active(&self, id: &str) -> bool {
        self.active().is_some_and(|cell| cell.id == id)
    }

    /// Sets the calculation whose cells the breakdowns explain, and loads the open breakdown
    /// again when it changed.
    pub(crate) fn set_query(&mut self, query: Option<InspectQuery>, cx: &mut Context<Self>) {
        if self.query != query {
            self.query = query;
            self.load(cx);
        }
    }

    /// Takes the pointer or the keyboard focus on the cell `id` at `bounds`, or off it. The focus
    /// gives no `window`.
    pub(crate) fn on_hover(
        &mut self,
        id: &str,
        hovered: bool,
        bounds: Bounds<Pixels>,
        window: Option<&Window>,
        cx: &mut Context<Self>,
    ) {
        if self.pinned.is_some() {
            return;
        }
        let sync = match window {
            Some(window) => self.sync_unpinned_lock(window, cx),
            None => LockSync {
                locked: self.unpinned_lock.is_locked(),
                unlocked: false,
            },
        };
        let changed = if hovered {
            let id = id.to_owned();
            self.hovered = Some(BreakdownCell { id, bounds });
            true
        } else if self.hovered.as_ref().is_some_and(|cell| cell.id == id) {
            self.hovered = None;
            true
        } else {
            false
        };
        if !sync.locked && (changed || sync.unlocked) {
            self.load(cx);
        }
    }

    /// Pins the breakdown of the cell `id` at `bounds`, or closes it when it is pinned. A pinned
    /// popup takes the focus for its keys.
    pub(super) fn on_click(
        &mut self,
        id: &str,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pinned() == Some(id) {
            self.dismiss(cx);
            return;
        }
        let id = id.to_owned();
        self.pinned = Some(BreakdownCell { id, bounds });
        self.hovered = None;
        self.unpinned_lock.clear();
        if !self.focus.is_focused(window) {
            self.return_focus = window.focused(cx);
        }
        window.focus(&self.focus, cx);
        self.load(cx);
    }

    /// Closes the open breakdown.
    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.pinned = None;
        self.hovered = None;
        self.return_focus = None;
        self.load(cx);
    }

    /// The calculation and the cell of the open breakdown.
    fn active_key(&self) -> Option<(InspectQuery, String)> {
        let cell = self.active()?.id.clone();
        Some((self.query.clone()?, cell))
    }

    /// Shows the breakdown of the open cell, which loads unless it shows already.
    fn load(&mut self, cx: &mut Context<Self>) {
        let anchor = self.active().map_or_default(|cell| cell.bounds);
        let key = self.active_key();
        if key.is_some() && self.loaded == key {
            self.anchor = anchor;
            cx.notify();
            return;
        }
        self.loaded = None;
        self.load_task = None;
        self.show(None, anchor, cx);
        let Some(key) = key else {
            return;
        };
        let (query, cell) = key.clone();
        let fetch = self.session.read(cx).query(
            move |session| query.source.inspect(session, &query.target, Some(&cell)),
            cx,
        );
        self.load_task = Some(cx.spawn(async move |popup, cx| {
            let breakdown = fetch.await.ok().and_then(|view| view.cell_breakdown);
            let _ = popup.update(cx, |popup, cx| {
                if popup.active_key().as_ref() == Some(&key) {
                    popup.loaded = Some(key);
                    popup.show(breakdown, popup.anchor, cx);
                }
            });
        }));
    }

    /// Captures the unpinned breakdown into the Alt-lock if a new Alt hold started.
    fn sync_unpinned_lock(&mut self, window: &Window, cx: &App) -> LockSync {
        if self.pinned.is_some() {
            self.unpinned_lock.clear();
            return LockSync {
                locked: false,
                unlocked: false,
            };
        }
        let breakdown = &self.breakdown;
        let anchor = self.anchor;
        let session = self.session.read(cx);
        self.unpinned_lock.sync(window, cx, || {
            Some(LockedBreakdown {
                breakdown: breakdown.clone()?,
                anchor,
                art: art(session),
                scroll: ScrollHandle::new(),
            })
        })
    }

    /// Shows `breakdown` beside the cell at `anchor`. `None` hides the popup.
    fn show(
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
            .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if !anchor.contains(&event.position) {
                    this.dismiss(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseBreakdown, window, cx| {
                if let Some(focus) = this.return_focus.take() {
                    window.focus(&focus, cx);
                }
                this.dismiss(cx);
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
                let _ = popup.update(cx, Self::load);
            });
        }
        let locked_unpinned = sync.locked;
        let (breakdown, anchor) =
            if locked_unpinned && let Some(locked) = self.unpinned_lock.locked() {
                (locked.breakdown.clone(), locked.anchor)
            } else {
                if self.pinned.is_none() && self.unpinned_lock.blocked_by_other(window, cx) {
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
            art: art(self.session.read(cx)),
            on_cell_tooltip: Some(Rc::new(move |hover, window, cx| {
                let _ = weak.update(cx, |popup, cx| {
                    if popup.content_version == content_version {
                        popup.set_hover(hover, window, cx);
                    }
                });
            })),
            on_passive_node_click: Some(Rc::new(move |node_id, _, cx| {
                let _ = click_weak.update(cx, |popup, cx| {
                    cx.emit(JumpToNode(node_id));
                    popup.dismiss(cx);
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
            .when(self.pinned.is_some(), |popup| {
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
