//! Floating breakdown popover beside the stat sidebar (hover delay + click to pin).

use std::collections::HashMap;
use std::time::Duration;

use gpui::{
    Anchor, App, Context, Div, Entity, FocusHandle, IntoElement, MouseButton, Pixels, Point,
    ScrollHandle, Task, anchored, deferred, div, point, prelude::*, px,
};
use pob_build::{CellBreakdownView, SidebarBlocks};
use pob_session::BuildView;
use rubigo::{Button, IconName, ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme, layers};

use crate::session::SessionController;
use crate::widgets::breakdown::art::BreakdownArt;
use crate::widgets::breakdown::{BreakdownOptions, render_cell_breakdown};
use crate::widgets::context_menu::mod_key;

/// Hover delay before requesting a sidebar stat breakdown.
const HOVER_DELAY_MS: u64 = 180;
/// Left X offset right beside the sidebar.
const POPOVER_GAP_PX: f32 = 8.0;
/// Gap from window edges.
const WINDOW_GAP_PX: f32 = 8.0;

#[derive(Clone, Debug)]
struct Target {
    key: String,
    corner: Point<Pixels>,
}

/// Manages hover/pin state and per-revision caching for sidebar stat breakdowns.
pub(super) struct SidebarBreakdownState {
    session: Entity<SessionController>,
    cache_revision: u64,
    cache_generation: u64,
    cache: HashMap<String, Option<CellBreakdownView>>,
    hovered: Option<Target>,
    pinned: Option<Target>,
    scroll_handle: ScrollHandle,
    /// The keyboard focus of the breakdown, whose page keys scroll it.
    focus: FocusHandle,
    fetch_task: Option<Task<()>>,
}

impl SidebarBreakdownState {
    pub(super) fn new(session: Entity<SessionController>, cx: &App) -> Self {
        Self {
            session,
            cache_revision: 0,
            cache_generation: 0,
            cache: HashMap::new(),
            hovered: None,
            pinned: None,
            scroll_handle: ScrollHandle::new(),
            focus: cx.focus_handle(),
            fetch_task: None,
        }
    }

    pub(super) fn sync_revision<V: 'static>(
        &mut self,
        revision: u64,
        generation: u64,
        build: Option<&BuildView>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.cache_generation != generation {
            self.cache_generation = generation;
            self.pinned = None;
            self.hovered = None;
        }
        if self.cache_revision == revision {
            return;
        }
        self.cache_revision = revision;
        self.cache.clear();
        self.fetch_task = None;

