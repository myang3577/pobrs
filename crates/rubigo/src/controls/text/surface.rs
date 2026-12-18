//! Shared GPUI [`Element`] adapter for custom-painted text surfaces.

use gpui::{
    App, Bounds, DispatchPhase, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, GlobalElementId, InspectorElementId, LayoutId, MouseButton, MouseMoveEvent,
    Pixels, Point, Window,
};

use super::control::TextControl;

/// Behaviour hooks implemented by single-line and multi-line text painting surfaces.
pub(super) trait TextSurface {
    type Prepaint;

    fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId;

    fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::Prepaint;

    fn paint(
        &mut self,
        bounds: Bounds<Pixels>,
        prepaint: &mut Self::Prepaint,
        window: &mut Window,
        cx: &mut App,
    );
}

/// Generic GPUI [`Element`] wrapper around any [`TextSurface`].
pub(super) struct TextSurfaceElement<S>(S);

impl<S: TextSurface> TextSurfaceElement<S> {
    pub(super) fn new(surface: S) -> Self {
        Self(surface)
    }
}

impl<S: TextSurface + 'static> Element for TextSurfaceElement<S> {
    type RequestLayoutState = ();
    type PrepaintState = S::Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0.prepaint(bounds, window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(bounds, prepaint, window, cx);
    }
}

/// Register platform IME input and drag-selection tracking for any [`TextControl`].
pub(super) fn register_input_and_drag<T>(
    entity: &Entity<T>,
    input_bounds: Bounds<Pixels>,
    on_drag: fn(&mut T, Point<Pixels>, &mut Window, &mut gpui::Context<T>),
    window: &mut Window,
    cx: &mut App,
) where
    T: TextControl + EntityInputHandler + 'static,
{
    let (focus_handle, editable, selecting) = {
        let control = entity.read(cx);
        let core = control.core();
        (core.focus_handle.clone(), core.editable(), core.selecting)
    };
    if editable {
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(input_bounds, entity.clone()),
            cx,
        );
    }
    if selecting {
        let drag_entity = entity.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            drag_entity.update(cx, |control, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    on_drag(control, event.position, window, cx);
                } else {
                    control.core_mut().selecting = false;
                }
            });
        });
    }
}
