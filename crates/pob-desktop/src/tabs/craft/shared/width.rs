//! The measured width of a part, which chooses its columns. The window is wider than the page, so
//! a part must not read the window size.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Context, IntoElement};

use crate::widgets::breakdown::bounds_probe;

/// The width of an element from its last layout.
#[derive(Clone, Default)]
pub(in crate::tabs::craft) struct MeasuredWidth(Rc<Cell<Option<f32>>>);

impl MeasuredWidth {
    /// The width, or `first` before the first layout.
    pub(in crate::tabs::craft) fn get(&self, first: f32) -> f32 {
        self.0.get().unwrap_or(first)
    }

    /// An element that measures its parent, which must be `relative`. A new width draws the view
    /// again.
    pub(in crate::tabs::craft) fn probe<V: 'static>(
        &self,
        cx: &Context<V>,
    ) -> impl IntoElement + use<V> {
        let width = Rc::clone(&self.0);
        let view = cx.entity_id();
        bounds_probe(move |bounds, cx| {
            let new = Some(f32::from(bounds.size.width));
            if width.replace(new) != new {
                // The window ignores a redraw request while it draws.
                cx.defer(move |cx| cx.notify(view));
            }
        })
    }
}
