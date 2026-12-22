//! Hover preview and click-to-pin of the breakdowns of Calcs cells. Only the breakdown of the
//! active cell loads; the sections stay as they are.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, Pixels, SharedString, Stateful, Subscription,
    Task, Window, div, prelude::*, rgb,
};

use rubigo::{FocusableRow, Theme};

use super::inspection::InspectQuery;
use super::popup::{BreakdownPopup, DismissBreakdown, UnpinnedLockReleased};
use crate::session::SessionController;
use crate::widgets::breakdown::art::BreakdownArt;
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::context_menu::{object_menu, stat_menu};
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::keywords::LockSync;

/// The cell whose breakdown is open, and the fetch of that breakdown.
pub(crate) struct CellFocus {
    session: Entity<SessionController>,
    popup: Entity<BreakdownPopup>,
    hovered: Option<String>,
    pinned: Option<String>,
    anchor: Bounds<Pixels>,
    query: Option<InspectQuery>,
    loaded: Option<(InspectQuery, String)>,
    task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl CellFocus {
    pub(crate) fn new<V: 'static>(
        session: Entity<SessionController>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> Self {
        let popup = cx.new(|cx| BreakdownPopup::new(session.clone(), cx));
        let dismiss = cx.subscribe(&popup, move |view, _, _: &DismissBreakdown, cx| {
            get(view).dismiss(cx);
        });
        let unlocked = cx.subscribe(&popup, move |view, _, _: &UnpinnedLockReleased, cx| {
            get(view).load(cx, get);
        });
        Self {
            session,
            popup,
            hovered: None,
            pinned: None,
            anchor: Bounds::default(),
            query: None,
            loaded: None,
            task: None,
            _subscriptions: [dismiss, unlocked],
        }
    }

    /// The popup of the open breakdown.
    pub(crate) const fn popup(&self) -> &Entity<BreakdownPopup> {
        &self.popup
    }

    /// The pinned cell, if any.
    pub(super) fn pinned(&self) -> Option<&str> {
        self.pinned.as_deref()
    }

    fn active(&self) -> Option<&str> {
        self.pinned.as_deref().or(self.hovered.as_deref())
    }

    /// Whether the breakdown of `id` is open: pinned, or pointed while nothing is pinned.
    pub(crate) fn is_active(&self, id: &str) -> bool {
        self.active() == Some(id)
    }

    pub(crate) fn set_art(&self, art: BreakdownArt, cx: &mut App) {
        self.popup.update(cx, |popup, cx| popup.set_art(art, cx));
    }

    /// Sets the calculation whose cells the breakdowns explain, and loads the open breakdown
    /// again when it changed.
    pub(crate) fn set_query<V: 'static>(
        &mut self,
        query: Option<InspectQuery>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.query != query {
            self.query = query;
            self.load(cx, get);
        }
    }

    pub(crate) fn on_hover<V: 'static>(
        &mut self,
        id: &str,
        hovered: bool,
        anchor: Bounds<Pixels>,
        window: Option<&Window>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.pinned.is_some() {
            return;
        }
        let sync = match window {
            Some(window) => self
                .popup
                .update(cx, |popup, cx| popup.sync_unpinned_lock(window, cx)),
            None => LockSync {
                locked: self.popup.read(cx).is_unpinned_locked(),
                unlocked: false,
            },
        };
        let changed = if hovered {
            self.hovered = Some(id.to_owned());
            self.anchor = anchor;
            true
        } else if self.hovered.as_deref() == Some(id) {
            self.hovered = None;
            true
        } else {
            false
        };
        if !sync.locked && (changed || sync.unlocked) {
            self.load(cx, get);
        }
    }

    pub(super) fn on_click<V: 'static>(
        &mut self,
        id: &str,
        anchor: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.pinned.as_deref() == Some(id) {
            self.dismiss(cx);
            return;
        }
        self.pinned = Some(id.to_owned());
        self.hovered = None;
        self.anchor = anchor;
        self.popup.update(cx, |popup, cx| popup.pin(window, cx));
        self.load(cx, get);
    }

    /// Closes the open breakdown.
    pub(crate) fn dismiss(&mut self, cx: &mut App) {
        self.pinned = None;
        self.hovered = None;
        self.loaded = None;
        self.task = None;
        self.popup.update(cx, |popup, cx| {
            popup.show(None, Bounds::default(), cx);
            popup.pinned_off(cx);
        });
    }

    fn load<V: 'static>(&mut self, cx: &mut Context<V>, get: fn(&mut V) -> &mut Self) {
        let anchor = self.anchor;
        let pinned = self.pinned.is_some();
        let key = self.query.clone().zip(self.active().map(str::to_owned));
        if !pinned {
            self.popup.update(cx, BreakdownPopup::pinned_off);
        }
        let Some(key) = key else {
            self.loaded = None;
            self.task = None;
            self.popup
                .update(cx, |popup, cx| popup.show(None, anchor, cx));
            return;
        };
        if self.loaded.as_ref() == Some(&key) {
            self.popup.update(cx, |popup, cx| {
                let breakdown = popup.breakdown().cloned();
                popup.show(breakdown, anchor, cx);
            });
            return;
        }
        self.loaded = None;
        self.popup
            .update(cx, |popup, cx| popup.show(None, anchor, cx));
        let (query, cell) = key.clone();
        let fetch = self.session.read(cx).query(
            move |session| query.source.inspect(session, &query.target, Some(&cell)),
            cx,
        );
        self.task = Some(cx.spawn(async move |view, cx| {
            let breakdown = fetch.await.ok().and_then(|view| view.cell_breakdown);
            let _ = view.update(cx, |view, cx| {
                let focus = get(view);
                let current = focus.query.clone().zip(focus.active().map(str::to_owned));
                if current.as_ref() != Some(&key) {
                    return;
                }
                let anchor = focus.anchor;
                focus.loaded = Some(key);
                focus
                    .popup
                    .update(cx, |popup, cx| popup.show(breakdown, anchor, cx));
            });
        }));
    }
}

