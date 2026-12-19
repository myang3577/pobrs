mod keys;
mod metrics;
mod scrollbar;
mod wheel;

use std::{cell::RefCell, rc::Rc};

use gpui::{App, Div, ElementId, FocusHandle, ScrollHandle, Stateful, Window, div, prelude::*};

use crate::Theme;

pub(in crate::controls) use keys::bind_keys;
pub use keys::{ScrollPageDown, ScrollPageUp, ScrollToBottom, ScrollToTop};
pub use scrollbar::{ScrollAxis, Scrollbar, ScrollbarHandle};

use keys::PaneScroll;
use wheel::WheelState;

/// The axes on which a [`ScrollArea`] scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAxes {
    /// Scroll along the Y axis.
    Vertical,
    /// Scroll along the X axis.
    Horizontal,
    /// Scroll along both axes.
    Both,
}

/// Turns a [`Div`] into a scroll viewport with wheel behaviors on top of GPUI's overflow scrolling.
pub trait ScrollArea {
    /// Give this element `id`, scroll it on `axes`, and track `handle`. Shift+wheel scrolls
    /// horizontally when the area scrolls on both axes, and a notched mouse wheel glides to its
    /// target unless the app reduces motion. It uses the children-prepainted listener of the div.
    #[must_use]
    fn scroll_area(
        self,
        id: impl Into<ElementId>,
        axes: ScrollAxes,
        handle: &ScrollHandle,
    ) -> Stateful<Div>;
}

impl ScrollArea for Div {
    fn scroll_area(
        self,
        id: impl Into<ElementId>,
        axes: ScrollAxes,
        handle: &ScrollHandle,
    ) -> Stateful<Div> {
        // GPUI runs its scroll listener before this element's listeners, so the wheel listener
        // corrects the change it made. The state lives across frames in the element state.
        let state: Rc<RefCell<Option<Rc<WheelState>>>> = Rc::default();
        let prepainted = (Rc::clone(&state), handle.clone());
        let wheel_handle = handle.clone();
        let area = self
            .on_children_prepainted(move |_, window, cx| {
                let (slot, handle) = &prepainted;
                let wheel = wheel::wheel_state(window);
                wheel.step(handle, window, cx);
                *slot.borrow_mut() = Some(wheel);
            })
            .id(id)
            .track_scroll(handle)
            .on_scroll(move |event, window, cx| {
                let wheel = state.borrow().clone();
                if let Some(wheel) = wheel {
                    wheel.on_wheel(event, axes, &wheel_handle, window, cx);
                }
            });
        match axes {
            ScrollAxes::Vertical => area.overflow_y_scroll(),
            ScrollAxes::Horizontal => area.overflow_x_scroll(),
            ScrollAxes::Both => area.overflow_scroll(),
        }
    }
}

/// Keyboard scrolling of a focusable read-only pane.
pub trait ScrollKeys: InteractiveElement + Sized {
    /// Make this pane focusable with `focus`. While focus is in the pane, Page Up, Page Down,
    /// Space, Shift+Space, Home, and End scroll `handle` vertically, unless a focused control in
    /// the pane handles the key.
    #[must_use]
    fn scroll_keys(self, focus: &FocusHandle, handle: &ScrollHandle) -> Self {
        let pane_action = |scroll: PaneScroll| {
            let handle = handle.clone();
            move |window: &mut Window| {
                scroll.apply(&handle);
                window.refresh();
            }
        };
        let page_up = pane_action(PaneScroll::PageUp);
        let page_down = pane_action(PaneScroll::PageDown);
        let top = pane_action(PaneScroll::Top);
        let bottom = pane_action(PaneScroll::Bottom);
        self.key_context(keys::CONTEXT)
            .track_focus(focus)
            .on_action(move |_: &ScrollPageUp, window, _| page_up(window))
            .on_action(move |_: &ScrollPageDown, window, _| page_down(window))
            .on_action(move |_: &ScrollToTop, window, _| top(window))
            .on_action(move |_: &ScrollToBottom, window, _| bottom(window))
    }
}

impl<E: InteractiveElement> ScrollKeys for E {}

/// Create a horizontal scroll viewport that tracks `handle`. Give it a width and add
/// nonshrinking children.
pub fn scroll_x(id: impl Into<ElementId>, handle: &ScrollHandle, cx: &App) -> Stateful<Div> {
    viewport(cx)
        .scroll_area(id, ScrollAxes::Horizontal, handle)
        .flex()
}

/// Create a vertical scroll viewport that tracks `handle`. Give it a height and add nonshrinking
/// children.
pub fn scroll_y(id: impl Into<ElementId>, handle: &ScrollHandle, cx: &App) -> Stateful<Div> {
    viewport(cx)
        .scroll_area(id, ScrollAxes::Vertical, handle)
        .flex()
        .flex_col()
}

fn viewport(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .min_w_0()
        .min_h_0()
        .bg(theme.colors.surface)
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
}
