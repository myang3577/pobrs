//! Hairline controls that use the application [`crate::Theme`].

mod button;
mod checkbox;
mod label;
mod number_field;
mod scroll;
mod section_header;
mod tabs;
mod text_input;
mod tooltip;

use std::panic::Location;

use gpui::{
    A11ySubtreeBuilder, App, Bounds, BoxShadow, ClickEvent, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, KeyBinding, LayoutId, Pixels, StyleRefinement, Styled, Window,
    accesskit, actions, px,
};

use crate::Theme;

pub use button::Button;
pub use checkbox::Checkbox;
pub use label::Label;
pub use number_field::{NumberField, NumberFieldEvent};
pub use scroll::{scroll_x, scroll_y};
pub use section_header::SectionHeader;
pub use tabs::{Tab, Tabs};
pub use text_input::{TextInput, TextInputEvent};
pub use tooltip::Tooltip;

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
    text_input::bind_keys(cx);
    number_field::bind_keys(cx);
}

fn focus_ring(style: StyleRefinement, theme: &Theme) -> StyleRefinement {
    style.shadow(vec![
        BoxShadow::new(px(0.), px(0.), theme.colors.accent)
            .spread_radius(theme.border.focus_width)
            .inset(),
    ])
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