/// Text color of a label that matches the search.
pub(super) fn search_match_color() -> gpui::Hsla {
    rgb(0xff_e0_66).into()
}

/// The element of `content` that previews the breakdown of `cell` while the pointer is on it,
/// and its window bounds.
fn hover_target<V: 'static>(
    element_id: SharedString,
    cell: &str,
    content: impl IntoElement,
    cx: &Context<V>,
    get: fn(&mut V) -> &mut CellFocus,
) -> (Stateful<Div>, Rc<Cell<Bounds<Pixels>>>) {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let (probe, hover_bounds) = (Rc::clone(&bounds), Rc::clone(&bounds));
    let cell = cell.to_owned();
    let selector = element_id.to_string();
    let target = div()
        .id(element_id)
        .debug_selector(|| selector)
        .relative()
        .child(content)
        .child(bounds_probe(move |area, _| probe.set(area)))
        .on_hover(cx.listener(move |view, hovered: &bool, window, cx| {
            get(view).on_hover(&cell, *hovered, hover_bounds.get(), Some(window), cx, get);
        }));
    (target, bounds)
}

/// A cell value that opens the breakdown of `cell`: hover previews it, and a click, Enter, or Space
/// pins it. Assistive technology reads the cell as pressed while it is pinned. Its menu shows the
/// breakdown and copies `value`.
pub(super) fn breakdown_button<V: 'static>(
    element_id: SharedString,
    cell: &str,
    content: impl IntoElement,
    value: String,
    focus: &CellFocus,
    cx: &Context<V>,
    get: fn(&mut V) -> &mut CellFocus,
) -> AnyElement {
    let pinned = focus.pinned() == Some(cell);
    let menu_id = SharedString::from(format!("{element_id}-menu"));
    let (target, bounds) = hover_target(element_id, cell, content, cx, get);
    let (cell, menu_cell, menu_bounds) = (cell.to_owned(), cell.to_owned(), Rc::clone(&bounds));
    let view = cx.entity().downgrade();
    let button = target
        .toggle_button(pinned)
        .focusable_row(Theme::get(cx))
        .cursor_pointer()
        .on_click(cx.listener(move |view, _, window, cx| {
            get(view).on_click(&cell, bounds.get(), window, cx, get);
        }));
    object_menu(menu_id, button, move |_, _| {
        let (view, cell, bounds) = (view.clone(), menu_cell.clone(), Rc::clone(&menu_bounds));
        let show = move |window: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |view, cx| {
                let focus = get(view);
                if focus.pinned() != Some(cell.as_str()) {
                    focus.on_click(&cell, bounds.get(), window, cx, get);
                }
            });
        };
        stat_menu(Some(show), &value)
    })
    .into_any_element()
}

/// A text that previews the breakdown of `cell` while the pointer is on it.
pub(crate) fn hover_breakdown<V: 'static>(
    element_id: SharedString,
    cell: &str,
    content: impl IntoElement,
    cx: &Context<V>,
    get: fn(&mut V) -> &mut CellFocus,
) -> AnyElement {
    hover_target(element_id, cell, content, cx, get)
        .0
        .into_any_element()
}

/// The green inset outline of a cell whose breakdown is open.
pub(crate) fn active_outline(active: bool) -> Option<Div> {
    active.then(|| {
        div()
            .absolute()
            .inset_0()
            .border_1()
            .border_color(rgb(0x40_ff_40))
    })
}