        if let Some(pinned_key) = self.pinned.as_ref().map(|target| target.key.clone()) {
            if build.is_some_and(|b| b.evaluated && build_has_breakdown_key(b, &pinned_key)) {
                self.schedule_fetch(pinned_key, true, cx, get);
            } else {
                self.pinned = None;
            }
        } else if let Some(hovered_key) = self.hovered.as_ref().map(|target| target.key.clone()) {
            if build.is_some_and(|b| b.evaluated && build_has_breakdown_key(b, &hovered_key)) {
                self.schedule_fetch(hovered_key, false, cx, get);
            } else {
                self.hovered = None;
            }
        }
    }

    pub(super) fn pinned_key(&self) -> Option<&str> {
        self.pinned.as_ref().map(|target| target.key.as_str())
    }

    /// The breakdown key of the row under the pointer or with the keyboard focus.
    #[cfg(test)]
    pub(super) fn hovered_key(&self) -> Option<&str> {
        self.hovered.as_ref().map(|target| target.key.as_str())
    }

    pub(super) fn is_pinned(&self) -> bool {
        self.pinned.is_some()
    }

    pub(super) fn has_loaded(&self, key: &str) -> bool {
        self.cache.get(key).is_some_and(Option::is_some)
    }

    pub(super) fn unpin(&mut self) -> bool {
        self.pinned.take().is_some()
    }

    /// Closes the hover breakdown, for example when the stats scroll or the window loses the
    /// focus. A pinned breakdown stays.
    pub(super) fn clear_hover(&mut self) -> bool {
        if self.hovered.take().is_none() {
            return false;
        }
        if self.pinned.is_none() {
            self.fetch_task = None;
        }
        true
    }

    pub(super) fn on_row_hover<V: 'static>(
        &mut self,
        key: String,
        corner: Point<Pixels>,
        hovered: bool,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if hovered {
            self.hovered = Some(Target {
                key: key.clone(),
                corner,
            });
            if self.pinned.is_none() {
                self.schedule_fetch(key, false, cx, get);
            }
        } else if self
            .hovered
            .as_ref()
            .is_some_and(|current| current.key == key)
        {
            self.hovered = None;
            if self.pinned.is_none() {
                self.fetch_task = None;
            }
        }
        cx.notify();
    }

    pub(super) fn on_row_click<V: 'static>(
        &mut self,
        key: String,
        corner: Point<Pixels>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        // As in upstream, a click while a breakdown is pinned only closes it, also on another row.
        if self.pinned.is_some() {
            self.pinned = None;
            self.hovered = None;
            self.fetch_task = None;
        } else {
            self.pinned = Some(Target {
                key: key.clone(),
                corner,
            });
            self.schedule_fetch(key, true, cx, get);
        }
        cx.notify();
    }

    /// Pins the breakdown of `key`, also while another one is pinned.
    pub(super) fn pin<V: 'static>(
        &mut self,
        key: String,
        corner: Point<Pixels>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.pinned.as_ref().is_some_and(|pinned| pinned.key == key) {
            return;
        }
        self.pinned = None;
        self.on_row_click(key, corner, cx, get);
    }

    fn schedule_fetch<V: 'static>(
        &mut self,
        key: String,
        immediate: bool,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        let revision = self.session.read(cx).build_revision();
        if self.cache_revision != revision {
            self.cache_revision = revision;
            self.cache.clear();
            self.fetch_task = None;
        }
        if self.cache.contains_key(&key) {
            return;
        }
        let session = self.session.clone();
        let bg = cx.background_executor().clone();
        let task = cx.spawn(async move |this, cx| {
            if !immediate {
                bg.timer(Duration::from_millis(HOVER_DELAY_MS)).await;
            }
            let query_key = key.clone();
            let query_task = session.read_with(cx, |session, cx| {
                session.query(move |session| session.sidebar_breakdown(&query_key), cx)
            });
            let loaded = query_task.await.ok().flatten();
            let _ = this.update(cx, |view, cx| {
                let state = get(view);
                if state.cache_revision == revision
                    && state.session.read(cx).build_revision() == revision
                {
                    if loaded.is_none()
                        && state
                            .pinned
                            .as_ref()
                            .is_some_and(|target| target.key == key)
                    {
                        state.pinned = None;
                    }
                    state.cache.insert(key, loaded);
                    cx.notify();
                }
            });
        });
        self.fetch_task = Some(task);
    }

    pub(super) fn render_popover<V: 'static>(
        &self,
        window_size: gpui::Size<Pixels>,
        cx: &Context<V>,
        get: fn(&mut V) -> &mut Self,
        show_in_calcs: fn(&mut V, String, &mut Context<V>),
    ) -> Option<impl IntoElement> {
        let (target, pinned) = match (&self.pinned, &self.hovered) {
            (Some(target), _) => (target, true),
            (None, Some(target)) => (target, false),
            (None, None) => return None,
        };
        let breakdown = self.cache.get(&target.key)?.as_ref()?;
        let theme = Theme::get(cx);
        let session = self.session.read(cx);
        let options = BreakdownOptions {
            art: BreakdownArt::of_game(session.build_session(), session.active_game()),
            ..BreakdownOptions::default()
        };
        let max_width = (window_size.width - target.corner.x - px(POPOVER_GAP_PX + WINDOW_GAP_PX))
            .max(px(280.));
        let max_height = (window_size.height - px(WINDOW_GAP_PX * 2.0)).max(px(160.));

        let border_color = if pinned {
            theme.colors.accent
        } else {
            theme.colors.border_strong
        };

        let footer = render_footer(&target.key, pinned, show_in_calcs, cx);
        let mut popover = div()
            .id("sidebar-breakdown-popover")
            .max_w(max_width)
            .max_h(max_height)
            .flex()
            .bg(theme.colors.surface)
            .rounded(theme.border.panel_radius)
            .overflow_hidden()
            .border_1()
            .border_color(border_color)
            .shadow_md()
            .child(
                div()
                    .scroll_area(
                        "sidebar-breakdown-scroll",
                        ScrollAxes::Vertical,
                        &self.scroll_handle,
                    )
                    .scroll_keys(&self.focus, &self.scroll_handle)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .max_h(max_height)
                    .px(px(10.))
                    .py(px(8.))
                    .child(render_cell_breakdown(breakdown, &options, cx))
                    .child(footer),
            )
            .when(pinned, |el| {
                el.occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // After the press reaches the stat rows, so that a click on a row only unpins.
                    .on_mouse_down_out(cx.listener(move |_, _, window, cx| {
                        cx.defer_in(window, move |view, _, cx| {
                            if get(view).unpin() {
                                cx.notify();
                            }
                        });
                    }))
                    .child(Scrollbar::vertical(
                        "sidebar-breakdown-scrollbar",
                        &self.scroll_handle,
                    ))
            });

        if !pinned {
            // Unpinned hover popovers do not capture clicks from the workspace behind them.
            popover = popover.on_mouse_down(MouseButton::Left, |_, _, _| {});
        }

        Some(
            deferred(
                anchored()
                    .position(target.corner + point(px(POPOVER_GAP_PX), px(0.)))
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(px(WINDOW_GAP_PX))
                    .child(popover),
            )
            .with_priority(layers::POPOVER),
        )
    }
}

fn blocks_have_breakdown_key(blocks: &SidebarBlocks, key: &str) -> bool {
    blocks
        .iter()
        .flatten()
        .any(|row| row.breakdown.as_deref() == Some(key))
}

/// The link to the Calcs page: a button in a pinned breakdown, and else the way to open it.
fn render_footer<V: 'static>(
    key: &str,
    pinned: bool,
    show_in_calcs: fn(&mut V, String, &mut Context<V>),
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    let footer = div()
        .pt(px(8.))
        .flex()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted);
    if !pinned {
        return footer.child(format!(
            "Click to keep open. {} to open in Calcs.",
            mod_key("click")
        ));
    }
    let key = key.to_owned();
    footer.child(
        Button::new("sidebar-breakdown-calcs", "Open in Calcs")
            .icon(IconName::Calculator)
            .compact()
            .on_click(cx.listener(move |view, _, _, cx| show_in_calcs(view, key.clone(), cx))),
    )
}

fn build_has_breakdown_key(build: &BuildView, key: &str) -> bool {
    blocks_have_breakdown_key(&build.sidebar.player, key)
        || build
            .sidebar
            .minion
            .as_ref()
            .is_some_and(|minion| blocks_have_breakdown_key(minion, key))
}
