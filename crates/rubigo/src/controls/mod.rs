//! Controls that use the application [`crate::Theme`].

mod button;
mod checkbox;
mod focusable_row;
mod label;
mod list;
mod menu;
mod number_field;
mod overlay;
mod panel;
mod scroll;
mod select;
mod slider;
mod tabs;
mod text;

use std::{cell::Cell, panic::Location, rc::Rc};

use gpui::{
    A11ySubtreeBuilder, App, Bounds, BoxShadow, ClickEvent, Div, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, KeyBinding, LayoutId, Pixels, Stateful,
    StyleRefinement, Styled, Window, accesskit, actions, canvas, prelude::*, px, relative,
};

use crate::Theme;

pub use button::Button;
pub use checkbox::Checkbox;
pub use focusable_row::FocusableRow;
pub use label::Label;
pub use list::{List, ListEvent, ListRowState};
pub use menu::{ContextMenu, Menu, MenuAction, MenuItem, OpenContextMenu};
pub use number_field::{NumberField, NumberFieldEvent};
pub use overlay::{Modal, TextTooltip, ToastAction, ToastId, ToastStack, Toasts, Tooltip};
pub use panel::{Chip, Panel, ProgressBar, SectionHeader};
pub use scroll::{
    ScrollArea, ScrollAxes, ScrollAxis, ScrollKeys, Scrollbar, ScrollbarHandle, scroll_x, scroll_y,
};
pub use select::{OptionIcon, Select, SelectEntry, SelectEvent, SelectOption, SelectPlacement};
pub use slider::{Slider, SliderEvent};
pub use tabs::{Tab, Tabs};
pub use text::{ColorSpan, TextArea, TextAreaEvent, TextInput, TextInputEvent};

/// The edit actions of the focused text control, for the Edit menu of an application.
pub mod text_edit {
    pub use super::text::keys::{Copy, Cut, Paste, Redo, SelectAll, Undo};
}

/// Sizing variant for controls that support regular and compact toolbar layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ControlSize {
    #[default]
    Regular,
    Compact,
}

impl ControlSize {
    pub(super) fn set_compact(&mut self, compact: bool) -> bool {
        let next = if compact {
            Self::Compact
        } else {
            Self::Regular
        };
        let changed = *self != next;
        *self = next;
        changed
    }

    /// Horizontal padding, vertical padding, and text size for a lined field or select trigger.
    pub(super) fn field_metrics(self, theme: &Theme) -> (Pixels, Pixels, Pixels) {
        match self {
            Self::Regular => (theme.space.input_x, theme.space.input_y, theme.text.size),
            Self::Compact => (
                theme.space.compact_input_x,
                theme.space.compact_input_y,
                theme.text.compact,
            ),
        }
    }

    pub(super) fn text_size(self, theme: &Theme) -> Pixels {
        match self {
            Self::Regular => theme.text.size,
            Self::Compact => theme.text.compact,
        }
    }
}

actions!(
    rubigo,
    [
        /// Move focus to the next tab stop. [`crate::init`] binds Tab. A [`TextInput`] handles
        /// it; add a handler that calls `Window::focus_next` to the root view for other controls.
        FocusNext,
        /// Move focus to the previous tab stop. [`crate::init`] binds Shift-Tab.
        FocusPrevious,
    ]
);

type Listener<E> = Box<dyn Fn(&E, &mut Window, &mut App)>;
type ClickListener = Listener<ClickEvent>;

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    text::bind_keys(cx);
    number_field::bind_keys(cx);
    list::bind_keys(cx);
    menu::bind_keys(cx);
    select::bind_keys(cx);
    overlay::bind_keys(cx);
}

/// Add the accent focus ring of the controls to `style`, for example in `focus_visible`.
#[must_use]
pub fn focus_ring(style: StyleRefinement, theme: &Theme) -> StyleRefinement {
    style.shadow(outline(theme.colors.accent, theme.border.focus_width))
}

/// An outline inside the edge of an element that takes no layout space and follows its corners.
#[must_use]
pub fn outline(color: Hsla, width: Pixels) -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(0.), color)
            .spread_radius(width)
            .inset(),
    ]
}

/// Horizontal and vertical padding of a push button or menu button.
fn button_padding(compact: bool, theme: &Theme) -> (Pixels, Pixels) {
    if compact {
        (theme.space.compact_button_x, theme.space.compact_button_y)
    } else {
        (theme.space.button_x, theme.space.button_y)
    }
}

/// Apply the padding, corners, and typography of a push button or menu button.
fn button_shape(element: Stateful<Div>, compact: bool, theme: &Theme) -> Stateful<Div> {
    let (pad_x, pad_y) = button_padding(compact, theme);
    element
        .gap(theme.space.sm)
        .px(pad_x)
        .py(pad_y)
        .rounded(theme.border.radius)
        .font_family(theme.text.family.clone())
        .text_size(theme.text.size)
        .line_height(relative(theme.text.line_height))
}

/// Apply the overlay surface (background, strong border, radius, and body typography).
pub(super) fn style_overlay_surface(element: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    element
        .bg(theme.colors.surface)
        .border(theme.border.width)
        .border_color(theme.colors.border_strong)
        .rounded(theme.border.panel_radius)
        .font_family(theme.text.family.clone())
        .text_size(theme.text.size)
        .line_height(relative(theme.text.line_height))
}

/// Attach `FocusNext` and `FocusPrevious` action handlers to a focusable control element.
pub(super) fn handle_tab_focus(element: Stateful<Div>) -> Stateful<Div> {
    element
        .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
        .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
}

/// Invisible full-size canvas that records its parent's laid-out bounds during prepaint.
pub(super) fn track_bounds(target: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| target.set(bounds), |_, (), _, _| {})
        .absolute()
        .inset_0()
}

fn accessible_control<E: Element>(inner: E, disabled: bool) -> impl IntoElement {
    AccessibleControl { inner, disabled }
}

/// Element wrapper that forwards GPUI layout and painting while setting the AccessKit disabled
/// flag, which GPUI's `Div` interactivity API does not expose directly.
struct AccessibleControl<E> {
    inner: E,
    disabled: bool,
}

impl<E: Element> Element for AccessibleControl<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
        if self.disabled {
            node.set_disabled();
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}
