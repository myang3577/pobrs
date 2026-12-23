//! Pinned keyword popups, as in the game: Alt+click on a keyword or on its open popup pins the
//! popup. A pinned popup stays open after Alt is released, and the pointer drags it. Its close
//! button closes it, and a tap of Alt or Alt+Escape closes all of them.
//!
//! The presses on popups are handled in the capture phase, before any other listener: a press on a
//! popup is not a press outside of the popover under it, which would close that popover.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, DispatchPhase, Global, Hitbox, MouseButton, MouseDownEvent, Pixels, Point, Window,
    WindowId, point, px,
};
use rustc_hash::FxHashMap;

use super::hover::HoverText;
use super::state;

/// The most pinned popups of a window. Pinning one more closes the oldest.
pub(super) const MAX_PINS: usize = 8;

/// The margin between a dragged popup and the window edges.
const WINDOW_MARGIN: f32 = 4.;

/// The longest hold of Alt that is a tap. A longer hold inspects the keywords.
const TAP: Duration = Duration::from_millis(300);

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

/// What a press on a part of a popup does.
pub(super) enum PopupPress {
    /// Pins the open popup at this depth.
    Pin(usize),
    /// Drags the pinned popup at this index.
    Drag(usize),
    /// Closes the pinned popup at this index.
    Close(usize),
    /// With Alt, pins the popup of the link under the pointer, which opens at `level`.
    Link { text: HoverText, level: usize },
}

/// The parts of the popups that the last frame drew, with what a press on each does.
pub(super) type PopupPresses = Rc<RefCell<Vec<(Hitbox, PopupPress)>>>;

/// The pinned popups of each window, the last on top, the drag of one of them, and the parts of
/// the popups of each window that a press acts on.
#[derive(Default)]
struct KeywordPins {
    windows: FxHashMap<WindowId, Vec<PinnedPopup>>,
    drag: Option<Drag>,
    presses: FxHashMap<WindowId, PopupPresses>,
    /// The window and the time of the press of Alt, until a mouse button is pressed or the window
    /// activation changes.
    tap: Option<(WindowId, Instant)>,
}

impl Global for KeywordPins {}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

/// The empty list of the parts of the popups that the frame of `window` draws now.
pub(super) fn frame_presses(window: &Window, cx: &mut App) -> PopupPresses {
    let presses = PopupPresses::default();
    cx.default_global::<KeywordPins>()
        .presses
        .insert(window_id(window), Rc::clone(&presses));
    presses
}

/// A press that a popup handles.
enum Press {
    Pin(usize),
    Drag(usize),
    Close(usize),
    PinLink {
        level: usize,
        id: String,
        anchor: Bounds<Pixels>,
    },
}

/// The press on a popup at `position`: on the close button, else on a link with Alt, else on the
/// popup. Only the parts of the top popup under the pointer are hovered.
fn press_at(position: Point<Pixels>, window: &Window, cx: &App) -> Option<Press> {
    let presses = cx
        .try_global::<KeywordPins>()?
        .presses
        .get(&window_id(window))?;
    let presses = presses.borrow();
    let hovered = || {
        presses
            .iter()
            .filter(|(hitbox, _)| hitbox.is_hovered(window))
            .map(|(_, press)| press)
    };
    let close = hovered().find_map(|press| match press {
        PopupPress::Close(index) => Some(Press::Close(*index)),
        _ => None,
    });
    let link = || {
        state::is_inspecting(window, cx)
            .then(|| {
                hovered().find_map(|press| match press {
                    PopupPress::Link { text, level } => {
                        let (at, anchor) = text.span_at(position)?;
                        Some(Press::PinLink {
                            level: *level,
                            id: text.span_id(at).to_owned(),
                            anchor,
                        })
                    }
                    _ => None,
                })
            })
            .flatten()
    };
    let popup = || {
        hovered().find_map(|press| match press {
            PopupPress::Pin(depth) => Some(Press::Pin(*depth)),
            PopupPress::Drag(index) => Some(Press::Drag(*index)),
            _ => None,
        })
    };
    close.or_else(link).or_else(popup)
}

/// Listens to the presses on the popups of `window`. Call it before any other element of the
/// window registers a listener, so that it runs first in the capture phase.
pub(super) fn listen_presses(window: &mut Window) {
    window.on_mouse_event(|event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        cancel_tap(cx);
        if event.button != MouseButton::Left {
            return;
        }
        let Some(press) = press_at(event.position, window, cx) else {
            return;
        };
        match press {
            Press::Pin(depth) => pin_open(depth, event.position, window, cx),
            Press::Drag(index) => start_drag(index, event.position, window, cx),
            Press::Close(index) => unpin(index, window, cx),
            Press::PinLink { level, id, anchor } => {
                pin_keyword(level, &id, anchor, event.position, window, cx);
            }
        }
        cx.stop_propagation();
    });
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
fn pin_open(depth: usize, press: Point<Pixels>, window: &mut Window, cx: &mut App) {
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
fn start_drag(index: usize, press: Point<Pixels>, window: &mut Window, cx: &mut App) {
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
fn unpin(index: usize, window: &mut Window, cx: &mut App) {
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

/// Follows the Alt key in `window` for [`close_on_tap`].
pub(super) fn track_tap(alt: bool, window: &Window, cx: &mut App) {
    let press = (window_id(window), cx.background_executor().now());
    cx.default_global::<KeywordPins>().tap = alt.then_some(press);
}

/// Makes the current hold of Alt more than a tap.
pub(super) fn cancel_tap(cx: &mut App) {
    cx.default_global::<KeywordPins>().tap = None;
}

/// Closes the pinned popups of `window` if the hold of Alt that ends now is a tap.
pub(super) fn close_on_tap(window: &mut Window, cx: &mut App) {
    let now = cx.background_executor().now();
    let tap = cx.default_global::<KeywordPins>().tap.take();
    if tap.is_some_and(|(id, press)| id == window_id(window) && now - press <= TAP) {
        close_all(window, cx);
    }
}

/// Closes the pinned popups of window `id`, whose glossary changed, and forgets the windows that
/// are not in `open`.
pub(super) fn forget(id: WindowId, open: &[WindowId], cx: &mut App) {
    let pins = cx.default_global::<KeywordPins>();
    pins.windows
        .retain(|window, _| *window != id && open.contains(window));
    pins.presses.retain(|window, _| open.contains(window));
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
