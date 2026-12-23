//! Pinned keyword popups, as in the game: Alt+click on a keyword or on its open popup pins the
//! popup. A pinned popup stays open after Alt is released, and the pointer drags it. Its close
//! button or Alt+Escape closes it.

use gpui::{App, Bounds, Global, Pixels, Point, Window, WindowId, point, px};
use rustc_hash::FxHashMap;

use super::state;

/// The most pinned popups of a window. Pinning one more closes the oldest.
pub(super) const MAX_PINS: usize = 8;

/// The margin between a dragged popup and the window edges.
const WINDOW_MARGIN: f32 = 4.;

/// A pinned popup.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PinnedPopup {
    /// The id of the keyword.
    pub(super) id: String,
    /// The top left of the popup in the window, before it is moved into the window.
    pub(super) origin: Point<Pixels>,
    /// Where the popup drew last.
    drawn: Option<Bounds<Pixels>>,
}

/// A drag of the last pinned popup of a window.
struct Drag {
    window: WindowId,
    /// The pointer at the press.
    press: Point<Pixels>,
    /// The pointer minus the top left of the popup, from the first move of the drag.
    grab: Option<Point<Pixels>>,
}

/// The pinned popups of each window, the last on top, and the drag of one of them.
#[derive(Default)]
struct KeywordPins {
    windows: FxHashMap<WindowId, Vec<PinnedPopup>>,
    drag: Option<Drag>,
}

impl Global for KeywordPins {}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

/// Pins the popup of keyword `id` that the text at `level` shows below `anchor`, and starts to drag
/// it from `press`. It replaces the open popup of the keyword and closes the popups after it.
pub(super) fn pin_keyword(
    level: usize,
    id: &str,
    anchor: Bounds<Pixels>,
    press: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    state::close_from(level, window, cx);
    pin(id, anchor.bottom_left(), press, window, cx);
}

/// Pins the open popup at `depth`, and starts to drag it from `press`. It closes the popups after
/// it.
pub(super) fn pin_open(depth: usize, press: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let Some(popup) = state::open_popup_at(depth, window, cx) else {
        return;
    };
    state::close_from(depth, window, cx);
    pin(&popup.id, popup.anchor.bottom_left(), press, window, cx);
}

fn pin(id: &str, origin: Point<Pixels>, press: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let window_id = window_id(window);
    let pins = cx.default_global::<KeywordPins>();
    let pinned = pins.windows.entry(window_id).or_default();
    pinned.retain(|popup| popup.id != id);
    if pinned.len() >= MAX_PINS {
        pinned.remove(0);
    }
    pinned.push(PinnedPopup {
        id: id.to_owned(),
        origin,
        drawn: None,
    });
    pins.drag = Some(Drag {
        window: window_id,
        press,
        grab: None,
    });
    window.refresh();
}

/// Starts to drag the pinned popup `index` of `window` from `press`, and puts it on top.
pub(super) fn start_drag(index: usize, press: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let window_id = window_id(window);
    let pins = cx.default_global::<KeywordPins>();
    let Some(pinned) = pins.windows.get_mut(&window_id) else {
        return;
    };
    if index >= pinned.len() {
        return;
    }
    let popup = pinned.remove(index);
    pinned.push(popup);
    pins.drag = Some(Drag {
        window: window_id,
        press,
        grab: None,
    });
    window.refresh();
}

/// Moves the dragged popup of `window` with the pointer at `position`, inside the window.
pub(super) fn drag_to(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let window_id = window_id(window);
    let viewport = window.viewport_size();
    let pins = cx.default_global::<KeywordPins>();
    let Some(drag) = pins.drag.as_mut().filter(|drag| drag.window == window_id) else {
        return;
    };
    let Some(popup) = pins
        .windows
        .get_mut(&window_id)
        .and_then(|pinned| pinned.last_mut())
    else {
        return;
    };
    let drawn = popup
        .drawn
        .unwrap_or_else(|| Bounds::new(popup.origin, gpui::Size::default()));
    let grab = *drag.grab.get_or_insert(drag.press - drawn.origin);
    let margin = px(WINDOW_MARGIN);
    let target = position - grab;
    let max_x = (viewport.width - drawn.size.width - margin).max(margin);
    let max_y = (viewport.height - drawn.size.height - margin).max(margin);
    popup.origin = point(target.x.clamp(margin, max_x), target.y.clamp(margin, max_y));
    window.refresh();
}

/// Ends the drag of a pinned popup of `window`.
pub(super) fn end_drag(window: &mut Window, cx: &mut App) {
    let window_id = window_id(window);
    let pins = cx.default_global::<KeywordPins>();
    if pins
        .drag
        .as_ref()
        .is_some_and(|drag| drag.window == window_id)
    {
        pins.drag = None;
        window.refresh();
    }
}

/// Whether a pinned popup of `window` is dragged.
pub(super) fn is_dragging(window: &Window, cx: &App) -> bool {
    let window_id = window_id(window);
    cx.try_global::<KeywordPins>()
        .and_then(|pins| pins.drag.as_ref())
        .is_some_and(|drag| drag.window == window_id)
}

/// Records where the pinned popup `index` of `window` drew.
pub(super) fn record_drawn(index: usize, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    let window_id = window_id(window);
    if let Some(popup) = cx
        .default_global::<KeywordPins>()
        .windows
        .get_mut(&window_id)
        .and_then(|pinned| pinned.get_mut(index))
    {
        popup.drawn = Some(bounds);
    }
}

/// Closes the pinned popup `index` of `window`.
pub(super) fn unpin(index: usize, window: &mut Window, cx: &mut App) {
    let window_id = window_id(window);
    let pins = cx.default_global::<KeywordPins>();
    if let Some(pinned) = pins.windows.get_mut(&window_id)
        && index < pinned.len()
    {
        pinned.remove(index);
        pins.drag = None;
        window.refresh();
    }
}

/// Closes the pinned popups of `window`. Returns whether any was open.
pub(super) fn close_all(window: &mut Window, cx: &mut App) -> bool {
    let window_id = window_id(window);
    let pins = cx.default_global::<KeywordPins>();
    pins.drag = pins.drag.take().filter(|drag| drag.window != window_id);
    let closed = pins
        .windows
        .remove(&window_id)
        .is_some_and(|pinned| !pinned.is_empty());
    if closed {
        window.refresh();
    }
    closed
}

/// Closes the pinned popups of window `id`, whose glossary changed, and forgets the windows that
/// are not in `open`.
pub(super) fn forget(id: WindowId, open: &[WindowId], cx: &mut App) {
    let pins = cx.default_global::<KeywordPins>();
    pins.windows
        .retain(|window, _| *window != id && open.contains(window));
    pins.drag = pins
        .drag
        .take()
        .filter(|drag| drag.window != id && open.contains(&drag.window));
}

/// The pinned popups of `window`, the last on top.
pub(super) fn pinned(window: &Window, cx: &App) -> Vec<PinnedPopup> {
    let window_id = window_id(window);
    cx.try_global::<KeywordPins>()
        .and_then(|pins| pins.windows.get(&window_id))
        .cloned()
        .unwrap_or_default()
}
